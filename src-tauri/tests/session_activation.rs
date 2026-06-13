use chrono::{Duration, TimeZone, Utc};
use harness_bar::session_activation::{activation_target, ActivationTarget};
use harness_bar::storage::StoredCodexSession;

fn session(host_kind: Option<&str>, terminal_id: Option<&str>) -> StoredCodexSession {
    session_with_bundle(host_kind, None, terminal_id)
}

fn session_with_bundle(
    host_kind: Option<&str>,
    host_app_bundle_id: Option<&str>,
    terminal_id: Option<&str>,
) -> StoredCodexSession {
    let now = Utc.with_ymd_and_hms(2026, 6, 3, 9, 0, 0).unwrap();
    StoredCodexSession {
        session_id: "session-1".to_owned(),
        workspace_path: None,
        terminal_hint: None,
        model: None,
        status: "active".to_owned(),
        started_at: now - Duration::minutes(10),
        ended_at: None,
        latest_event_at: now,
        task_count: 0,
        intervention_count: 0,
        latest_status_snapshot_id: None,
        host_kind: host_kind.map(str::to_owned),
        host_app_bundle_id: host_app_bundle_id.map(str::to_owned),
        terminal_id: terminal_id.map(str::to_owned),
        locator_captured_at: terminal_id.map(|_| now),
    }
}

#[test]
fn ghostty_locator_focuses_exact_terminal() {
    let session = session(Some("ghostty"), Some("terminal-42"));
    assert_eq!(
        activation_target(Some(&session), session.latest_event_at),
        ActivationTarget::GhosttyTerminal("terminal-42".to_owned())
    );
}

#[test]
fn ghostty_without_locator_activates_app() {
    let session = session(Some("ghostty"), None);
    assert_eq!(
        activation_target(Some(&session), session.latest_event_at),
        ActivationTarget::GhosttyApp
    );
}

#[test]
fn goland_uses_running_app_only_route() {
    let session = session(Some("goland"), None);
    assert_eq!(
        activation_target(Some(&session), session.latest_event_at),
        ActivationTarget::RunningGoLand
    );
}

#[test]
fn unknown_host_with_bundle_id_activates_host_app() {
    let session = session_with_bundle(Some("app"), Some("com.trae.app"), None);
    assert_eq!(
        activation_target(Some(&session), session.latest_event_at),
        ActivationTarget::ApplicationBundle("com.trae.app".to_owned())
    );
}

#[test]
fn unknown_missing_and_expired_sessions_fall_back_to_harness_bar() {
    let unknown = session(Some("unknown"), None);
    let expired_now = unknown.latest_event_at + Duration::minutes(31);

    assert_eq!(
        activation_target(Some(&unknown), unknown.latest_event_at),
        ActivationTarget::HarnessBar
    );
    assert_eq!(
        activation_target(Some(&unknown), expired_now),
        ActivationTarget::HarnessBar
    );
    assert_eq!(
        activation_target(None, unknown.latest_event_at),
        ActivationTarget::HarnessBar
    );
}
