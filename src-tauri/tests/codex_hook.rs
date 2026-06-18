use harness_bar::hook_server::{
    default_hook_addr, ingest_codex_hook, ingest_provider_hook, is_address_in_use_error,
    DEFAULT_HOOK_PORT,
};
use harness_bar::models::CodexHookEventType;
use harness_bar::notifications::{
    intervention_from_event, system_notification_from_event, NotificationAction, SystemNotification,
};
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::storage::Storage;

fn completed_notification(session_id: &str, event_id: &str) -> SystemNotification {
    SystemNotification {
        title: "Codex finished".to_owned(),
        body: "Done".to_owned(),
        session_id: Some(session_id.to_owned()),
        event_id: event_id.to_owned(),
        kind: "task_completed".to_owned(),
    }
}

async fn storage_with_notifications_enabled() -> Storage {
    let storage = Storage::in_memory().await.expect("storage opens");
    storage
        .set_notification_preference_enabled(true)
        .await
        .expect("preference writes");
    storage
}

async fn notification_gate_result(
    storage: &Storage,
    notification: &SystemNotification,
) -> &'static str {
    harness_bar::hook_server::notification_gate_for_test(storage, notification)
        .await
        .expect("notification gate runs")
}

#[test]
fn parses_permission_waiting_hook() {
    let raw = serde_json::json!({
        "event_id": "evt-1",
        "event_type": "permission.waiting",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1",
        "workspace_path": "/tmp/project",
        "terminal_hint": "iTerm2",
        "model": "gpt-5.1-codex",
        "reason": "Terminal task is waiting for permission"
    });

    let event = parse_codex_hook_event(&raw).expect("event parses");

    assert_eq!(event.event_id, "evt-1");
    assert_eq!(event.event_type, CodexHookEventType::PermissionWaiting);
    assert_eq!(event.occurred_at.to_rfc3339(), "2026-05-28T09:00:00+00:00");
    assert_eq!(event.session_id.as_deref(), Some("session-1"));
    assert_eq!(event.task_id.as_deref(), Some("task-1"));
    assert_eq!(
        event.workspace_path.as_deref().unwrap().to_string_lossy(),
        "/tmp/project"
    );
    assert_eq!(event.terminal_hint.as_deref(), Some("iTerm2"));
    assert_eq!(event.model.as_deref(), Some("gpt-5.1-codex"));
    assert_eq!(
        event
            .payload
            .get("reason")
            .and_then(serde_json::Value::as_str),
        Some("Terminal task is waiting for permission")
    );
}

