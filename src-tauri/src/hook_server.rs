use crate::agent_hooks::{agent_event_to_codex_event, parse_provider_hook, CODEX_PROVIDER_ID};
use crate::notifications::system_notification_from_event;
use crate::storage::Storage;
use anyhow::Result;
use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;
use tauri::{AppHandle, Emitter, Wry};
use tauri_plugin_notification::NotificationExt;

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
        .with_state(state)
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
    if let Some(app_handle) = state.app_handle.as_ref() {
        let _ = app_handle.emit(SUMMARY_UPDATED_EVENT, ());
    }
    notify_event_if_needed(state.app_handle.as_ref(), &event);
    Ok(Json(json!({ "ok": true, "event_id": event.event_id })))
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

fn notify_event_if_needed(
    app_handle: Option<&AppHandle<Wry>>,
    event: &crate::models::CodexHookEvent,
) {
    let Some(app_handle) = app_handle else {
        eprintln!("[harness-bar] notify skipped: no app_handle");
        return;
    };
    let Some(notification) = system_notification_from_event(event) else {
        eprintln!(
            "[harness-bar] notify skipped: event does not require notification (type={:?})",
            event.event_type
        );
        return;
    };

    let title = notification.title;
    let body = notification.body;
    let handle = app_handle.clone();

    // 临时方案：直接调 show，不在 run_on_main_thread 中嵌套 AppHandle clone
    // 如果 dev 模式下通知不弹，用 release build 测
    let handle_for_thread = handle.clone();
    let _ = handle.run_on_main_thread(move || {
        let result = handle_for_thread
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
        match result {
            Ok(_) => eprintln!("[harness-bar] notification sent ok"),
            Err(e) => eprintln!("[harness-bar] notification error: {e}"),
        }
    });
}
