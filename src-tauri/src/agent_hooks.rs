use crate::models::{CodexHookEvent, CodexHookEventType};
use crate::providers::codex::parse_codex_hook_event;
use crate::providers::codex::parse_codex_status_snapshot;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub const CODEX_PROVIDER_ID: &str = "codex";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentHookEventKind {
    #[serde(rename = "session.started")]
    SessionStarted,
    #[serde(rename = "session.ended")]
    SessionEnded,
    #[serde(rename = "task.started")]
    TaskStarted,
    #[serde(rename = "task.completed")]
    TaskCompleted,
    #[serde(rename = "task.failed")]
    TaskFailed,
    #[serde(rename = "permission.waiting")]
    PermissionWaiting,
    #[serde(rename = "input.waiting")]
    InputWaiting,
    #[serde(rename = "status.snapshot")]
    StatusSnapshot,
    #[serde(rename = "compaction.started")]
    CompactionStarted,
    #[serde(rename = "compaction.completed")]
    CompactionCompleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentHookEvent {
    pub provider_id: String,
    pub event_id: String,
    pub event_kind: AgentHookEventKind,
    pub occurred_at: DateTime<Utc>,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub workspace_path: Option<PathBuf>,
    pub terminal_hint: Option<String>,
    pub model: Option<String>,
    pub reason: Option<String>,
    pub payload: Value,
}

pub fn parse_provider_hook(provider_id: &str, raw: &Value) -> Result<AgentHookEvent> {
    match provider_id {
        CODEX_PROVIDER_ID => parse_codex_agent_hook(raw),
        other => Err(anyhow!("unsupported hook provider: {other}")),
    }
}

pub fn agent_event_to_codex_event(event: AgentHookEvent) -> Result<CodexHookEvent> {
    if event.provider_id != CODEX_PROVIDER_ID {
        return Err(anyhow!(
            "cannot convert provider {} event to Codex event",
            event.provider_id
        ));
    }

    Ok(CodexHookEvent {
        event_id: event.event_id,
        event_type: codex_event_type(event.event_kind),
        occurred_at: event.occurred_at,
        session_id: event.session_id,
        task_id: event.task_id,
        workspace_path: event.workspace_path,
        terminal_hint: event.terminal_hint,
        model: event.model,
        payload: event.payload,
    })
}

fn parse_codex_agent_hook(raw: &Value) -> Result<AgentHookEvent> {
    if raw.get("hook_event_name").and_then(Value::as_str).is_some() {
        parse_official_codex_hook(raw)
    } else {
        parse_legacy_codex_hook(raw)
    }
}

fn parse_legacy_codex_hook(raw: &Value) -> Result<AgentHookEvent> {
    let event = parse_codex_hook_event(raw)?;
    Ok(AgentHookEvent {
        provider_id: CODEX_PROVIDER_ID.to_owned(),
        event_id: event.event_id,
        event_kind: agent_event_kind(event.event_type),
        occurred_at: event.occurred_at,
        session_id: event.session_id,
        task_id: event.task_id,
        workspace_path: event.workspace_path,
        terminal_hint: event.terminal_hint,
        model: event.model,
        reason: string_field(raw, "reason"),
        payload: event.payload,
    })
}

fn parse_official_codex_hook(raw: &Value) -> Result<AgentHookEvent> {
    let hook_event_name = raw
        .get("hook_event_name")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Codex hook payload is missing hook_event_name"))?;
    let event_kind = official_codex_event_kind_from_payload(hook_event_name, raw)?;
    let occurred_at = parse_occurred_at(raw)?;
    let session_id = string_field(raw, "session_id");
    let task_id = string_field(raw, "turn_id")
        .or_else(|| string_field(raw, "tool_use_id"))
        .or_else(|| string_field(raw, "agent_id"));
    let reason = official_reason(raw, hook_event_name);
    let mut payload = raw.clone();

    if let Some(reason) = &reason {
        if let Some(object) = payload.as_object_mut() {
            object.insert("reason".to_owned(), Value::String(reason.clone()));
        }
    }

    let event_id = string_field(raw, "event_id").unwrap_or_else(|| {
        derive_agent_event_id(
            CODEX_PROVIDER_ID,
            event_kind,
            session_id.as_deref(),
            task_id.as_deref(),
            raw,
        )
    });

    Ok(AgentHookEvent {
        provider_id: CODEX_PROVIDER_ID.to_owned(),
        event_id,
        event_kind,
        occurred_at,
        session_id,
        task_id,
        workspace_path: string_field(raw, "cwd").map(PathBuf::from),
        terminal_hint: string_field(raw, "terminal_hint"),
        model: string_field(raw, "model"),
        reason,
        payload,
    })
}

fn official_codex_event_kind(hook_event_name: &str) -> Result<AgentHookEventKind> {
    Ok(match hook_event_name {
        "SessionStart" => AgentHookEventKind::SessionStarted,
        "UserPromptSubmit" => AgentHookEventKind::TaskStarted,
        "PermissionRequest" => AgentHookEventKind::PermissionWaiting,
        "PreToolUse" => AgentHookEventKind::TaskStarted,
        "PostToolUse" => AgentHookEventKind::TaskCompleted,
        "PreCompact" => AgentHookEventKind::CompactionStarted,
        "PostCompact" => AgentHookEventKind::CompactionCompleted,
        "Stop" => AgentHookEventKind::TaskCompleted,
        "SubagentStart" => AgentHookEventKind::TaskStarted,
        "SubagentStop" => AgentHookEventKind::TaskCompleted,
        other => return Err(anyhow!("unsupported Codex hook event name: {other}")),
    })
}

fn official_codex_event_kind_from_payload(
    hook_event_name: &str,
    raw: &Value,
) -> Result<AgentHookEventKind> {
    if hook_event_name == "PostToolUse" && looks_like_status_snapshot(raw) {
        return Ok(AgentHookEventKind::StatusSnapshot);
    }

    official_codex_event_kind(hook_event_name)
}

fn looks_like_status_snapshot(raw: &Value) -> bool {
    string_field(raw, "tool_name")
        .map(|tool_name| tool_name.eq_ignore_ascii_case("status") || tool_name == "/status")
        .unwrap_or(false)
        || status_text_from_value(raw)
            .map(parse_codex_status_snapshot)
            .map(|snapshot| {
                snapshot.usage_percent.is_some()
                    || snapshot.plan.is_some()
                    || snapshot.model.is_some()
                    || snapshot.limit_label.is_some()
                    || snapshot.reset_label.is_some()
            })
            .unwrap_or(false)
}

fn status_text_from_value(value: &Value) -> Option<&str> {
    [
        "raw_text", "status", "text", "snapshot", "content", "output",
    ]
    .iter()
    .find_map(|key| value.get(*key).and_then(Value::as_str))
    .or_else(|| {
        ["payload", "tool_response", "response", "result"]
            .iter()
            .filter_map(|key| value.get(*key))
            .find_map(status_text_from_value)
    })
}

fn official_reason(raw: &Value, hook_event_name: &str) -> Option<String> {
    string_field(raw, "reason")
        .or_else(|| string_field(raw, "message"))
        .or_else(|| match hook_event_name {
            "PermissionRequest" => string_field(raw, "tool_name")
                .map(|tool| format!("Codex is waiting for permission to run {tool}")),
            "UserPromptSubmit" => Some("Codex received a new user prompt".to_owned()),
            "Stop" => Some("Codex completed a response".to_owned()),
            _ => None,
        })
}

fn parse_occurred_at(raw: &Value) -> Result<DateTime<Utc>> {
    match raw.get("occurred_at").and_then(Value::as_str) {
        Some(value) => Ok(DateTime::parse_from_rfc3339(value)?.with_timezone(&Utc)),
        None => Ok(Utc::now()),
    }
}

fn agent_event_kind(event_type: CodexHookEventType) -> AgentHookEventKind {
    match event_type {
        CodexHookEventType::SessionStarted => AgentHookEventKind::SessionStarted,
        CodexHookEventType::SessionEnded => AgentHookEventKind::SessionEnded,
        CodexHookEventType::TaskStarted => AgentHookEventKind::TaskStarted,
        CodexHookEventType::TaskCompleted => AgentHookEventKind::TaskCompleted,
        CodexHookEventType::TaskFailed => AgentHookEventKind::TaskFailed,
        CodexHookEventType::PermissionWaiting => AgentHookEventKind::PermissionWaiting,
        CodexHookEventType::InputWaiting => AgentHookEventKind::InputWaiting,
        CodexHookEventType::StatusSnapshot => AgentHookEventKind::StatusSnapshot,
        CodexHookEventType::CompactionStarted => AgentHookEventKind::CompactionStarted,
        CodexHookEventType::CompactionCompleted => AgentHookEventKind::CompactionCompleted,
    }
}

fn codex_event_type(event_kind: AgentHookEventKind) -> CodexHookEventType {
    match event_kind {
        AgentHookEventKind::SessionStarted => CodexHookEventType::SessionStarted,
        AgentHookEventKind::SessionEnded => CodexHookEventType::SessionEnded,
        AgentHookEventKind::TaskStarted => CodexHookEventType::TaskStarted,
        AgentHookEventKind::TaskCompleted => CodexHookEventType::TaskCompleted,
        AgentHookEventKind::TaskFailed => CodexHookEventType::TaskFailed,
        AgentHookEventKind::PermissionWaiting => CodexHookEventType::PermissionWaiting,
        AgentHookEventKind::InputWaiting => CodexHookEventType::InputWaiting,
        AgentHookEventKind::StatusSnapshot => CodexHookEventType::StatusSnapshot,
        AgentHookEventKind::CompactionStarted => CodexHookEventType::CompactionStarted,
        AgentHookEventKind::CompactionCompleted => CodexHookEventType::CompactionCompleted,
    }
}

fn string_field(raw: &Value, key: &str) -> Option<String> {
    raw.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn derive_agent_event_id(
    provider_id: &str,
    event_kind: AgentHookEventKind,
    session_id: Option<&str>,
    task_id: Option<&str>,
    raw: &Value,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider_id.as_bytes());
    hasher.update(event_kind_text(event_kind).as_bytes());
    hasher.update(session_id.unwrap_or_default().as_bytes());
    hasher.update(task_id.unwrap_or_default().as_bytes());
    hasher.update(canonical_payload_for_dedup(raw).to_string().as_bytes());
    format!("{provider_id}-{:x}", hasher.finalize())
}

fn canonical_payload_for_dedup(raw: &Value) -> Value {
    let mut payload = raw.clone();
    if let Some(object) = payload.as_object_mut() {
        object.remove("event_id");
        object.remove("occurred_at");
    }
    payload
}

fn event_kind_text(event_kind: AgentHookEventKind) -> &'static str {
    match event_kind {
        AgentHookEventKind::SessionStarted => "session.started",
        AgentHookEventKind::SessionEnded => "session.ended",
        AgentHookEventKind::TaskStarted => "task.started",
        AgentHookEventKind::TaskCompleted => "task.completed",
        AgentHookEventKind::TaskFailed => "task.failed",
        AgentHookEventKind::PermissionWaiting => "permission.waiting",
        AgentHookEventKind::InputWaiting => "input.waiting",
        AgentHookEventKind::StatusSnapshot => "status.snapshot",
        AgentHookEventKind::CompactionStarted => "compaction.started",
        AgentHookEventKind::CompactionCompleted => "compaction.completed",
    }
}
