use chrono::{TimeZone, Utc};
use harness_bar::commands::build_app_summary_from_storage;
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::storage::Storage;

#[tokio::test]
async fn summarizes_codex_sessions_into_five_hour_and_weekly_windows() {
    let storage = Storage::in_memory().await.expect("storage opens");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s1-start",
            "event_type": "session.started",
            "occurred_at": "2026-05-29T06:00:00Z",
            "session_id": "session-1",
            "model": "gpt-5.1-codex"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s1-task",
            "event_type": "task.started",
            "occurred_at": "2026-05-29T06:10:00Z",
            "session_id": "session-1",
            "task_id": "task-1"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s1-wait",
            "event_type": "permission.waiting",
            "occurred_at": "2026-05-29T06:30:00Z",
            "session_id": "session-1",
            "task_id": "task-1"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s1-end",
            "event_type": "session.ended",
            "occurred_at": "2026-05-29T07:00:00Z",
            "session_id": "session-1"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s2-start",
            "event_type": "session.started",
            "occurred_at": "2026-05-29T08:30:00Z",
            "session_id": "session-2"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s2-wait",
            "event_type": "input.waiting",
            "occurred_at": "2026-05-29T08:45:00Z",
            "session_id": "session-2"
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage(&storage, now)
        .await
        .expect("summary builds");

    assert_eq!(summary.provider.five_hour_used_seconds, 5_400);
    assert_eq!(summary.provider.weekly_used_seconds, 5_400);
    assert_eq!(summary.provider.five_hour_usage_percent, 30.0);
    assert_eq!(summary.provider.tasks_this_week, 1);
    assert_eq!(summary.provider.interventions_this_week, 2);
    assert_eq!(summary.provider.current_session_seconds, 1_800);
    assert_eq!(summary.provider.status, "waiting");
    assert_eq!(summary.provider.model_label, "gpt-5.1-codex");
    assert_eq!(summary.weekly_usage[4].day, "Fri");
    assert_eq!(summary.weekly_usage[4].percent, 30.0);
}

#[tokio::test]
async fn status_snapshot_supplies_official_labels_and_usage_percent() {
    let storage = Storage::in_memory().await.expect("storage opens");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "s1-start",
            "event_type": "session.started",
            "occurred_at": "2026-05-29T08:00:00Z",
            "session_id": "session-1"
        }),
    )
    .await;
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "status-1",
            "event_type": "status.snapshot",
            "occurred_at": "2026-05-29T08:05:00Z",
            "session_id": "session-1",
            "raw_text": "Plan: ChatGPT Plus\nModel: GPT-5.1-Codex\nAgentic usage: 68% used\nResets in 2d 14h\nCredits: available"
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage(&storage, now)
        .await
        .expect("summary builds");

    assert_eq!(summary.provider.usage_percent, Some(68.0));
    assert_eq!(summary.provider.usage_source, "status");
    assert_eq!(summary.provider.plan_label, "ChatGPT Plus");
    assert_eq!(summary.provider.model_label, "GPT-5.1-Codex");
    assert_eq!(summary.provider.credits_label, "available");
    assert_eq!(summary.provider.reset_label, "Resets in 2d 14h");
}

async fn record_event(storage: &Storage, raw: serde_json::Value) {
    let event = parse_codex_hook_event(&raw).expect("event parses");
    storage
        .record_codex_event(&event)
        .await
        .expect("event records");
}
