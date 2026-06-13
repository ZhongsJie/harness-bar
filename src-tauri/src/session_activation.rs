use crate::menubar;
use crate::storage::{Storage, StoredCodexSession};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use tauri::{AppHandle, Wry};
use tokio::process::Command;

const SESSION_ACTIVATION_TTL_MINUTES: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationTarget {
    GhosttyTerminal(String),
    GhosttyApp,
    RunningGoLand,
    ApplicationBundle(String),
    HarnessBar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationResult {
    pub outcome: ActivationOutcome,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationOutcome {
    OpenedTerminal,
    FallbackOpenedApp,
    FallbackHarnessBar,
    Failed,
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
        _ => session
            .host_app_bundle_id
            .as_ref()
            .map(|bundle_id| ActivationTarget::ApplicationBundle(bundle_id.clone()))
            .unwrap_or(ActivationTarget::HarnessBar),
    }
}

pub async fn activate_session(
    storage: &Storage,
    app_handle: &AppHandle<Wry>,
    session_id: &str,
) -> Result<ActivationResult> {
    let session = storage.get_codex_session(session_id).await?;
    Ok(activate_target(
        app_handle,
        activation_target(session.as_ref(), Utc::now()),
        session.as_ref(),
        Utc::now(),
    )
    .await)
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

async fn activate_target(
    app_handle: &AppHandle<Wry>,
    target: ActivationTarget,
    session: Option<&StoredCodexSession>,
    now: DateTime<Utc>,
) -> ActivationResult {
    let result = match target {
        ActivationTarget::GhosttyTerminal(terminal_id) => {
            if focus_ghostty_terminal(&terminal_id).await {
                ActivationResult {
                    outcome: ActivationOutcome::OpenedTerminal,
                    message: "Opened the captured Ghostty terminal.".to_owned(),
                }
            } else if activate_application("Ghostty").await {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackOpenedApp,
                    message: "Terminal not found; opened Ghostty.".to_owned(),
                }
            } else {
                ActivationResult {
                    outcome: ActivationOutcome::Failed,
                    message: "Could not open Ghostty.".to_owned(),
                }
            }
        }
        ActivationTarget::GhosttyApp => {
            if activate_application("Ghostty").await {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackOpenedApp,
                    message: "No terminal id yet; opened Ghostty.".to_owned(),
                }
            } else {
                ActivationResult {
                    outcome: ActivationOutcome::Failed,
                    message: "Could not open Ghostty.".to_owned(),
                }
            }
        }
        ActivationTarget::RunningGoLand => {
            if activate_running_goland().await {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackOpenedApp,
                    message: "Opened GoLand; exact terminal unknown.".to_owned(),
                }
            } else {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackHarnessBar,
                    message: "GoLand is not running.".to_owned(),
                }
            }
        }
        ActivationTarget::ApplicationBundle(bundle_id) => {
            if activate_application_by_bundle_id(&bundle_id).await {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackOpenedApp,
                    message: "Opened host app; exact terminal unknown.".to_owned(),
                }
            } else {
                ActivationResult {
                    outcome: ActivationOutcome::FallbackHarnessBar,
                    message: "Host app is not available.".to_owned(),
                }
            }
        }
        ActivationTarget::HarnessBar => ActivationResult {
            outcome: ActivationOutcome::FallbackHarnessBar,
            message: fallback_message(session, now),
        },
    };
    if matches!(
        result.outcome,
        ActivationOutcome::FallbackHarnessBar | ActivationOutcome::Failed
    ) {
        menubar::show_popover(app_handle, None);
    }
    result
}

fn fallback_message(session: Option<&StoredCodexSession>, now: DateTime<Utc>) -> String {
    let Some(session) = session else {
        return "Session not found.".to_owned();
    };
    if now - session.latest_event_at > Duration::minutes(SESSION_ACTIVATION_TTL_MINUTES) {
        return "Session is stale.".to_owned();
    }
    "No terminal locator yet.".to_owned()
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

async fn activate_application_by_bundle_id(bundle_id: &str) -> bool {
    let escaped = bundle_id.replace('\\', "\\\\").replace('"', "\\\"");
    run_osascript(&format!(r#"tell application id "{escaped}" to activate"#))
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
