use crate::codex_tokens::{parse_codex_transcript_tokens, CodexTranscriptTokenUsage};
use crate::macos_notifications::NotificationSystemStatus;
use crate::models::{CodexHookEventType, UsageSource};
use crate::providers::codex::parse_codex_status_snapshot;
use crate::providers::codex_usage::{fetch_codex_cli_usage, CodexCliUsageSnapshot};
use crate::storage::{CodexTaskTokenRecord, Storage, StoredCodexEvent, StoredCodexSession};
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, Local, NaiveTime, Offset, TimeZone, Timelike, Utc,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, LogicalSize, Manager, Size, State, Wry};
use tokio::sync::Mutex;

const FIVE_HOUR_LIMIT_SECONDS: i64 = 5 * 60 * 60;
const SESSION_ACTIVE_TTL_SECONDS: i64 = 30 * 60;
const CLI_USAGE_CACHE_TTL_SECONDS: i64 = 10 * 60;
const DEFAULT_ACTIVITY_PAGE_SIZE: u32 = 20;
const MAX_ACTIVITY_PAGE_SIZE: u32 = 100;
const POPOVER_WIDTH: f64 = 400.0;
const MIN_POPOVER_HEIGHT: f64 = 320.0;
const MAX_POPOVER_HEIGHT: f64 = 1100.0;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummaryView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub usage_percent: Option<f64>,
    pub usage_source: String,
    pub reset_label: String,
    pub five_hour_reset_at: Option<String>,
    pub five_hour_used_seconds: i64,
    pub five_hour_limit_seconds: i64,
    pub five_hour_usage_percent: f64,
    pub weekly_usage_percent: Option<f64>,
    pub weekly_reset_at: Option<String>,
    pub weekly_used_seconds: i64,
    pub current_session_seconds: i64,
    pub session_count_this_week: i64,
    pub tasks_this_week: i64,
    pub token_count_this_week: Option<i64>,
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
    pub hourly_percents: Vec<f64>,
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItemView {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub occurred_label: String,
    pub session_label: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPageView {
    pub items: Vec<ActivityItemView>,
    pub next_offset: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryView {
    pub session_id: String,
    pub workspace: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub latest_event_at: String,
    pub active_seconds: i64,
    pub task_count: i64,
    pub token_count: Option<i64>,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferencesView {
    pub enabled: bool,
    pub system_status: NotificationSystemStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatusView {
    pub codex_hooks_installed: bool,
    pub notifications: NotificationPreferencesView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexHookInstallView {
    pub config_path: PathBuf,
    pub hook_path: PathBuf,
    pub enrichment_path: PathBuf,
}

#[derive(Clone)]
pub struct AppState {
    pub storage: Storage,
    cli_usage_cache: Arc<Mutex<Option<CachedCodexCliUsage>>>,
}

#[derive(Clone)]
struct CachedCodexCliUsage {
    fetched_at: DateTime<Utc>,
    snapshot: CodexCliUsageSnapshot,
}

impl AppState {
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            cli_usage_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn remember_cli_usage(
        &self,
        fetched_at: DateTime<Utc>,
        snapshot: CodexCliUsageSnapshot,
    ) {
        *self.cli_usage_cache.lock().await = Some(CachedCodexCliUsage {
            fetched_at,
            snapshot,
        });
    }

    pub async fn cached_cli_usage(&self, now: DateTime<Utc>) -> Option<CodexCliUsageSnapshot> {
        let cache = self.cli_usage_cache.lock().await;
        let cached = cache.as_ref()?;
        if now - cached.fetched_at > Duration::seconds(CLI_USAGE_CACHE_TTL_SECONDS) {
            return None;
        }
        Some(cached.snapshot.clone())
    }

    async fn cli_usage_with_cache(&self, now: DateTime<Utc>) -> Option<CodexCliUsageSnapshot> {
        match fetch_codex_cli_usage().await {
            Ok(snapshot) => {
                self.remember_cli_usage(now, snapshot.clone()).await;
                Some(snapshot)
            }
            Err(_) => self.cached_cli_usage(now).await,
        }
    }
}

#[tauri::command]
pub async fn get_app_summary(state: State<'_, AppState>) -> Result<AppSummaryView, String> {
    let now = Utc::now();
    let cli_usage = state.cli_usage_with_cache(now).await;
    Ok(
        build_app_summary_from_storage_and_cli_usage(&state.storage, now, cli_usage.as_ref())
            .await
            .unwrap_or_else(|_| fallback_app_summary()),
    )
}

#[tauri::command]
pub async fn get_recent_activity_page(
    state: State<'_, AppState>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<ActivityPageView, String> {
    build_recent_activity_page_from_storage(
        &state.storage,
        Utc::now(),
        offset.unwrap_or(0),
        limit.unwrap_or(DEFAULT_ACTIVITY_PAGE_SIZE),
    )
    .await
    .map_err(|error| error.to_string())
}

pub async fn notification_preferences_from_storage(
    storage: &Storage,
) -> anyhow::Result<NotificationPreferencesView> {
    let mut enabled = storage.notification_preference_enabled().await?;
    let system_status = crate::macos_notifications::system_status();
    if enabled && !crate::macos_notifications::system_status_is_usable(&system_status) {
        storage.set_notification_preference_enabled(false).await?;
        enabled = false;
    }
    Ok(NotificationPreferencesView {
        enabled,
        system_status,
    })
}

pub async fn set_notifications_enabled_in_storage(
    storage: &Storage,
    enabled: bool,
) -> anyhow::Result<NotificationPreferencesView> {
    if !enabled {
        storage.set_notification_preference_enabled(false).await?;
        return notification_preferences_from_storage(storage).await;
    }

    let initial_status = crate::macos_notifications::system_status();
    eprintln!(
        "[harness-bar] notification enable requested: initial authorization={}, alert={}, notificationCenter={}",
        initial_status.authorization_status,
        initial_status.alert_setting,
        initial_status.notification_center_setting
    );
    let permitted = crate::macos_notifications::request_authorization();
    let final_status = crate::macos_notifications::system_status();
    let final_enabled =
        permitted && crate::macos_notifications::system_status_is_usable(&final_status);
    eprintln!(
        "[harness-bar] notification enable resolved: permitted={}, enabled={}, final authorization={}, alert={}, notificationCenter={}",
        permitted,
        final_enabled,
        final_status.authorization_status,
        final_status.alert_setting,
        final_status.notification_center_setting
    );
    storage
        .set_notification_preference_enabled(final_enabled)
        .await?;
    Ok(NotificationPreferencesView {
        enabled: final_enabled,
        system_status: final_status,
    })
}

#[tauri::command]
pub async fn get_notification_preferences(
    state: State<'_, AppState>,
) -> Result<NotificationPreferencesView, String> {
    notification_preferences_from_storage(&state.storage)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn set_notifications_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<NotificationPreferencesView, String> {
    set_notifications_enabled_in_storage(&state.storage, enabled)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_setup_status(state: State<'_, AppState>) -> Result<SetupStatusView, String> {
    let codex_home =
        crate::codex_hook_installer::default_codex_home().map_err(|error| error.to_string())?;
    let codex_hooks_installed = crate::codex_hook_installer::codex_hooks_installed(&codex_home)
        .map_err(|error| error.to_string())?;
    let notifications = notification_preferences_from_storage(&state.storage)
        .await
        .map_err(|error| error.to_string())?;
    Ok(SetupStatusView {
        codex_hooks_installed,
        notifications,
    })
}

#[tauri::command]
pub fn install_codex_hooks() -> Result<CodexHookInstallView, String> {
    let codex_home =
        crate::codex_hook_installer::default_codex_home().map_err(|error| error.to_string())?;
    let result = crate::codex_hook_installer::install_bundled_codex_hooks(codex_home)
        .map_err(|error| error.to_string())?;
    Ok(CodexHookInstallView {
        config_path: result.config_path,
        hook_path: result.hook_path,
        enrichment_path: result.enrichment_path,
    })
}

#[tauri::command]
pub fn uninstall_codex_hooks() -> Result<CodexHookInstallView, String> {
    let codex_home =
        crate::codex_hook_installer::default_codex_home().map_err(|error| error.to_string())?;
    let result = crate::codex_hook_installer::uninstall_codex_hooks(&codex_home)
        .map_err(|error| error.to_string())?;
    Ok(CodexHookInstallView {
        config_path: result.config_path,
        hook_path: result.hook_path,
        enrichment_path: result.enrichment_path,
    })
}

#[tauri::command]
pub fn hide_popover(app_handle: AppHandle<Wry>) {
    crate::menubar::hide_popover(&app_handle);
    crate::overlay_window::hide_overlay(&app_handle);
}

#[tauri::command]
pub fn show_overflow_overlay(
    app_handle: AppHandle<Wry>,
    kind: String,
    anchor_y: Option<f64>,
    item_count: Option<u32>,
) -> Result<(), String> {
    let kind = crate::overlay_window::OverlayKind::from_str(&kind)
        .ok_or_else(|| format!("unknown overflow overlay kind: {kind}"))?;
    crate::overlay_window::show_overlay(&app_handle, kind, anchor_y, item_count.unwrap_or(0))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn hide_overflow_overlay(app_handle: AppHandle<Wry>) {
    crate::overlay_window::hide_overlay(&app_handle);
}

#[tauri::command]
pub fn quit_harness_bar(app_handle: AppHandle<Wry>) {
    app_handle.exit(0);
}

#[tauri::command]
pub fn resize_popover_height(app_handle: AppHandle<Wry>, height: f64) {
    let Some(window) = app_handle.get_webview_window("main") else {
        return;
    };
    let clamped_height = height.clamp(MIN_POPOVER_HEIGHT, MAX_POPOVER_HEIGHT);
    let _ = window.set_size(Size::Logical(LogicalSize::new(
        POPOVER_WIDTH,
        clamped_height,
    )));
}

#[tauri::command]
pub async fn activate_agent_session(
    state: State<'_, AppState>,
    app_handle: AppHandle<Wry>,
    session_id: String,
) -> Result<crate::session_activation::ActivationResult, String> {
    crate::session_activation::activate_session(&state.storage, &app_handle, &session_id)
        .await
        .map_err(|error| error.to_string())
}

pub async fn build_app_summary_from_storage(
    storage: &Storage,
    now: DateTime<Utc>,
) -> anyhow::Result<AppSummaryView> {
    build_app_summary_from_storage_and_cli_usage(storage, now, None).await
}

pub async fn build_app_summary_from_storage_with_timezone(
    storage: &Storage,
    now: DateTime<Utc>,
    timezone: FixedOffset,
) -> anyhow::Result<AppSummaryView> {
    build_app_summary_from_storage_and_cli_usage_for_timezone(storage, now, None, timezone).await
}

pub async fn build_recent_activity_page_from_storage(
    storage: &Storage,
    now: DateTime<Utc>,
    offset: u32,
    limit: u32,
) -> anyhow::Result<ActivityPageView> {
    build_recent_activity_page_from_storage_with_timezone(
        storage,
        now,
        local_timezone_offset(now),
        offset,
        limit,
    )
    .await
}

pub async fn build_recent_activity_page_from_storage_with_timezone(
    storage: &Storage,
    now: DateTime<Utc>,
    timezone: FixedOffset,
    offset: u32,
    limit: u32,
) -> anyhow::Result<ActivityPageView> {
    let week_start = start_of_week(now, timezone);
    storage
        .delete_codex_events_before("codex", week_start)
        .await?;
    let limit = limit.clamp(1, MAX_ACTIVITY_PAGE_SIZE) as usize;
    let offset = offset as usize;
    let activities = storage
        .list_codex_events_since("codex", week_start)
        .await?
        .iter()
        .filter_map(|event| activity_from_event(event, now))
        .collect::<Vec<_>>();
    let items = activities
        .iter()
        .skip(offset)
        .take(limit)
        .cloned()
        .collect::<Vec<_>>();
    let next_offset = (offset + items.len() < activities.len()).then_some((offset + limit) as u32);

    Ok(ActivityPageView { items, next_offset })
}

pub async fn build_app_summary_from_storage_and_cli_usage(
    storage: &Storage,
    now: DateTime<Utc>,
    cli_usage: Option<&CodexCliUsageSnapshot>,
) -> anyhow::Result<AppSummaryView> {
    build_app_summary_from_storage_and_cli_usage_for_timezone(
        storage,
        now,
        cli_usage,
        local_timezone_offset(now),
    )
    .await
}

async fn build_app_summary_from_storage_and_cli_usage_for_timezone(
    storage: &Storage,
    now: DateTime<Utc>,
    cli_usage: Option<&CodexCliUsageSnapshot>,
    timezone: FixedOffset,
) -> anyhow::Result<AppSummaryView> {
    let week_start = start_of_week(now, timezone);
    let five_hour_start = now - Duration::seconds(FIVE_HOUR_LIMIT_SECONDS);
    storage
        .delete_codex_events_before("codex", week_start)
        .await?;
    let sessions = storage.list_codex_sessions_since(week_start).await?;
    let live_sessions: Vec<&StoredCodexSession> = sessions
        .iter()
        .filter(|session| is_live_session(session, now))
        .collect();
    let latest_status_event = storage.latest_codex_status_snapshot().await?;
    let parsed_status = latest_status_event
        .as_ref()
        .and_then(status_text_from_event)
        .map(parse_codex_status_snapshot);

    let weekly_used_seconds = sessions
        .iter()
        .map(|session| overlap_seconds(session, week_start, now, now))
        .sum::<i64>();
    let local_five_hour_used_seconds = sessions
        .iter()
        .map(|session| overlap_seconds(session, five_hour_start, now, now))
        .sum::<i64>();
    let current_session_seconds = sessions
        .iter()
        .filter(|session| is_live_session(session, now))
        .map(|session| overlap_seconds(session, session.started_at, now, now))
        .sum::<i64>();
    let tasks_this_week = sessions
        .iter()
        .map(|session| session.task_count)
        .sum::<i64>();
    let token_usage_by_session = token_usage_by_session(storage, &sessions).await?;
    let token_count_this_week = sum_optional_tokens(
        sessions
            .iter()
            .filter_map(|session| token_usage_by_session.get(&session.session_id))
            .filter_map(|usage| usage.session_total_tokens),
    );
    let interventions_this_week = sessions
        .iter()
        .map(|session| session.intervention_count)
        .sum::<i64>();
    let average_task_seconds = if tasks_this_week > 0 {
        weekly_used_seconds / tasks_this_week
    } else {
        0
    };
    let cli_primary = cli_usage.and_then(|snapshot| snapshot.primary.as_ref());
    let cli_secondary = cli_usage.and_then(|snapshot| snapshot.secondary.as_ref());
    let five_hour_limit_seconds = cli_primary
        .and_then(|window| window.window_duration_mins)
        .map(|minutes| minutes * 60)
        .unwrap_or(FIVE_HOUR_LIMIT_SECONDS);
    let five_hour_usage_percent = cli_primary
        .map(|window| window.used_percent)
        .unwrap_or_else(|| percent_used(local_five_hour_used_seconds, five_hour_limit_seconds));
    let five_hour_used_seconds = cli_primary
        .map(|_| {
            ((five_hour_limit_seconds as f64 * five_hour_usage_percent) / 100.0).round() as i64
        })
        .unwrap_or(local_five_hour_used_seconds);
    let status_usage_percent = parsed_status
        .as_ref()
        .and_then(|snapshot| snapshot.usage_percent);
    let cli_usage_percent = cli_primary.map(|window| window.used_percent);
    let usage_percent = cli_usage_percent
        .or(status_usage_percent)
        .or_else(|| Some(five_hour_usage_percent));
    let usage_source = if cli_usage_percent.is_some() {
        UsageSource::Official
    } else if status_usage_percent.is_some() {
        UsageSource::Status
    } else if five_hour_used_seconds > 0 {
        UsageSource::Hook
    } else {
        UsageSource::Estimated
    };

    let provider_status = if live_sessions
        .iter()
        .any(|session| session.status == "waiting")
    {
        "waiting"
    } else if !live_sessions.is_empty() {
        "active"
    } else {
        "disconnected"
    };

    let recent_events = storage.list_codex_events_since("codex", week_start).await?;

    let session_summaries: Vec<SessionSummaryView> = live_sessions
        .iter()
        .map(|session| SessionSummaryView {
            session_id: session.session_id.clone(),
            workspace: session.workspace_path.as_ref().map(|path| path.to_string()),
            started_at: session.started_at.to_rfc3339(),
            ended_at: session.ended_at.map(|dt| dt.to_rfc3339()),
            latest_event_at: session.latest_event_at.to_rfc3339(),
            active_seconds: overlap_seconds(session, session.started_at, now, now),
            task_count: session.task_count,
            token_count: token_usage_by_session
                .get(&session.session_id)
                .and_then(|usage| usage.session_total_tokens),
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
            five_hour_reset_at: cli_primary.and_then(cli_reset_at),
            five_hour_used_seconds,
            five_hour_limit_seconds,
            five_hour_usage_percent,
            weekly_usage_percent: cli_secondary.map(|window| window.used_percent),
            weekly_reset_at: cli_secondary.and_then(cli_reset_at),
            weekly_used_seconds,
            current_session_seconds,
            session_count_this_week: sessions.len() as i64,
            tasks_this_week,
            token_count_this_week,
            active_seconds_this_week: weekly_used_seconds,
            interventions_this_week,
            average_task_seconds,
            plan_label: cli_usage
                .and_then(|snapshot| {
                    snapshot
                        .account_plan_type
                        .clone()
                        .or_else(|| snapshot.plan_type.clone())
                })
                .or_else(|| {
                    parsed_status
                        .as_ref()
                        .and_then(|snapshot| snapshot.plan.clone())
                })
                .unwrap_or_else(|| "Unknown".to_owned()),
            model_label: parsed_status
                .as_ref()
                .and_then(|snapshot| snapshot.model.clone())
                .or_else(|| sessions.iter().find_map(|session| session.model.clone()))
                .unwrap_or_else(|| "Unknown".to_owned()),
            credits_label: cli_usage
                .and_then(cli_credits_label)
                .or_else(|| {
                    parsed_status
                        .as_ref()
                        .and_then(|snapshot| snapshot.limit_label.clone())
                })
                .unwrap_or_else(|| "Not reported".to_owned()),
        },
        weekly_usage: weekly_token_usage_from_sessions(
            &sessions,
            &token_usage_by_session,
            week_start,
            now,
            timezone,
        ),
        recent_activity: recent_events
            .iter()
            .filter_map(|event| activity_from_event(event, now))
            .collect(),
        session_summaries,
    })
}

fn cli_reset_at(window: &crate::providers::codex_usage::CodexRateLimitWindow) -> Option<String> {
    window
        .resets_at
        .and_then(|seconds| DateTime::<Utc>::from_timestamp(seconds, 0))
        .map(|reset| reset.to_rfc3339())
}

fn cli_credits_label(snapshot: &CodexCliUsageSnapshot) -> Option<String> {
    snapshot.credits.as_ref().and_then(|credits| {
        if credits.unlimited {
            Some("unlimited".to_owned())
        } else {
            credits.balance.clone()
        }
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
            five_hour_reset_at: None,
            five_hour_used_seconds: 12_240,
            five_hour_limit_seconds: FIVE_HOUR_LIMIT_SECONDS,
            five_hour_usage_percent: 68.0,
            weekly_usage_percent: None,
            weekly_reset_at: None,
            weekly_used_seconds: 66_960,
            current_session_seconds: 3_180,
            session_count_this_week: 9,
            tasks_this_week: 42,
            token_count_this_week: None,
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
                hourly_percents: fallback_hourly_percents(52.0),
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Tue".to_owned(),
                percent: 74.0,
                hourly_percents: fallback_hourly_percents(74.0),
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Wed".to_owned(),
                percent: 88.0,
                hourly_percents: fallback_hourly_percents(88.0),
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Thu".to_owned(),
                percent: 72.0,
                hourly_percents: fallback_hourly_percents(72.0),
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Fri".to_owned(),
                percent: 62.0,
                hourly_percents: fallback_hourly_percents(62.0),
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Sat".to_owned(),
                percent: 33.0,
                hourly_percents: fallback_hourly_percents(33.0),
                source: "estimated".to_owned(),
            },
            DailyUsageView {
                day: "Sun".to_owned(),
                percent: 16.0,
                hourly_percents: fallback_hourly_percents(16.0),
                source: "estimated".to_owned(),
            },
        ],
        recent_activity: vec![
            ActivityItemView {
                id: "a1".to_owned(),
                title: "Refactor auth flow".to_owned(),
                kind: "code".to_owned(),
                occurred_label: "10m ago".to_owned(),
                session_label: Some("019e6df4".to_owned()),
            },
            ActivityItemView {
                id: "a2".to_owned(),
                title: "Run tests".to_owned(),
                kind: "success".to_owned(),
                occurred_label: "25m ago".to_owned(),
                session_label: Some("019e6df4".to_owned()),
            },
            ActivityItemView {
                id: "a3".to_owned(),
                title: "Waiting for permission".to_owned(),
                kind: "warning".to_owned(),
                occurred_label: "1h ago".to_owned(),
                session_label: Some("019e6df4".to_owned()),
            },
            ActivityItemView {
                id: "a4".to_owned(),
                title: "Review PR".to_owned(),
                kind: "review".to_owned(),
                occurred_label: "2h ago".to_owned(),
                session_label: None,
            },
        ],
        session_summaries: vec![],
    }
}

async fn token_usage_by_session(
    storage: &Storage,
    sessions: &[StoredCodexSession],
) -> anyhow::Result<HashMap<String, CodexTranscriptTokenUsage>> {
    let mut usage_by_session = HashMap::new();
    for session in sessions {
        let events = storage
            .list_codex_events_for_session(&session.session_id)
            .await?;
        let Some(transcript_path) = events.iter().find_map(transcript_path_from_event) else {
            continue;
        };
        let Ok(usage) = parse_codex_transcript_tokens(&transcript_path) else {
            continue;
        };
        let task_records = usage
            .tasks
            .iter()
            .map(|task| CodexTaskTokenRecord {
                turn_id: task.turn_id.clone(),
                started_at: task.started_at,
                completed_at: task.completed_at,
                token_count: task.token_count,
            })
            .collect::<Vec<_>>();
        storage
            .upsert_codex_task_token_usages(&session.session_id, &task_records)
            .await?;
        usage_by_session.insert(session.session_id.clone(), usage);
    }
    Ok(usage_by_session)
}

fn transcript_path_from_event(event: &StoredCodexEvent) -> Option<PathBuf> {
    string_field_recursive(&event.payload, "transcript_path").map(PathBuf::from)
}

fn string_field_recursive(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            value.as_object().and_then(|object| {
                object
                    .values()
                    .find_map(|child| string_field_recursive(child, key))
            })
        })
}

fn sum_optional_tokens(tokens: impl Iterator<Item = i64>) -> Option<i64> {
    let mut seen = false;
    let total = tokens.inspect(|_| seen = true).sum::<i64>();
    seen.then_some(total)
}

fn local_timezone_offset(now: DateTime<Utc>) -> FixedOffset {
    now.with_timezone(&Local).offset().fix()
}

fn start_of_week(now: DateTime<Utc>, timezone: FixedOffset) -> DateTime<Utc> {
    let local_now = now.with_timezone(&timezone);
    let date =
        local_now.date_naive() - Duration::days(local_now.weekday().num_days_from_monday() as i64);
    timezone
        .from_local_datetime(&date.and_time(NaiveTime::MIN))
        .single()
        .expect("fixed offset local midnight is unambiguous")
        .with_timezone(&Utc)
}

fn overlap_seconds(
    session: &StoredCodexSession,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    now: DateTime<Utc>,
) -> i64 {
    let session_end = session
        .ended_at
        .unwrap_or_else(|| {
            if is_live_session(session, now) {
                now
            } else {
                session.latest_event_at
            }
        })
        .min(window_end);
    let session_start = session.started_at.max(window_start);
    (session_end - session_start).num_seconds().max(0)
}

fn is_live_session(session: &StoredCodexSession, now: DateTime<Utc>) -> bool {
    session.ended_at.is_none()
        && session.latest_event_at >= now - Duration::seconds(SESSION_ACTIVE_TTL_SECONDS)
}

fn percent_used(used_seconds: i64, limit_seconds: i64) -> f64 {
    if limit_seconds <= 0 {
        return 0.0;
    }
    ((used_seconds as f64 / limit_seconds as f64) * 100.0)
        .clamp(0.0, 100.0)
        .round()
}

fn weekly_token_usage_from_sessions(
    sessions: &[StoredCodexSession],
    token_usage_by_session: &HashMap<String, CodexTranscriptTokenUsage>,
    week_start: DateTime<Utc>,
    now: DateTime<Utc>,
    timezone: FixedOffset,
) -> Vec<DailyUsageView> {
    let labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut hourly_tokens = [[0_i64; 24]; 7];
    let local_week_start = week_start.with_timezone(&timezone).date_naive();
    for session in sessions {
        let Some(usage) = token_usage_by_session.get(&session.session_id) else {
            continue;
        };
        for task in &usage.tasks {
            if task.completed_at < week_start || task.completed_at > now {
                continue;
            }
            let local_completed_at = task.completed_at.with_timezone(&timezone);
            let day_index = (local_completed_at.date_naive() - local_week_start).num_days();
            if !(0..7).contains(&day_index) {
                continue;
            }
            hourly_tokens[day_index as usize][local_completed_at.hour() as usize] +=
                task.token_count;
        }
    }
    let max_hourly_tokens = hourly_tokens
        .iter()
        .flat_map(|day| day.iter())
        .copied()
        .max()
        .unwrap_or(0);
    let max_daily_tokens = hourly_tokens
        .iter()
        .map(|day| day.iter().sum::<i64>())
        .max()
        .unwrap_or(0);

    if max_hourly_tokens > 0 {
        return labels
            .iter()
            .enumerate()
            .map(|(index, day)| {
                let day_tokens = hourly_tokens[index].iter().sum::<i64>();
                DailyUsageView {
                    day: (*day).to_owned(),
                    percent: percent_used(day_tokens, max_daily_tokens),
                    hourly_percents: hourly_tokens[index]
                        .iter()
                        .map(|tokens| percent_used(*tokens, max_hourly_tokens))
                        .collect(),
                    source: if day_tokens > 0 { "hook" } else { "estimated" }.to_owned(),
                }
            })
            .collect();
    }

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
                hourly_percents: fallback_hourly_percents(percent_used(
                    active_seconds,
                    FIVE_HOUR_LIMIT_SECONDS,
                )),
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

fn fallback_hourly_percents(percent: f64) -> Vec<f64> {
    vec![percent; 24]
}

fn status_text_from_event(event: &StoredCodexEvent) -> Option<&str> {
    status_text_from_value(&event.payload)
}

fn status_text_from_value(value: &serde_json::Value) -> Option<&str> {
    [
        "raw_text", "status", "text", "snapshot", "content", "output",
    ]
    .iter()
    .find_map(|key| value.get(*key).and_then(serde_json::Value::as_str))
    .or_else(|| {
        ["payload", "tool_response", "response", "result"]
            .iter()
            .filter_map(|key| value.get(*key))
            .find_map(status_text_from_value)
    })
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
        session_label: event.session_id.as_deref().map(short_session_label),
    })
}

fn short_session_label(session_id: &str) -> String {
    session_id.chars().take(8).collect()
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
