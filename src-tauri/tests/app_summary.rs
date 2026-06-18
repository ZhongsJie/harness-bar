use chrono::{FixedOffset, TimeZone, Utc};
use harness_bar::commands::{
    build_app_summary_from_storage, build_app_summary_from_storage_and_cli_usage,
    build_app_summary_from_storage_with_timezone,
    build_recent_activity_page_from_storage_with_timezone, AppState,
};
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::providers::codex_usage::{
    CodexCliUsageSnapshot, CodexCreditsSnapshot, CodexRateLimitWindow,
};
use harness_bar::storage::Storage;
use std::io::Write;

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
    let summary = build_app_summary_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
    )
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
async fn weekly_token_activity_buckets_transcript_tokens_in_local_timezone() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let mut transcript = tempfile::NamedTempFile::new().expect("temp transcript");
    write!(
        transcript,
        "{}\n{}\n{}\n",
        serde_json::json!({
            "timestamp": "2026-05-31T16:05:00Z",
            "type": "event_msg",
            "payload": {"type": "task_started", "turn_id": "local-turn"}
        }),
        serde_json::json!({
            "timestamp": "2026-05-31T16:08:00Z",
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": {
                    "total_token_usage": {"total_tokens": 900},
                    "last_token_usage": {"total_tokens": 900}
                }
            }
        }),
        serde_json::json!({
            "timestamp": "2026-05-31T16:10:00Z",
            "type": "event_msg",
            "payload": {"type": "task_complete", "turn_id": "local-turn"}
        })
    )
    .expect("write transcript");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "local-token-session-start",
            "event_type": "task.started",
            "occurred_at": "2026-05-31T16:05:00Z",
            "session_id": "local-token-session",
            "task_id": "local-turn",
            "transcript_path": transcript.path().to_string_lossy()
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 6, 1, 1, 0, 0).unwrap();
    let summary = build_app_summary_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(8 * 60 * 60).unwrap(),
    )
    .await
    .expect("summary builds");

    assert_eq!(summary.weekly_usage[0].day, "Mon");
    assert_eq!(summary.weekly_usage[0].hourly_percents[0], 100.0);
    assert_eq!(summary.weekly_usage[6].day, "Sun");
    assert_eq!(summary.weekly_usage[6].hourly_percents[16], 0.0);
}

#[tokio::test]
async fn summary_uses_transcript_tokens_instead_of_task_counts() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let mut transcript = tempfile::NamedTempFile::new().expect("temp transcript");
    write!(
        transcript,
        "{}\n{}\n{}\n{}\n",
        serde_json::json!({
            "timestamp": "2026-05-29T08:50:00Z",
            "type": "event_msg",
            "payload": {"type": "task_started", "turn_id": "turn-1"}
        }),
        serde_json::json!({
            "timestamp": "2026-05-29T08:51:00Z",
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": {
                    "total_token_usage": {"total_tokens": 1200},
                    "last_token_usage": {"total_tokens": 1200}
                }
            }
        }),
        serde_json::json!({
            "timestamp": "2026-05-29T08:52:00Z",
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": {
                    "total_token_usage": {"total_tokens": 2500},
                    "last_token_usage": {"total_tokens": 1300}
                }
            }
        }),
        serde_json::json!({
            "timestamp": "2026-05-29T08:53:00Z",
            "type": "event_msg",
            "payload": {"type": "task_complete", "turn_id": "turn-1"}
        })
    )
    .expect("write transcript");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "token-session-start",
            "event_type": "task.started",
            "occurred_at": "2026-05-29T08:50:00Z",
            "session_id": "token-session",
            "task_id": "turn-1",
            "transcript_path": transcript.path().to_string_lossy()
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
    )
    .await
    .expect("summary builds");

    assert_eq!(summary.provider.token_count_this_week, Some(2_500));
    assert_eq!(summary.weekly_usage[4].day, "Fri");
    assert_eq!(summary.weekly_usage[4].percent, 100.0);
    assert_eq!(summary.weekly_usage[4].hourly_percents.len(), 24);
    assert_eq!(summary.weekly_usage[4].hourly_percents[8], 100.0);
    assert_eq!(summary.weekly_usage[4].source, "hook");
    assert_eq!(summary.session_summaries.len(), 1);
    assert_eq!(summary.session_summaries[0].token_count, Some(2_500));
    let task_tokens = storage
        .list_codex_task_token_usages("token-session")
        .await
        .expect("task token usages load");
    assert_eq!(task_tokens.len(), 1);
    assert_eq!(task_tokens[0].turn_id, "turn-1");
    assert_eq!(task_tokens[0].token_count, 2_500);
    assert_eq!(
        task_tokens[0].started_at.to_rfc3339(),
        "2026-05-29T08:50:00+00:00"
    );
    assert_eq!(
        task_tokens[0].completed_at.to_rfc3339(),
        "2026-05-29T08:53:00+00:00"
    );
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

