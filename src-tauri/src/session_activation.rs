use crate::menubar;
use crate::storage::{Storage, StoredCodexSession};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use tauri::{AppHandle, Wry};
use tokio::process::Command;

const SESSION_ACTIVATION_TTL_MINUTES: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationTarget {
    GhosttyTerminal(String),
    GhosttyApp,
    RunningGoLand,
    HarnessBar,
}

pub fn activation_target(
    session: Option<&StoredCodexSession>,
    now: DateTime<Utc>,
) -> ActivationTarget {
    let Some(session) = session else {
        return ActivationTarget::HarnessBar;
    };
    if now - session.latest_event_at > Duration::minutes(SESSION_ACTIVATION_TTL_MINUTES) {
        return ActivationTarget::HarnessBar;
    }

    match session.host_kind.as_deref() {
        Some("ghostty") => session
            .terminal_id
            .as_ref()
            .map(|terminal_id| ActivationTarget::GhosttyTerminal(terminal_id.clone()))
            .unwrap_or(ActivationTarget::GhosttyApp),
        Some("goland") => ActivationTarget::RunningGoLand,
        _ => ActivationTarget::HarnessBar,
    }
}

pub async fn activate_session(
    storage: &Storage,
    app_handle: &AppHandle<Wry>,
    session_id: &str,
) -> Result<()> {
    let session = storage.get_codex_session(session_id).await?;
    activate_target(app_handle, activation_target(session.as_ref(), Utc::now())).await;
    Ok(())
}

pub async fn refresh_ghostty_locator(storage: &Storage, session_id: &str) {
    let Ok(Some(session)) = storage.get_codex_session(session_id).await else {
        return;
    };
    if session.host_kind.as_deref() != Some("ghostty") {
        return;
    }
    let Some(terminal_id) = capture_focused_ghostty_terminal().await else {
        return;
    };
    let _ = storage
        .update_session_terminal_locator(session_id, &terminal_id, Utc::now())
        .await;
}

async fn activate_target(app_handle: &AppHandle<Wry>, target: ActivationTarget) {
    let activated = match target {
        ActivationTarget::GhosttyTerminal(terminal_id) => {
            focus_ghostty_terminal(&terminal_id).await
        }
        ActivationTarget::GhosttyApp => activate_application("Ghostty").await,
        ActivationTarget::RunningGoLand => activate_running_goland().await,
        ActivationTarget::HarnessBar => false,
    };
    if !activated {
        menubar::show_popover(app_handle, None);
    }
}

async fn capture_focused_ghostty_terminal() -> Option<String> {
    run_osascript(
        r#"tell application "Ghostty"
set term to focused terminal of selected tab of front window
return id of term
end tell"#,
    )
    .await
    .filter(|value| !value.is_empty())
}

async fn focus_ghostty_terminal(terminal_id: &str) -> bool {
    let escaped = terminal_id.replace('\\', "\\\\").replace('"', "\\\"");
    run_osascript(&format!(
        r#"tell application "Ghostty"
set matches to every terminal whose id is "{escaped}"
if (count of matches) is 0 then error "terminal not found"
set matchedTerminal to item 1 of matches
focus matchedTerminal
activate
end tell"#
    ))
    .await
    .is_some()
}

async fn activate_application(name: &str) -> bool {
    run_osascript(&format!(r#"tell application "{name}" to activate"#))
        .await
        .is_some()
}

async fn activate_running_goland() -> bool {
    run_osascript(
        r#"if application "GoLand" is running then
tell application "GoLand" to activate
return "activated"
end if
error "GoLand is not running""#,
    )
    .await
    .is_some()
}

async fn run_osascript(script: &str) -> Option<String> {
    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .output()
        .await
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
