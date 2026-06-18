use crate::agent_hooks::{agent_event_to_codex_event, parse_provider_hook, CODEX_PROVIDER_ID};
use crate::models::CodexHookEventType;
use crate::notifications::{system_notification_from_event, SystemNotification};
use crate::storage::{Storage, StoredCodexEvent};
use anyhow::Result;
use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io;
use std::net::SocketAddr;
use tauri::{AppHandle, Emitter, Wry};

pub const DEFAULT_HOOK_PORT: u16 = 17382;
const SUMMARY_UPDATED_EVENT: &str = "harness-bar://summary-updated";

#[derive(Clone)]
pub struct HookServerState {
    pub storage: Storage,
    pub app_handle: Option<AppHandle<Wry>>,
}

pub fn router(state: HookServerState) -> Router {
    Router::new()
        .route("/hooks/:provider", post(receive_provider_hook))
        .route("/debug/notification", post(debug_notification))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DebugNotificationRequest {
    title: Option<String>,
    body: Option<String>,
    session_id: Option<String>,
    event_id: Option<String>,
    kind: Option<String>,
    force: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotificationGate {
    Disabled,
    Enabled,
}

impl NotificationGate {
    fn as_str(self) -> &'static str {
        match self {
            NotificationGate::Disabled => "disabled",
            NotificationGate::Enabled => "enabled",
        }
    }
}

pub async fn ingest_codex_hook(
    storage: &Storage,
    payload: &Value,
) -> Result<crate::models::CodexHookEvent> {
    ingest_provider_hook(storage, CODEX_PROVIDER_ID, payload).await
}

pub async fn ingest_provider_hook(
    storage: &Storage,
    provider_id: &str,
    payload: &Value,
) -> Result<crate::models::CodexHookEvent> {
    let agent_event = parse_provider_hook(provider_id, payload)?;
    let event = agent_event_to_codex_event(agent_event)?;
    storage.record_codex_event(&event).await?;
    Ok(event)
}

async fn receive_provider_hook(
    State(state): State<HookServerState>,
    AxumPath(provider): AxumPath<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let event = ingest_provider_hook(&state.storage, &provider, &payload)
        .await
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))?;
    if let Some(session_id) = event.session_id.clone() {
        let storage = state.storage.clone();
        tauri::async_runtime::spawn(async move {
            crate::session_activation::refresh_ghostty_locator(&storage, &session_id).await;
        });
    }
    if let Some(app_handle) = state.app_handle.as_ref() {
        let _ = app_handle.emit(SUMMARY_UPDATED_EVENT, ());
    }
    notify_event_if_needed(state.app_handle.as_ref(), &state.storage, &event).await;
    Ok(Json(json!({ "ok": true, "event_id": event.event_id })))
}

async fn debug_notification(
    State(state): State<HookServerState>,
    Json(payload): Json<DebugNotificationRequest>,
) -> Json<Value> {
    let system_status_before = crate::macos_notifications::system_status();
    let notification = crate::notifications::SystemNotification {
        title: payload
            .title
            .unwrap_or_else(|| "Harness Bar notification test".to_owned()),
        body: payload.body.unwrap_or_else(|| {
            "If this appears, macOS accepted a notification from Harness Bar.".to_owned()
        }),
        session_id: payload.session_id,
        event_id: payload.event_id.unwrap_or_else(|| {
            format!(
                "debug-notification-{}",
                chrono::Utc::now().timestamp_millis()
            )
        }),
        kind: payload.kind.unwrap_or_else(|| "debug".to_owned()),
    };

    let delivery_status = if state.app_handle.is_none() {
        eprintln!("[harness-bar] debug notification skipped: no app_handle");
        "no_app_handle"
    } else if payload.force != Some(true)
        && !state
            .storage
            .notification_preference_enabled()
            .await
            .unwrap_or(false)
    {
        eprintln!("[harness-bar] debug notification skipped: notifications disabled");
        "disabled_by_preference"
    } else {
        match crate::macos_notifications::show(&notification) {
            crate::macos_notifications::NotificationDeliveryStatus::Queued => {
                eprintln!("[harness-bar] debug notification queued ok");
                "queued"
            }
            crate::macos_notifications::NotificationDeliveryStatus::NotAppBundle => {
                eprintln!(
                    "[harness-bar] debug notification skipped: current process is not an app bundle"
                );
                "skipped_not_app_bundle"
            }
            crate::macos_notifications::NotificationDeliveryStatus::PermissionNotGranted => {
                eprintln!("[harness-bar] debug notification skipped: permission not granted");
                "permission_not_granted"
            }
            crate::macos_notifications::NotificationDeliveryStatus::SettingsUnavailable => {
                eprintln!("[harness-bar] debug notification skipped: settings unavailable");
                "settings_unavailable"
            }
            crate::macos_notifications::NotificationDeliveryStatus::Unsupported => {
                eprintln!("[harness-bar] debug notification skipped: unsupported platform");
                "unsupported"
            }
        }
    };
    if payload.force == Some(true)
        && matches!(
            delivery_status,
            "permission_not_granted"
                | "settings_unavailable"
                | "unsupported"
                | "skipped_not_app_bundle"
        )
    {
        let _ = state
            .storage
            .set_notification_preference_enabled(false)
            .await;
    }
    let system_status_after = crate::macos_notifications::system_status();

    Json(json!({
        "ok": delivery_status == "queued",
        "deliveryStatus": delivery_status,
        "eventId": notification.event_id,
        "authorizationStatus": system_status_after.authorization_status,
        "alertSetting": system_status_after.alert_setting,
        "notificationCenterSetting": system_status_after.notification_center_setting,
        "initialAuthorizationStatus": system_status_before.authorization_status,
        "initialAlertSetting": system_status_before.alert_setting,
        "initialNotificationCenterSetting": system_status_before.notification_center_setting,
    }))
}