#[tokio::test]
async fn status_snapshot_reads_nested_payload_text_from_hook_adapter() {
    let storage = Storage::in_memory().await.expect("storage opens");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "status-nested",
            "event_type": "status.snapshot",
            "occurred_at": "2026-05-29T08:05:00Z",
            "session_id": "session-1",
            "payload": {
                "hook_event_name": "PostToolUse",
                "tool_name": "status",
                "raw_text": "Plan: ChatGPT Pro\nModel: GPT-5.1-Codex\nAgentic usage: 41% used\nResets in 1h\nCredits: limited"
            }
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage(&storage, now)
        .await
        .expect("summary builds");

    assert_eq!(summary.provider.usage_percent, Some(41.0));
    assert_eq!(summary.provider.usage_source, "status");
    assert_eq!(summary.provider.plan_label, "ChatGPT Pro");
    assert_eq!(summary.provider.credits_label, "limited");
    assert_eq!(summary.provider.reset_label, "Resets in 1h");
}

#[tokio::test]
async fn cli_rpc_usage_overrides_empty_local_usage() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let cli_usage = CodexCliUsageSnapshot {
        primary: Some(CodexRateLimitWindow {
            used_percent: 12.0,
            window_duration_mins: Some(300),
            resets_at: Some(1_766_948_068),
        }),
        secondary: Some(CodexRateLimitWindow {
            used_percent: 43.0,
            window_duration_mins: Some(10_080),
            resets_at: Some(1_767_407_914),
        }),
        credits: Some(CodexCreditsSnapshot {
            has_credits: true,
            unlimited: false,
            balance: Some("7".to_owned()),
        }),
        plan_type: None,
        account_email: Some("stub@example.com".to_owned()),
        account_plan_type: Some("pro".to_owned()),
    };

    let summary = build_app_summary_from_storage_and_cli_usage(&storage, now, Some(&cli_usage))
        .await
        .expect("summary builds");

    assert_eq!(summary.provider.usage_percent, Some(12.0));
    assert_eq!(summary.provider.usage_source, "official");
    assert_eq!(summary.provider.five_hour_usage_percent, 12.0);
    assert_eq!(summary.provider.five_hour_used_seconds, 2_160);
    assert_eq!(
        summary.provider.five_hour_reset_at.as_deref(),
        Some("2025-12-28T18:54:28+00:00")
    );
    assert_eq!(summary.provider.weekly_usage_percent, Some(43.0));
    assert_eq!(
        summary.provider.weekly_reset_at.as_deref(),
        Some("2026-01-03T02:38:34+00:00")
    );
    assert_eq!(summary.provider.plan_label, "pro");
    assert_eq!(summary.provider.credits_label, "7");
}