#[test]
fn derives_stable_event_id_when_missing() {
    let raw = serde_json::json!({
        "event_type": "task.completed",
        "occurred_at": "2026-05-28T09:00:03Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });

    let first = parse_codex_hook_event(&raw).expect("first parses");
    let second = parse_codex_hook_event(&raw).expect("second parses");

    assert_eq!(first.event_id, second.event_id);
    assert_eq!(first.event_type, CodexHookEventType::TaskCompleted);
}

#[test]
fn derives_same_event_id_for_fractional_timestamps_in_same_second() {
    let first_raw = serde_json::json!({
        "event_type": "task.completed",
        "occurred_at": "2026-05-28T09:00:03.123Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });
    let second_raw = serde_json::json!({
        "event_type": "task.completed",
        "occurred_at": "2026-05-28T09:00:03.987Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });

    let first = parse_codex_hook_event(&first_raw).expect("first parses");
    let second = parse_codex_hook_event(&second_raw).expect("second parses");

    assert_eq!(first.event_id, second.event_id);
}

#[test]
fn rejects_missing_occurred_at() {
    let raw = serde_json::json!({
        "event_type": "task.completed",
        "session_id": "session-1",
        "task_id": "task-1"
    });

    let err = parse_codex_hook_event(&raw).expect_err("missing timestamp is rejected");

    assert!(err.to_string().contains("missing occurred_at"));
}

#[test]
fn rejects_non_string_occurred_at() {
    let raw = serde_json::json!({
        "event_type": "task.completed",
        "occurred_at": 123,
        "session_id": "session-1",
        "task_id": "task-1"
    });

    let err = parse_codex_hook_event(&raw).expect_err("non-string timestamp is rejected");

    assert!(err.to_string().contains("occurred_at must be a string"));
}

#[test]
fn rejects_unrecognized_event_type() {
    let raw = serde_json::json!({
        "event_type": "permission.maybe",
        "occurred_at": "2026-05-28T09:00:00Z"
    });

    let err = parse_codex_hook_event(&raw).expect_err("unknown event is rejected");

    assert!(err
        .to_string()
        .contains("unsupported Codex hook event type"));
}

#[test]
fn permission_waiting_event_creates_intervention() {
    let raw = serde_json::json!({
        "event_id": "evt-permission",
        "event_type": "permission.waiting",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1",
        "reason": "Terminal task is waiting for permission"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    let intervention = intervention_from_event(&event).expect("intervention exists");

    assert_eq!(intervention.event_id, "evt-permission");
    assert_eq!(intervention.title, "Codex needs input");
    assert_eq!(intervention.body, "Terminal task is waiting for permission");
    assert_eq!(
        intervention.actions,
        vec![
            NotificationAction::OpenTerminal,
            NotificationAction::Dismiss
        ]
    );
}

#[test]
fn default_hook_addr_is_localhost_only() {
    assert_eq!(
        default_hook_addr().to_string(),
        format!("127.0.0.1:{DEFAULT_HOOK_PORT}")
    );
}

#[test]
fn detects_hook_port_conflict_as_address_in_use() {
    let error = anyhow::Error::new(std::io::Error::new(
        std::io::ErrorKind::AddrInUse,
        "address already in use",
    ));

    assert!(is_address_in_use_error(&error));
}

#[tokio::test]
async fn ingest_codex_hook_returns_stored_event_for_notifications() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-input",
        "event_type": "input.waiting",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "reason": "Codex is waiting for a reply"
    });

    let event = ingest_codex_hook(&storage, &raw)
        .await
        .expect("hook ingests");

    assert_eq!(event.event_id, "evt-input");
    assert_eq!(event.event_type, CodexHookEventType::InputWaiting);
    assert!(storage
        .list_codex_events("codex", 10)
        .await
        .expect("events load")
        .iter()
        .any(|stored| stored.event_id == "evt-input"));
}

#[tokio::test]
async fn ingest_official_codex_permission_request_as_intervention() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-1",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "PermissionRequest",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "tool_name": "Bash",
        "tool_input": { "cmd": "cargo test" }
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::PermissionWaiting);
    assert_eq!(event.session_id.as_deref(), Some("session-official"));
    assert_eq!(event.task_id.as_deref(), Some("turn-1"));
    assert_eq!(
        event.workspace_path.as_deref().unwrap().to_string_lossy(),
        "/tmp/project"
    );
    assert_eq!(event.model.as_deref(), Some("gpt-5.1-codex"));

    let intervention = intervention_from_event(&event).expect("intervention exists");
    assert_eq!(intervention.title, "Codex needs input");
    assert!(intervention.body.contains("Bash"));
}

#[tokio::test]
async fn session_host_locator_is_persisted_from_enriched_hook() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-ghostty",
        "turn_id": "turn-ghostty",
        "cwd": "/tmp/project",
        "hook_event_name": "SessionStart",
        "harness_bar_host": {
            "term_program": "ghostty",
            "term_session_id": "terminal-42"
        }
    });

    ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    let session = storage
        .get_codex_session("session-ghostty")
        .await
        .expect("session loads")
        .expect("session exists");
    assert_eq!(session.host_kind.as_deref(), Some("ghostty"));
    assert_eq!(
        session.host_app_bundle_id.as_deref(),
        Some("com.mitchellh.ghostty")
    );
    assert_eq!(session.terminal_id.as_deref(), Some("terminal-42"));
}

#[tokio::test]
async fn app_host_bundle_locator_is_persisted_from_enriched_hook() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-trae",
        "turn_id": "turn-trae",
        "cwd": "/tmp/project",
        "hook_event_name": "SessionStart",
        "harness_bar_host": {
            "term_program": "vscode",
            "app_bundle_id": "com.trae.app",
            "app_name": "Trae"
        }
    });

    ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    let session = storage
        .get_codex_session("session-trae")
        .await
        .expect("session loads")
        .expect("session exists");
    assert_eq!(session.host_kind.as_deref(), Some("app"));
    assert_eq!(session.host_app_bundle_id.as_deref(), Some("com.trae.app"));
    assert_eq!(session.terminal_id, None);
}

#[tokio::test]
async fn ingest_official_codex_user_prompt_as_task_started() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-2",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "UserPromptSubmit",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "prompt": "implement the hook adapter"
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::TaskStarted);
    assert_eq!(event.task_id.as_deref(), Some("turn-2"));
}

#[tokio::test]
async fn notification_gate_defaults_to_skipped_when_preference_is_off() {
    let storage = Storage::in_memory().await.unwrap();
    let notification = completed_notification("session-1", "event-1");

    let result = notification_gate_result(&storage, &notification).await;

    assert_eq!(result, "disabled");
}

#[tokio::test]
async fn notification_gate_allows_when_preference_is_on() {
    let storage = storage_with_notifications_enabled().await;
    let notification = completed_notification("session-1", "event-1");

    let result = notification_gate_result(&storage, &notification).await;

    assert_eq!(result, "enabled");
}

#[tokio::test]
async fn notification_gate_skips_stop_when_turn_had_no_execution() {
    let storage = storage_with_notifications_enabled().await;
    let raw = serde_json::json!({
        "session_id": "session-idle",
        "turn_id": "turn-idle",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "Stop",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "stop_hook_active": false,
        "last_assistant_message": "No tools were run."
    });
    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");
    let notification = system_notification_from_event(&event).expect("completion notification");

    let result = notification_gate_result(&storage, &notification).await;

    assert_eq!(result, "disabled");
}

