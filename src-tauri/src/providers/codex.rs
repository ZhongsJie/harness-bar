use crate::models::{CodexHookEvent, CodexHookEventType, ProviderStatus};
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub struct CodexProvider;

impl super::ProviderAdapter for CodexProvider {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn name(&self) -> &'static str {
        "Codex"
    }

    fn health(&self) -> ProviderStatus {
        ProviderStatus::Active
    }
}

pub fn parse_codex_hook_event(raw: &Value) -> Result<CodexHookEvent> {
    let event_type_text = raw
        .get("event_type")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Codex hook payload is missing event_type"))?;

    let event_type = match event_type_text {
        "session.started" => CodexHookEventType::SessionStarted,
        "session.ended" => CodexHookEventType::SessionEnded,
        "task.started" => CodexHookEventType::TaskStarted,
        "task.completed" => CodexHookEventType::TaskCompleted,
        "task.failed" => CodexHookEventType::TaskFailed,
        "permission.waiting" => CodexHookEventType::PermissionWaiting,
        "input.waiting" => CodexHookEventType::InputWaiting,
        "status.snapshot" => CodexHookEventType::StatusSnapshot,
        other => return Err(anyhow!("unsupported Codex hook event type: {other}")),
    };

    let occurred_at_text = raw
        .get("occurred_at")
        .ok_or_else(|| anyhow!("Codex hook payload is missing occurred_at"))?
        .as_str()
        .ok_or_else(|| anyhow!("occurred_at must be a string"))?;
    let occurred_at = DateTime::parse_from_rfc3339(occurred_at_text)
        .context("occurred_at must be RFC3339")?
        .with_timezone(&Utc);

    let session_id = string_field(raw, "session_id");
    let task_id = string_field(raw, "task_id");
    let event_id = string_field(raw, "event_id").unwrap_or_else(|| {
        derive_event_id(
            event_type_text,
            occurred_at,
            session_id.as_deref(),
            task_id.as_deref(),
            raw,
        )
    });

    Ok(CodexHookEvent {
        event_id,
        event_type,
        occurred_at,
        session_id,
        task_id,
        workspace_path: string_field(raw, "workspace_path").map(PathBuf::from),
        terminal_hint: string_field(raw, "terminal_hint"),
        model: string_field(raw, "model"),
        payload: raw.clone(),
    })
}

fn string_field(raw: &Value, key: &str) -> Option<String> {
    raw.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn derive_event_id(
    event_type: &str,
    occurred_at: DateTime<Utc>,
    session_id: Option<&str>,
    task_id: Option<&str>,
    raw: &Value,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(event_type.as_bytes());
    hasher.update(occurred_at.timestamp().to_string().as_bytes());
    hasher.update(session_id.unwrap_or_default().as_bytes());
    hasher.update(task_id.unwrap_or_default().as_bytes());
    hasher.update(canonical_payload_for_dedup(raw).to_string().as_bytes());
    format!("codex-{:x}", hasher.finalize())
}

fn canonical_payload_for_dedup(raw: &Value) -> Value {
    let mut payload = raw.clone();
    if let Some(object) = payload.as_object_mut() {
        object.remove("event_id");
        object.remove("occurred_at");
    }
    payload
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCodexStatusSnapshot {
    pub plan: Option<String>,
    pub model: Option<String>,
    pub usage_percent: Option<f64>,
    pub reset_label: Option<String>,
    pub limit_label: Option<String>,
    pub raw_text: String,
}

pub fn parse_codex_status_snapshot(raw_text: &str) -> ParsedCodexStatusSnapshot {
    let mut snapshot = ParsedCodexStatusSnapshot {
        plan: None,
        model: None,
        usage_percent: None,
        reset_label: None,
        limit_label: None,
        raw_text: raw_text.to_owned(),
    };

    for line in raw_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if let Some(value) = line.strip_prefix("Plan:") {
            snapshot.plan = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("Model:") {
            snapshot.model = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("Credits:") {
            snapshot.limit_label = Some(value.trim().to_owned());
        } else if line.to_ascii_lowercase().starts_with("resets ") {
            snapshot.reset_label = Some(line.to_owned());
        } else if line.to_ascii_lowercase().contains("usage") {
            snapshot.usage_percent = first_percent(line);
        }
    }

    snapshot
}

fn first_percent(line: &str) -> Option<f64> {
    line.split_whitespace()
        .find_map(|part| part.strip_suffix('%'))
        .and_then(|number| number.parse::<f64>().ok())
}
