use chrono::{TimeZone, Utc};
use harness_bar::models::CodexHookEventType;
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::storage::{CodexTaskTokenRecord, Storage};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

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
async fn prunes_data_older_than_seven_days() {
    let storage = Storage::in_memory().await.expect("storage opens");
    for raw in [
        serde_json::json!({
            "event_id": "evt-old",
            "event_type": "task.completed",
            "occurred_at": "2026-07-14T11:59:59Z",
            "session_id": "session-old"
        }),
        serde_json::json!({
            "event_id": "evt-boundary",
            "event_type": "task.completed",
            "occurred_at": "2026-07-15T12:00:00Z",
            "session_id": "session-boundary"
        }),
        serde_json::json!({
            "event_id": "evt-recent",
            "event_type": "task.completed",
            "occurred_at": "2026-07-22T11:00:00Z",
            "session_id": "session-recent"
        }),
    ] {
        let event = parse_codex_hook_event(&raw).expect("event parses");
        storage
            .record_codex_event(&event)
            .await
            .expect("event records");
    }
    storage
        .upsert_codex_task_token_usages(
            "session-old",
            &[CodexTaskTokenRecord {
                turn_id: "turn-old".to_owned(),
                started_at: Utc.with_ymd_and_hms(2026, 7, 14, 11, 0, 0).unwrap(),
                completed_at: Utc.with_ymd_and_hms(2026, 7, 14, 11, 59, 59).unwrap(),
                token_count: 100,
            }],
        )
        .await
        .expect("old token usage records");

    storage
        .prune_expired_data(Utc.with_ymd_and_hms(2026, 7, 22, 12, 0, 0).unwrap())
        .await
        .expect("retention cleanup succeeds");

    let events = storage
        .list_codex_events("codex", 10)
        .await
        .expect("events load");
    assert_eq!(
        events
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        vec!["evt-recent", "evt-boundary"]
    );
    assert!(storage
        .get_codex_session("session-old")
        .await
        .expect("old session query succeeds")
        .is_none());
    assert!(storage
        .get_codex_session("session-boundary")
        .await
        .expect("boundary session query succeeds")
        .is_some());
    assert!(storage
        .list_codex_task_token_usages("session-old")
        .await
        .expect("old token usages load")
        .is_empty());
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

#[tokio::test]
async fn upserts_codex_task_token_usage_by_session_and_turn() {
    let storage = Storage::in_memory().await.expect("storage opens");
    storage
        .upsert_codex_task_token_usages(
            "session-1",
            &[CodexTaskTokenRecord {
                turn_id: "turn-1".to_owned(),
                started_at: Utc.with_ymd_and_hms(2026, 6, 4, 9, 0, 0).unwrap(),
                completed_at: Utc.with_ymd_and_hms(2026, 6, 4, 9, 2, 0).unwrap(),
                token_count: 250,
            }],
        )
        .await
        .expect("initial upsert succeeds");
    storage
        .upsert_codex_task_token_usages(
            "session-1",
            &[CodexTaskTokenRecord {
                turn_id: "turn-1".to_owned(),
                started_at: Utc.with_ymd_and_hms(2026, 6, 4, 9, 0, 0).unwrap(),
                completed_at: Utc.with_ymd_and_hms(2026, 6, 4, 9, 3, 0).unwrap(),
                token_count: 420,
            }],
        )
        .await
        .expect("replacement upsert succeeds");

    let usages = storage
        .list_codex_task_token_usages("session-1")
        .await
        .expect("task tokens load");

    assert_eq!(usages.len(), 1);
    assert_eq!(usages[0].turn_id, "turn-1");
    assert_eq!(usages[0].token_count, 420);
    assert_eq!(
        usages[0].completed_at.to_rfc3339(),
        "2026-06-04T09:03:00+00:00"
    );
}

#[tokio::test]
async fn notification_preference_defaults_to_off() {
    let storage = Storage::in_memory().await.unwrap();

    assert!(!storage.notification_preference_enabled().await.unwrap());
}

#[tokio::test]
async fn notification_preference_can_be_enabled_and_disabled() {
    let storage = Storage::in_memory().await.unwrap();

    storage
        .set_notification_preference_enabled(true)
        .await
        .unwrap();
    assert!(storage.notification_preference_enabled().await.unwrap());

    storage
        .set_notification_preference_enabled(false)
        .await
        .unwrap();
    assert!(!storage.notification_preference_enabled().await.unwrap());
}

#[tokio::test]
async fn creates_session_from_first_observed_task_when_session_start_was_missed() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-task",
        "event_type": "task.started",
        "occurred_at": "2026-05-28T09:01:00Z",
        "session_id": "session-late",
        "task_id": "task-1",
        "workspace_path": "/tmp/project",
        "model": "gpt-5.1-codex"
    });
    let event = parse_codex_hook_event(&raw).expect("task event parses");

    storage
        .record_codex_event(&event)
        .await
        .expect("task insert succeeds");

    let session = storage
        .get_codex_session("session-late")
        .await
        .expect("query succeeds")
        .expect("session exists");
    assert_eq!(session.task_count, 1);
    assert_eq!(session.workspace_path.as_deref(), Some("/tmp/project"));
    assert_eq!(session.model.as_deref(), Some("gpt-5.1-codex"));
}

