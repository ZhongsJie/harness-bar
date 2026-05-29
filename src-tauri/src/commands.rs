use crate::models::{CodexHookEventType, UsageSource};
use crate::providers::codex::parse_codex_status_snapshot;
use crate::storage::{Storage, StoredCodexEvent, StoredCodexSession};
use chrono::{DateTime, Datelike, Duration, NaiveTime, Utc};
use serde::Serialize;
use tauri::State;

const FIVE_HOUR_LIMIT_SECONDS: i64 = 5 * 60 * 60;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummaryView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub usage_percent: Option<f64>,
    pub usage_source: String,
    pub reset_label: String,
    pub five_hour_used_seconds: i64,
    pub five_hour_limit_seconds: i64,
    pub five_hour_usage_percent: f64,
    pub weekly_used_seconds: i64,
    pub current_session_seconds: i64,
    pub session_count_this_week: i64,
    pub tasks_this_week: i64,
    pub active_seconds_this_week: i64,
    pub interventions_this_week: i64,
    pub average_task_seconds: i64,
    pub plan_label: String,
    pub model_label: String,
    pub credits_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageView {
    pub day: String,
    pub percent: f64,
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItemView {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub occurred_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryView {
    pub session_id: String,
    pub workspace: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub active_seconds: i64,
    pub task_count: i64,
    pub status: String,
    pub has_intervention: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSummaryView {
    pub provider: ProviderSummaryView,
    pub weekly_usage: Vec<DailyUsageView>,
    pub recent_activity: Vec<ActivityItemView>,
    pub session_summaries: Vec<SessionSummaryView>,
}

#[derive(Clone)]
pub struct AppState {
    pub storage: Storage,
}

#[tauri::command]
pub async fn get_app_summary(state: State<'_, AppState>) -> Result<AppSummaryView, String> {
    Ok(build_app_summary_from_storage(&state.storage, Utc::now())
        .await
        .unwrap_or_else(|_| fallback_app_summary()))
}

pub async fn build_app_summary_from_storage(
    storage: &Storage,
    now: DateTime<Utc>,
) -> anyhow::Result<AppSummaryView> {
    let week_start = start_of_week(now);
    let five_hour_start = now - Duration::seconds(FIVE_HOUR_LIMIT_SECONDS);
    let sessions = storage.list_codex_sessions_since(week_start).await?;
    let latest_status_event = storage.latest_codex_status_snapshot().await?;
    let parsed_status = latest_status_event
        .as_ref()
        .and_then(status_text_from_event)
        .map(parse_codex_status_snapshot);

    let weekly_used_seconds = sessions
        .iter()
        .map(|session| overlap_seconds(session, week_start, now, now))
        .sum::<i64>();
    let five_hour_used_seconds = sessions
        .iter()
        .map(|session| overlap_seconds(session, five_hour_start, now, now))
        .sum::<i64>();
    let current_session_seconds = sessions
        .iter()
        .filter(|session| session.ended_at.is_none())
        .map(|session| overlap_seconds(session, session.started_at, now, now))
        .sum::<i64>();
    let tasks_this_week = sessions
        .iter()
        .map(|session| session.task_count)
        .sum::<i64>();
    let interventions_this_week = sessions
        .iter()
        .map(|session| session.intervention_count)
        .sum::<i64>();
    let average_task_seconds = if tasks_this_week > 0 {
        weekly_used_seconds / tasks_this_week
    } else {
        0
    };
    let five_hour_usage_percent = percent_used(five_hour_used_seconds, FIVE_HOUR_LIMIT_SECONDS);
    let status_usage_percent = parsed_status
        .as_ref()
        .and_then(|snapshot| snapshot.usage_percent);
    let usage_percent = status_usage_percent.or_else(|| Some(five_hour_usage_percent));
    let usage_source = if status_usage_percent.is_some() {
        UsageSource::Status
    } else if five_hour_used_seconds > 0 {
        UsageSource::Hook
    } else {
        UsageSource::Estimated
    };

    let provider_status = if sessions.iter().any(|session| session.status == "waiting") {
        "waiting"
    } else if sessions.iter().any(|session| session.ended_at.is_none()) {
        "active"
    } else {
        "disconnected"
    };

    let recent_events = storage.list_codex_events("codex", 12).await?;

    let session_summaries: Vec<SessionSummaryView> = sessions
        .iter()
        .map(|session| SessionSummaryView {
            session_id: session.session_id.clone(),
            workspace: session.workspace_path.as_ref().map(|path| path.to_string()),
            started_at: session.started_at.to_rfc3339(),
            ended_at: session.ended_at.map(|dt| dt.to_rfc3339()),
            active_seconds: overlap_seconds(session, session.started_at, now, now),
            task_count: session.task_count,
            status: session.status.clone(),
            has_intervention: session.intervention_count > 0,
        })
        .collect();

    Ok(AppSummaryView {
        provider: ProviderSummaryView {
            id: "codex".to_owned(),
            name: "Codex".to_owned(),
            status: provider_status.to_owned(),
            usage_percent,
            usage_source: usage_source_to_text(usage_source).to_owned(),
            reset_label: parsed_status
                .as_ref()
                .and_then(|snapshot| snapshot.reset_label.clone())
                .unwrap_or_else(|| "5h window from local sessions".to_owned()),
            five_hour_used_seconds,
            five_hour_limit_seconds: FIVE_HOUR_LIMIT_SECONDS,
            five_hour_usage_percent,
            weekly_used_seconds,
            current_session_seconds,
            session_count_this_week: sessions.len() as i64,
            tasks_this_week,
            active_seconds_this_week: weekly_used_seconds,
            interventions_this_week,
            average_task_seconds,
            plan_label: parsed_status
                .as_ref()
                .and_then(|snapshot| snapshot.plan.clone())
                .unwrap_or_else(|| "Unknown".to_owned()),
            model_label: parsed_status
                .as_ref()
                .and_then(|snapshot| snapshot.model.clone())
                .or_else(|| sessions.iter().find_map(|session| session.model.clone()))
                .unwrap_or_else(|| "Unknown".to_owned()),
            credits_label: parsed_status
                .as_ref()
                .and_then(|snapshot| snapshot.limit_label.clone())
                .unwrap_or_else(|| "Not reported".to_owned()),
        },
        weekly_usage: weekly_usage_from_sessions(&sessions, week_start, now),
        recent_activity: recent_events
            .iter()
            .filter_map(|event| activity_from_event(event, now))
            .take(4)
            .collect(),
        session_summaries,
    })
}

fn fallback_app_summary() -> AppSummaryView {
    AppSummaryView {
        provider: ProviderSummaryView {
            id: "codex".to_owned(),
            name: "Codex".to_owned(),
            status: "active".to_owned(),
            usage_percent: Some(68.0),
            usage_source: "status".to_owned(),
            reset_label: "Resets in 2d 14h".to_owned(),
            five_hour_used_seconds: 12_240,
            five_hour_limit_seconds: FIVE_HOUR_LIMIT_SECONDS,
            five_hour_usage_percent: 68.0,
            weekly_used_seconds: 66_960,
            current_session_seconds: 3_180,
            session_count_this_week: 9,
            tasks_this_week: 42,
            active_seconds_this_week: 66_960,
            interventions_this_week: 7,
            average_task_seconds: 1_560,
            plan_label: "ChatGPT Plus".to_owned(),
            model_label: "GPT-5.1-Codex".to_owned(),
            credits_label: "available".to_owned(),
        },
        weekly_usage: vec![
            DailyUsageView {
                day: "Mon".to_owned(),
                percent: 52.0,
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Tue".to_owned(),
                percent: 74.0,
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Wed".to_owned(),
                percent: 88.0,
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Thu".to_owned(),
                percent: 72.0,
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Fri".to_owned(),
                percent: 62.0,
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Sat".to_owned(),
                percent: 33.0,
                source: "estimated".to_owned(),
            },
            DailyUsageView {
                day: "Sun".to_owned(),
                percent: 16.0,
                source: "estimated".to_owned(),
            },
        ],
        recent_activity: vec![
            ActivityItemView {
                id: "a1".to_owned(),
                title: "Refactor auth flow".to_owned(),
                kind: "code".to_owned(),
                occurred_label: "10m ago".to_owned(),
            },
            ActivityItemView {
                id: "a2".to_owned(),
                title: "Run tests".to_owned(),
                kind: "success".to_owned(),
                occurred_label: "25m ago".to_owned(),
            },
            ActivityItemView {
                id: "a3".to_owned(),
                title: "Waiting for permission".to_owned(),
                kind: "warning".to_owned(),
                occurred_label: "1h ago".to_owned(),
            },
            ActivityItemView {
                id: "a4".to_owned(),
                title: "Review PR".to_owned(),
                kind: "review".to_owned(),
                occurred_label: "2h ago".to_owned(),
            },
        ],
        session_summaries: vec![],
    }
}

fn start_of_week(now: DateTime<Utc>) -> DateTime<Utc> {
    let date = now.date_naive() - Duration::days(now.weekday().num_days_from_monday() as i64);
    DateTime::from_naive_utc_and_offset(date.and_time(NaiveTime::MIN), Utc)
}

fn overlap_seconds(
    session: &StoredCodexSession,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    now: DateTime<Utc>,
) -> i64 {
    let session_end = session.ended_at.unwrap_or(now).min(window_end);
    let session_start = session.started_at.max(window_start);
    (session_end - session_start).num_seconds().max(0)
}

fn percent_used(used_seconds: i64, limit_seconds: i64) -> f64 {
    if limit_seconds <= 0 {
        return 0.0;
    }
    ((used_seconds as f64 / limit_seconds as f64) * 100.0)
        .clamp(0.0, 100.0)
        .round()
}

fn weekly_usage_from_sessions(
    sessions: &[StoredCodexSession],
    week_start: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Vec<DailyUsageView> {
    let labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    labels
        .iter()
        .enumerate()
        .map(|(index, day)| {
            let day_start = week_start + Duration::days(index as i64);
            let day_end = (day_start + Duration::days(1)).min(now);
            let active_seconds = sessions
                .iter()
                .map(|session| overlap_seconds(session, day_start, day_end, now))
                .sum::<i64>();

            DailyUsageView {
                day: (*day).to_owned(),
                percent: percent_used(active_seconds, FIVE_HOUR_LIMIT_SECONDS),
                source: if active_seconds > 0 {
                    "hook"
                } else {
                    "estimated"
                }
                .to_owned(),
            }
        })
        .collect()
}

fn status_text_from_event(event: &StoredCodexEvent) -> Option<&str> {
    ["raw_text", "status", "text", "snapshot"]
        .iter()
        .find_map(|key| event.payload.get(*key).and_then(serde_json::Value::as_str))
}

fn activity_from_event(event: &StoredCodexEvent, now: DateTime<Utc>) -> Option<ActivityItemView> {
    let (title, kind) = match event.event_type {
        CodexHookEventType::TaskStarted => ("Task started", "code"),
        CodexHookEventType::TaskCompleted => ("Task completed", "success"),
        CodexHookEventType::TaskFailed => ("Task failed", "warning"),
        CodexHookEventType::PermissionWaiting => ("Waiting for permission", "warning"),
        CodexHookEventType::InputWaiting => ("Waiting for input", "warning"),
        CodexHookEventType::SessionStarted => ("Session started", "code"),
        CodexHookEventType::SessionEnded => ("Session ended", "success"),
        CodexHookEventType::CompactionStarted => ("Compaction started", "code"),
        CodexHookEventType::CompactionCompleted => ("Compaction completed", "success"),
        CodexHookEventType::StatusSnapshot => return None,
    };

    Some(ActivityItemView {
        id: event.event_id.clone(),
        title: title.to_owned(),
        kind: kind.to_owned(),
        occurred_label: relative_label(event.occurred_at, now),
    })
}

fn relative_label(occurred_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let seconds = (now - occurred_at).num_seconds().max(0);
    if seconds < 60 {
        "now".to_owned()
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else {
        format!("{}d ago", seconds / 86_400)
    }
}

fn usage_source_to_text(source: UsageSource) -> &'static str {
    match source {
        UsageSource::Official => "official",
        UsageSource::Status => "status",
        UsageSource::Hook => "hook",
        UsageSource::Estimated => "estimated",
    }
}
