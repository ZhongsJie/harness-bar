use crate::providers::codex::parse_codex_hook_event;
use crate::storage::Storage;
use anyhow::Result;
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;

#[derive(Clone)]
pub struct HookServerState {
    pub storage: Storage,
}

pub fn router(state: HookServerState) -> Router {
    Router::new()
        .route("/hooks/codex", post(receive_codex_hook))
        .with_state(state)
}

pub async fn ingest_codex_hook(storage: &Storage, payload: &Value) -> Result<String> {
    let event = parse_codex_hook_event(payload)?;
    storage.record_codex_event(&event).await?;
    Ok(event.event_id)
}

async fn receive_codex_hook(
    State(state): State<HookServerState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    ingest_codex_hook(&state.storage, &payload)
        .await
        .map(|event_id| Json(json!({ "ok": true, "event_id": event_id })))
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))
}

pub async fn serve_hooks(storage: Storage, addr: SocketAddr) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(HookServerState { storage })).await?;
    Ok(())
}