pub async fn serve_hooks(
    storage: Storage,
    addr: SocketAddr,
    app_handle: Option<AppHandle<Wry>>,
) -> Result<()> {
    let listener = bind_hook_listener(addr).await?;
    serve_hooks_with_listener(storage, listener, app_handle).await
}

pub async fn bind_hook_listener(addr: SocketAddr) -> Result<tokio::net::TcpListener> {
    Ok(tokio::net::TcpListener::bind(addr).await?)
}

pub fn is_address_in_use_error(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|io_error| io_error.kind() == io::ErrorKind::AddrInUse)
}

pub async fn serve_hooks_with_listener(
    storage: Storage,
    listener: tokio::net::TcpListener,
    app_handle: Option<AppHandle<Wry>>,
) -> Result<()> {
    axum::serve(
        listener,
        router(HookServerState {
            storage,
            app_handle,
        }),
    )
    .await?;
    Ok(())
}

pub fn default_hook_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], DEFAULT_HOOK_PORT))
}

async fn notify_event_if_needed(
    app_handle: Option<&AppHandle<Wry>>,
    storage: &Storage,
    event: &crate::models::CodexHookEvent,
) {
    if app_handle.is_none() {
        eprintln!("[harness-bar] notify skipped: no app_handle");
        return;
    }
    let Some(notification) = system_notification_from_event(event) else {
        eprintln!(
            "[harness-bar] notify skipped: event does not require notification (type={:?})",
            event.event_type
        );
        return;
    };

    match notification_gate(storage, &notification).await {
        Ok(NotificationGate::Enabled) => {}
        Ok(NotificationGate::Disabled) => {
            eprintln!("[harness-bar] notification skipped: notifications disabled");
            return;
        }
        Err(error) => {
            eprintln!("[harness-bar] notification skipped: preference read failed: {error}");
            return;
        }
    }

    match crate::macos_notifications::show(&notification) {
        crate::macos_notifications::NotificationDeliveryStatus::Queued => {
            eprintln!("[harness-bar] notification queued ok")
        }
        crate::macos_notifications::NotificationDeliveryStatus::NotAppBundle => {
            eprintln!("[harness-bar] notification skipped: current process is not an app bundle");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::PermissionNotGranted => {
            eprintln!("[harness-bar] notification skipped: permission not granted");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::SettingsUnavailable => {
            eprintln!("[harness-bar] notification skipped: settings unavailable");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
        crate::macos_notifications::NotificationDeliveryStatus::Unsupported => {
            eprintln!("[harness-bar] notification skipped: unsupported platform");
            let _ = storage.set_notification_preference_enabled(false).await;
        }
    }
}

async fn notification_gate(
    storage: &Storage,
    notification: &SystemNotification,
) -> anyhow::Result<NotificationGate> {
    if !storage.notification_preference_enabled().await? {
        return Ok(NotificationGate::Disabled);
    }

    if should_suppress_idle_stop_notification(storage, notification).await? {
        return Ok(NotificationGate::Disabled);
    }

    Ok(NotificationGate::Enabled)
}

async fn should_suppress_idle_stop_notification(
    storage: &Storage,
    notification: &SystemNotification,
) -> anyhow::Result<bool> {
    if notification.kind != "task_completed" {
        return Ok(false);
    }
    let Some(session_id) = notification.session_id.as_deref() else {
        return Ok(false);
    };
    let events = storage.list_codex_events_for_session(session_id).await?;
    let Some(stop_event) = notification_event(&events, notification) else {
        return Ok(false);
    };
    if hook_event_name(stop_event) != Some("Stop") {
        return Ok(false);
    }
    let Some(task_id) = stop_event.task_id.as_deref() else {
        return Ok(true);
    };

    Ok(!turn_had_execution_before(&events, task_id, stop_event))
}

fn notification_event<'a>(
    events: &'a [StoredCodexEvent],
    notification: &SystemNotification,
) -> Option<&'a StoredCodexEvent> {
    events
        .iter()
        .find(|event| event.event_id == notification.event_id)
}

fn turn_had_execution_before(
    events: &[StoredCodexEvent],
    task_id: &str,
    terminal_event: &StoredCodexEvent,
) -> bool {
    events.iter().any(|event| {
        event.task_id.as_deref() == Some(task_id)
            && event.occurred_at < terminal_event.occurred_at
            && is_execution_marker(event)
    })
}

fn is_execution_marker(event: &StoredCodexEvent) -> bool {
    match hook_event_name(event) {
        Some("PreToolUse") | Some("PermissionRequest") | Some("SubagentStart") => true,
        Some(_) => false,
        None => event.event_type == CodexHookEventType::TaskStarted,
    }
}

fn hook_event_name(event: &StoredCodexEvent) -> Option<&str> {
    event
        .payload
        .get("hook_event_name")
        .and_then(serde_json::Value::as_str)
}

#[doc(hidden)]
pub async fn notification_gate_for_test(
    storage: &Storage,
    notification: &SystemNotification,
) -> anyhow::Result<&'static str> {
    Ok(notification_gate(storage, notification).await?.as_str())
}
