use harness_bar::models::CodexHookEventType;
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::storage::Storage;

#[tokio::test]
async fn stores_codex_events_once_by_event_id() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-1",
        "event_type": "task.started",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    storage
        .record_codex_event(&event)
        .await
        .expect("first insert succeeds");
    storage
        .record_codex_event(&event)
        .await
        .expect("duplicate insert succeeds");

    let events = storage
        .list_codex_events("codex", 10)
        .await
        .expect("events load");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_id, "evt-1");
    assert_eq!(events[0].event_type, CodexHookEventType::TaskStarted);
}

#[tokio::test]
async fn creates_session_from_session_started_event() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-session",
        "event_type": "session.started",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "workspace_path": "/tmp/project",
        "terminal_hint": "Terminal",
        "model": "gpt-5.1-codex"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    storage
        .record_codex_event(&event)
        .await
        .expect("event inserts");

    let session = storage
        .get_codex_session("session-1")
        .await
        .expect("query succeeds")
        .expect("session exists");
    assert_eq!(session.session_id, "session-1");
    assert_eq!(session.workspace_path.as_deref(), Some("/tmp/project"));
    assert_eq!(session.model.as_deref(), Some("gpt-5.1-codex"));
}

#[tokio::test]
async fn duplicate_task_event_updates_session_count_once() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let session_raw = serde_json::json!({
        "event_id": "evt-session",
        "event_type": "session.started",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1"
    });
    let task_raw = serde_json::json!({
        "event_id": "evt-task",
        "event_type": "task.started",
        "occurred_at": "2026-05-28T09:01:00Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });
    let session_event = parse_codex_hook_event(&session_raw).expect("session event parses");
    let task_event = parse_codex_hook_event(&task_raw).expect("task event parses");

    storage
        .record_codex_event(&session_event)
        .await
        .expect("session insert succeeds");
    storage
        .record_codex_event(&task_event)
        .await
        .expect("first task insert succeeds");
    storage
        .record_codex_event(&task_event)
        .await
        .expect("duplicate task insert succeeds");

    let session = storage
        .get_codex_session("session-1")
        .await
        .expect("query succeeds")
        .expect("session exists");
    assert_eq!(session.task_count, 1);
}