#[tokio::test]
async fn app_state_reuses_recent_cli_usage_cache() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let state = AppState::new(storage);
    let fetched_at = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let cli_usage = CodexCliUsageSnapshot {
        primary: Some(CodexRateLimitWindow {
            used_percent: 12.0,
            window_duration_mins: Some(300),
            resets_at: Some(1_766_948_068),
        }),
        secondary: Some(CodexRateLimitWindow {
            used_percent: 43.0,
            window_duration_mins: Some(10_080),
            resets_at: Some(1_767_407_914),
        }),
        credits: None,
        plan_type: Some("plus".to_owned()),
        account_email: None,
        account_plan_type: None,
    };

    state
        .remember_cli_usage(fetched_at, cli_usage.clone())
        .await;

    let cached = state
        .cached_cli_usage(fetched_at + chrono::Duration::minutes(9))
        .await
        .expect("recent cache is available");
    assert_eq!(cached, cli_usage);

    let expired = state
        .cached_cli_usage(fetched_at + chrono::Duration::minutes(11))
        .await;
    assert!(expired.is_none());
}

#[tokio::test]
async fn notification_preferences_default_to_disabled() {
    let storage = Storage::in_memory().await.unwrap();
    let view = harness_bar::commands::notification_preferences_from_storage(&storage)
        .await
        .unwrap();

    assert!(!view.enabled);
}

#[tokio::test]
async fn disabling_notifications_persists_off() {
    let storage = Storage::in_memory().await.unwrap();
    storage
        .set_notification_preference_enabled(true)
        .await
        .unwrap();

    let view = harness_bar::commands::set_notifications_enabled_in_storage(&storage, false)
        .await
        .unwrap();

    assert!(!view.enabled);
    assert!(!storage.notification_preference_enabled().await.unwrap());
}

#[tokio::test]
async fn recent_activity_returns_multiple_events_with_short_session_labels() {
    let storage = Storage::in_memory().await.expect("storage opens");
    for index in 0..6 {
        record_event(
            &storage,
            serde_json::json!({
                "event_id": format!("evt-{index}"),
                "event_type": "task.started",
                "occurred_at": format!("2026-05-29T08:0{index}:00Z"),
                "session_id": "019e6df4-25f0-77c3-9de1-42a1a4d1bad9",
                "task_id": format!("task-{index}")
            }),
        )
        .await;
    }

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage(&storage, now)
        .await
        .expect("summary builds");

    assert_eq!(summary.recent_activity.len(), 6);
    assert_eq!(
        summary.recent_activity[0].session_label.as_deref(),
        Some("019e6df4")
    );
}

#[tokio::test]
async fn recent_activity_keeps_all_current_week_events_and_prunes_older_events() {
    let storage = Storage::in_memory().await.expect("storage opens");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "previous-week",
            "event_type": "task.started",
            "occurred_at": "2026-05-24T23:59:00Z",
            "session_id": "previous-week",
            "task_id": "previous-week-task"
        }),
    )
    .await;
    for index in 0..15 {
        record_event(
            &storage,
            serde_json::json!({
                "event_id": format!("current-week-{index:02}"),
                "event_type": "task.started",
                "occurred_at": format!("2026-05-25T08:{index:02}:00Z"),
                "session_id": "current-week",
                "task_id": format!("current-week-task-{index:02}")
            }),
        )
        .await;
    }

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
    )
    .await
    .expect("summary builds");

    assert_eq!(summary.recent_activity.len(), 15);
    assert_eq!(summary.recent_activity[0].id, "current-week-14");
    assert!(!summary
        .recent_activity
        .iter()
        .any(|activity| activity.id == "previous-week"));

    let stored_events = storage
        .list_codex_events("codex", 100)
        .await
        .expect("events load");
    assert!(!stored_events
        .iter()
        .any(|event| event.event_id == "previous-week"));
}

