use crate::notifications::intervention_from_event;
use crate::providers::codex::parse_codex_hook_event;
use crate::storage::Storage;
use anyhow::Result;
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;
use tauri::{AppHandle, Wry};
use tauri_plugin_notification::NotificationExt;

pub const DEFAULT_HOOK_PORT: u16 = 17382;

#[derive(Clone)]
pub struct HookServerState {
    pub storage: Storage,
    pub app_handle: Option<AppHandle<Wry>>,
}

pub fn router(state: HookServerState) -> Router {
    Router::new()
        .route("/hooks/codex", post(receive_codex_hook))
        .with_state(state)
}

pub async fn ingest_codex_hook(
    storage: &Storage,
    payload: &Value,
) -> Result<crate::models::CodexHookEvent> {
    let event = parse_codex_hook_event(payload)?;
    storage.record_codex_event(&event).await?;
    Ok(event)
}

async fn receive_codex_hook(
    State(state): State<HookServerState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let event = ingest_codex_hook(&state.storage, &payload)
        .await
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))?;
    notify_intervention_if_needed(state.app_handle.as_ref(), &event);
    Ok(Json(json!({ "ok": true, "event_id": event.event_id })))
}

pub async fn serve_hooks(
    storage: Storage,
    addr: SocketAddr,
    app_handle: Option<AppHandle<Wry>>,
) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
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

fn notify_intervention_if_needed(
    app_handle: Option<&AppHandle<Wry>>,
    event: &crate::models::CodexHookEvent,
) {
    let Some(app_handle) = app_handle else {
        return;
    };
    let Some(intervention) = intervention_from_event(event) else {
        return;
    };

    let _ = app_handle
        .notification()
        .builder()
        .title(intervention.title)
        .body(intervention.body)
        .show();
}
