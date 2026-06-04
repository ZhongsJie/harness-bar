use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexTranscriptTokenUsage {
    pub session_total_tokens: Option<i64>,
    pub tasks: Vec<CodexTaskTokenUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexTaskTokenUsage {
    pub turn_id: String,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub token_count: i64,
}

#[derive(Debug)]
struct ActiveTask {
    started_at: DateTime<Utc>,
    token_count: i64,
}

pub fn parse_codex_transcript_tokens(path: impl AsRef<Path>) -> Result<CodexTranscriptTokenUsage> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut session_total_tokens = None;
    let mut active_tasks: HashMap<String, ActiveTask> = HashMap::new();
    let mut tasks = Vec::new();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(&line)?;
        let Some(timestamp) = timestamp_from_value(&value) else {
            continue;
        };
        let Some(payload) = value.get("payload") else {
            continue;
        };
        match payload.get("type").and_then(Value::as_str) {
            Some("task_started") => {
                if let Some(turn_id) = string_field(payload, "turn_id") {
                    active_tasks.insert(
                        turn_id,
                        ActiveTask {
                            started_at: timestamp,
                            token_count: 0,
                        },
                    );
                }
            }
            Some("task_complete") => {
                if let Some(turn_id) = string_field(payload, "turn_id") {
                    if let Some(task) = active_tasks.remove(&turn_id) {
                        tasks.push(CodexTaskTokenUsage {
                            turn_id,
                            started_at: task.started_at,
                            completed_at: timestamp,
                            token_count: task.token_count,
                        });
                    }
                }
            }
            Some("token_count") => {
                session_total_tokens = payload
                    .get("info")
                    .and_then(|info| info.get("total_token_usage"))
                    .and_then(|usage| usage.get("total_tokens"))
                    .and_then(Value::as_i64)
                    .or(session_total_tokens);
                if let Some(last_tokens) = payload
                    .get("info")
                    .and_then(|info| info.get("last_token_usage"))
                    .and_then(|usage| usage.get("total_tokens"))
                    .and_then(Value::as_i64)
                {
                    for task in active_tasks.values_mut() {
                        task.token_count += last_tokens;
                    }
                }
            }
            _ => {}
        }
    }

    Ok(CodexTranscriptTokenUsage {
        session_total_tokens,
        tasks,
    })
}

fn timestamp_from_value(value: &Value) -> Option<DateTime<Utc>> {
    value
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|timestamp| DateTime::parse_from_rfc3339(timestamp).ok())
        .map(|timestamp| timestamp.with_timezone(&Utc))
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}