#[tokio::test]
async fn recent_activity_page_returns_current_week_slice_and_next_offset() {
    let storage = Storage::in_memory().await.expect("storage opens");
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "previous-week",
            "event_type": "task.started",
            "occurred_at": "2026-05-24T23:59:00Z",
            "session_id": "previous-week",
            "task_id": "previous-week-task"
        }),
    )
    .await;
    for index in 0..5 {
        record_event(
            &storage,
            serde_json::json!({
                "event_id": format!("current-week-{index:02}"),
                "event_type": "task.started",
                "occurred_at": format!("2026-05-25T08:{index:02}:00Z"),
                "session_id": "current-week",
                "task_id": format!("current-week-task-{index:02}")
            }),
        )
        .await;
    }
    record_event(
        &storage,
        serde_json::json!({
            "event_id": "status-snapshot",
            "event_type": "status.snapshot",
            "occurred_at": "2026-05-25T08:05:00Z",
            "session_id": "current-week",
            "payload": {"raw_text": "status"}
        }),
    )
    .await;

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let first_page = build_recent_activity_page_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
        0,
        2,
    )
    .await
    .expect("first page builds");
    let second_page = build_recent_activity_page_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
        first_page.next_offset.expect("next page exists"),
        2,
    )
    .await
    .expect("second page builds");
    let final_page = build_recent_activity_page_from_storage_with_timezone(
        &storage,
        now,
        FixedOffset::east_opt(0).unwrap(),
        second_page.next_offset.expect("final page exists"),
        2,
    )
    .await
    .expect("final page builds");

    assert_eq!(
        first_page
            .items
            .iter()
            .map(|activity| activity.id.as_str())
            .collect::<Vec<_>>(),
        vec!["current-week-04", "current-week-03"]
    );
    assert_eq!(first_page.next_offset, Some(2));
    assert_eq!(
        second_page
            .items
            .iter()
            .map(|activity| activity.id.as_str())
            .collect::<Vec<_>>(),
        vec!["current-week-02", "current-week-01"]
    );
    assert_eq!(second_page.next_offset, Some(4));
    assert_eq!(
        final_page
            .items
            .iter()
            .map(|activity| activity.id.as_str())
            .collect::<Vec<_>>(),
        vec!["current-week-00"]
    );
    assert_eq!(final_page.next_offset, None);

    let stored_events = storage
        .list_codex_events("codex", 100)
        .await
        .expect("events load");
    assert!(!stored_events
        .iter()
        .any(|event| event.event_id == "previous-week"));
}

#[tokio::test]
async fn session_summaries_include_only_recent_unclosed_sessions() {
    let storage = Storage::in_memory().await.expect("storage opens");
    for raw in [
        serde_json::json!({
            "event_id": "recent-active",
            "event_type": "task.started",
            "occurred_at": "2026-05-29T08:50:00Z",
            "session_id": "recent-active"
        }),
        serde_json::json!({
            "event_id": "recent-waiting",
            "event_type": "permission.waiting",
            "occurred_at": "2026-05-29T08:45:00Z",
            "session_id": "recent-waiting"
        }),
        serde_json::json!({
            "event_id": "stale-active",
            "event_type": "task.started",
            "occurred_at": "2026-05-29T08:00:00Z",
            "session_id": "stale-active"
        }),
    ] {
        record_event(&storage, raw).await;
    }

    let now = Utc.with_ymd_and_hms(2026, 5, 29, 9, 0, 0).unwrap();
    let summary = build_app_summary_from_storage(&storage, now)
        .await
        .expect("summary builds");

    assert_eq!(summary.session_summaries.len(), 2);
    assert!(summary
        .session_summaries
        .iter()
        .any(|session| session.session_id == "recent-active"));
    let recent_active = summary
        .session_summaries
        .iter()
        .find(|session| session.session_id == "recent-active")
        .expect("recent active session is summarized");
    assert_eq!(recent_active.latest_event_at, "2026-05-29T08:50:00+00:00");
    assert!(summary
        .session_summaries
        .iter()
        .any(|session| session.session_id == "recent-waiting"));
}

async fn record_event(storage: &Storage, raw: serde_json::Value) {
    let event = parse_codex_hook_event(&raw).expect("event parses");
    storage
        .record_codex_event(&event)
        .await
        .expect("event records");
}