#[tokio::test]
async fn notification_gate_allows_stop_after_tool_execution() {
    let storage = storage_with_notifications_enabled().await;
    let pre_tool = serde_json::json!({
        "session_id": "session-active",
        "turn_id": "turn-active",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "PreToolUse",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "tool_name": "Bash",
        "tool_input": { "cmd": "cargo test" },
        "tool_use_id": "tool-1"
    });
    ingest_provider_hook(&storage, "codex", &pre_tool)
        .await
        .expect("pre tool hook ingests");
    let stop = serde_json::json!({
        "session_id": "session-active",
        "turn_id": "turn-active",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "Stop",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "stop_hook_active": false,
        "last_assistant_message": "Tests passed."
    });
    let event = ingest_provider_hook(&storage, "codex", &stop)
        .await
        .expect("official hook ingests");
    let notification = system_notification_from_event(&event).expect("completion notification");

    let result = notification_gate_result(&storage, &notification).await;

    assert_eq!(result, "enabled");
}

#[tokio::test]
async fn ingest_official_codex_stop_as_task_completed() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-3",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "Stop",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "stop_hook_active": false,
        "last_assistant_message": "done"
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::TaskCompleted);
    assert_eq!(event.session_id.as_deref(), Some("session-official"));
    let notification = system_notification_from_event(&event).expect("completion notification");
    assert_eq!(notification.title, "Codex finished");
    assert!(notification.body.contains("guide the next step"));
    assert_eq!(notification.session_id.as_deref(), Some("session-official"));
    assert_eq!(notification.event_id, event.event_id);
    assert_eq!(notification.kind, "task_completed");
}

#[test]
fn legacy_task_completed_creates_system_notification() {
    let raw = serde_json::json!({
        "event_id": "evt-completed",
        "event_type": "task.completed",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    let notification = system_notification_from_event(&event).expect("completion notification");

    assert_eq!(notification.title, "Codex finished");
    assert!(notification.body.contains("Click to open the session"));
    assert_eq!(notification.session_id.as_deref(), Some("session-1"));
    assert_eq!(notification.event_id, "evt-completed");
    assert_eq!(notification.kind, "task_completed");
}

#[tokio::test]
async fn ingest_official_post_tool_use_does_not_notify_task_completion() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-4",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "PostToolUse",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "tool_name": "Bash",
        "tool_input": { "cmd": "cargo test" },
        "tool_response": { "output": "ok" },
        "tool_use_id": "tool-1"
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::TaskCompleted);
    assert!(system_notification_from_event(&event).is_none());
}

#[test]
fn task_failure_creates_system_notification() {
    let raw = serde_json::json!({
        "event_id": "evt-failed",
        "event_type": "task.failed",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "reason": "Tests failed"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    let notification = system_notification_from_event(&event).expect("failure notification");

    assert_eq!(notification.title, "Codex task failed");
    assert_eq!(notification.body, "Tests failed");
    assert_eq!(notification.session_id.as_deref(), Some("session-1"));
    assert_eq!(notification.event_id, "evt-failed");
    assert_eq!(notification.kind, "task_failed");
}

#[tokio::test]
async fn ingest_official_codex_post_compact_as_compaction_completed() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-4",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "PostCompact",
        "model": "gpt-5.1-codex",
        "trigger": "manual"
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::CompactionCompleted);
    assert_eq!(event.task_id.as_deref(), Some("turn-4"));
}

#[tokio::test]
async fn ingest_official_codex_post_tool_use_status_as_status_snapshot() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-official",
        "turn_id": "turn-status",
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": "/tmp/project",
        "hook_event_name": "PostToolUse",
        "model": "gpt-5.1-codex",
        "permission_mode": "default",
        "tool_name": "status",
        "tool_input": {},
        "tool_response": {
            "raw_text": "Plan: ChatGPT Plus\nModel: GPT-5.1-Codex\nAgentic usage: 57% used\nResets in 4h\nCredits: available"
        },
        "tool_use_id": "tool-status"
    });

    let event = ingest_provider_hook(&storage, "codex", &raw)
        .await
        .expect("official hook ingests");

    assert_eq!(event.event_type, CodexHookEventType::StatusSnapshot);
    assert_eq!(event.task_id.as_deref(), Some("turn-status"));
    assert_eq!(
        event
            .payload
            .get("tool_response")
            .and_then(|response| response.get("raw_text"))
            .and_then(serde_json::Value::as_str),
        Some("Plan: ChatGPT Plus\nModel: GPT-5.1-Codex\nAgentic usage: 57% used\nResets in 4h\nCredits: available")
    );
}

#[tokio::test]
async fn ingest_provider_hook_rejects_unknown_provider() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "session_id": "session-other",
        "hook_event_name": "SessionStart"
    });

    let err = ingest_provider_hook(&storage, "unknown", &raw)
        .await
        .expect_err("unknown provider is rejected");

    assert!(err.to_string().contains("unsupported hook provider"));
}