#[tokio::test]
async fn task_completion_returns_waiting_session_to_active() {
    let storage = Storage::in_memory().await.expect("storage opens");
    for raw in [
        serde_json::json!({
            "event_id": "evt-session",
            "event_type": "session.started",
            "occurred_at": "2026-05-28T09:00:00Z",
            "session_id": "session-1"
        }),
        serde_json::json!({
            "event_id": "evt-wait",
            "event_type": "permission.waiting",
            "occurred_at": "2026-05-28T09:01:00Z",
            "session_id": "session-1"
        }),
        serde_json::json!({
            "event_id": "evt-complete",
            "event_type": "task.completed",
            "occurred_at": "2026-05-28T09:02:00Z",
            "session_id": "session-1"
        }),
    ] {
        let event = parse_codex_hook_event(&raw).expect("event parses");
        storage
            .record_codex_event(&event)
            .await
            .expect("event records");
    }

    let session = storage
        .get_codex_session("session-1")
        .await
        .expect("query succeeds")
        .expect("session exists");
    assert_eq!(session.status, "active");
}

#[tokio::test]
async fn new_task_reopens_a_session_after_a_legacy_end_event() {
    let storage = Storage::in_memory().await.expect("storage opens");
    for raw in [
        serde_json::json!({
            "event_id": "evt-end",
            "event_type": "session.ended",
            "occurred_at": "2026-05-28T09:00:00Z",
            "session_id": "session-1"
        }),
        serde_json::json!({
            "event_id": "evt-task",
            "event_type": "task.started",
            "occurred_at": "2026-05-28T09:01:00Z",
            "session_id": "session-1",
            "task_id": "task-1"
        }),
    ] {
        let event = parse_codex_hook_event(&raw).expect("event parses");
        storage
            .record_codex_event(&event)
            .await
            .expect("event records");
    }

    let session = storage
        .get_codex_session("session-1")
        .await
        .expect("query succeeds")
        .expect("session exists");
    assert_eq!(session.status, "active");
    assert_eq!(session.ended_at, None);
    assert_eq!(
        session.latest_event_at.to_rfc3339(),
        "2026-05-28T09:01:00+00:00"
    );
}

#[tokio::test]
async fn migrates_official_stop_events_from_existing_databases() {
    let path = std::env::temp_dir().join(format!(
        "harness-bar-stop-migration-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true),
        )
        .await
        .expect("old database opens");
    sqlx::query(
        r#"
        CREATE TABLE codex_sessions (
            session_id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL,
            started_at TEXT NOT NULL,
            ended_at TEXT,
            workspace_path TEXT,
            terminal_hint TEXT,
            model TEXT,
            status TEXT NOT NULL,
            active_duration_seconds INTEGER NOT NULL DEFAULT 0,
            task_count INTEGER NOT NULL DEFAULT 0,
            intervention_count INTEGER NOT NULL DEFAULT 0,
            latest_status_snapshot_id TEXT
        );
        CREATE TABLE codex_events (
            event_id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL,
            event_type TEXT NOT NULL,
            occurred_at TEXT NOT NULL,
            session_id TEXT,
            task_id TEXT,
            payload TEXT NOT NULL
        );
        INSERT INTO codex_sessions
        (session_id, provider_id, started_at, ended_at, status)
        VALUES ('session-1', 'codex', '2026-05-28T09:00:00+00:00', '2026-05-28T09:01:00+00:00', 'ended');
        INSERT INTO codex_events
        (event_id, provider_id, event_type, occurred_at, session_id, payload)
        VALUES ('evt-stop', 'codex', 'session.ended', '2026-05-28T09:01:00+00:00', 'session-1', '{"hook_event_name":"Stop"}');
        "#,
    )
    .execute(&pool)
    .await
    .expect("old schema seeds");
    pool.close().await;

    let storage = Storage::open_file(&path).await.expect("migration succeeds");
    let session = storage
        .get_codex_session("session-1")
        .await
        .expect("query succeeds")
        .expect("session exists");
    let events = storage
        .list_codex_events("codex", 10)
        .await
        .expect("events load");

    assert_eq!(session.status, "active");
    assert_eq!(session.ended_at, None);
    assert_eq!(events[0].event_type, CodexHookEventType::TaskCompleted);

    drop(storage);
    let _ = std::fs::remove_file(path);
}
