use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Active,
    Waiting,
    Degraded,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    Official,
    Status,
    Hook,
    Estimated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodexHookEventType {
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
pub struct CodexHookEvent {
    pub event_id: String,
    pub event_type: CodexHookEventType,
    pub occurred_at: DateTime<Utc>,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub workspace_path: Option<PathBuf>,
    pub terminal_hint: Option<String>,
    pub model: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSnapshot {
    pub snapshot_id: String,
    pub provider_id: String,
    pub session_id: Option<String>,
    pub source: UsageSource,
    pub captured_at: DateTime<Utc>,
    pub plan: Option<String>,
    pub model: Option<String>,
    pub usage_percent: Option<f64>,
    pub limit_label: Option<String>,
    pub reset_at: Option<DateTime<Utc>>,
    pub raw_text: Option<String>,
    pub raw_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionStatus {
    Waiting,
    Opened,
    Allowed,
    Dismissed,
    Resolved,
}
