use crate::models::{CodexHookEvent, CodexHookEventType, InterventionStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationAction {
    OpenTerminal,
    AllowOnce,
    Dismiss,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterventionNotification {
    pub intervention_id: String,
    pub event_id: String,
    pub session_id: Option<String>,
    pub title: String,
    pub body: String,
    pub status: InterventionStatus,
    pub actions: Vec<NotificationAction>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemNotification {
    pub title: String,
    pub body: String,
    pub session_id: Option<String>,
    pub event_id: String,
    pub kind: String,
}

pub fn system_notification_from_event(event: &CodexHookEvent) -> Option<SystemNotification> {
    if let Some(intervention) = intervention_from_event(event) {
        return Some(SystemNotification {
            title: intervention.title,
            body: intervention.body,
            session_id: intervention.session_id,
            event_id: intervention.event_id,
            kind: "intervention".to_owned(),
        });
    }

    match event.event_type {
        CodexHookEventType::TaskCompleted if is_response_completed_event(event) => {
            Some(SystemNotification {
                title: "Codex finished".to_owned(),
                body: "Codex completed the current response. Click to open the session and guide the next step.".to_owned(),
                session_id: event.session_id.clone(),
                event_id: event.event_id.clone(),
                kind: "task_completed".to_owned(),
            })
        }
        CodexHookEventType::TaskFailed => Some(SystemNotification {
            title: "Codex task failed".to_owned(),
            body: event_reason(event, "Codex task failed"),
            session_id: event.session_id.clone(),
            event_id: event.event_id.clone(),
            kind: "task_failed".to_owned(),
        }),
        _ => None,
    }
}

fn is_response_completed_event(event: &CodexHookEvent) -> bool {
    match event
        .payload
        .get("hook_event_name")
        .and_then(serde_json::Value::as_str)
    {
        Some("Stop") => true,
        Some(_) => false,
        None => true,
    }
}

pub fn intervention_from_event(event: &CodexHookEvent) -> Option<InterventionNotification> {
    if !matches!(
        event.event_type,
        CodexHookEventType::PermissionWaiting | CodexHookEventType::InputWaiting
    ) {
        return None;
    }

    let reason = event_reason(event, "Terminal task is waiting for input");

    let mut actions = vec![
        NotificationAction::OpenTerminal,
        NotificationAction::Dismiss,
    ];
    if event
        .payload
        .get("approval_token")
        .and_then(serde_json::Value::as_str)
        .is_some()
    {
        actions.insert(1, NotificationAction::AllowOnce);
    }

    Some(InterventionNotification {
        intervention_id: format!("intervention-{}", event.event_id),
        event_id: event.event_id.clone(),
        session_id: event.session_id.clone(),
        title: "Codex needs input".to_owned(),
        body: reason,
        status: InterventionStatus::Waiting,
        actions,
        created_at: event.occurred_at,
    })
}

fn event_reason(event: &CodexHookEvent, fallback: &str) -> String {
    event
        .payload
        .get("reason")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(fallback)
        .to_owned()
}
