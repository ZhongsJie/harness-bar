use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummaryView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub usage_percent: Option<f64>,
    pub usage_source: String,
    pub reset_label: String,
    pub tasks_this_week: i64,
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
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItemView {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub occurred_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSummaryView {
    pub provider: ProviderSummaryView,
    pub weekly_usage: Vec<DailyUsageView>,
    pub recent_activity: Vec<ActivityItemView>,
}

#[tauri::command]
pub async fn get_app_summary() -> AppSummaryView {
    AppSummaryView {
        provider: ProviderSummaryView {
            id: "codex".to_owned(),
            name: "Codex".to_owned(),
            status: "active".to_owned(),
            usage_percent: Some(68.0),
            usage_source: "status".to_owned(),
            reset_label: "Resets in 2d 14h".to_owned(),
            tasks_this_week: 42,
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
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Tue".to_owned(),
                percent: 74.0,
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Wed".to_owned(),
                percent: 88.0,
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Thu".to_owned(),
                percent: 72.0,
                source: "status".to_owned(),
            },
            DailyUsageView {
                day: "Fri".to_owned(),
                percent: 62.0,
                source: "hook".to_owned(),
            },
            DailyUsageView {
                day: "Sat".to_owned(),
                percent: 33.0,
                source: "estimated".to_owned(),
            },
            DailyUsageView {
                day: "Sun".to_owned(),
                percent: 16.0,
                source: "estimated".to_owned(),
            },
        ],
        recent_activity: vec![
            ActivityItemView {
                id: "a1".to_owned(),
                title: "Refactor auth flow".to_owned(),
                kind: "code".to_owned(),
                occurred_label: "10m ago".to_owned(),
            },
            ActivityItemView {
                id: "a2".to_owned(),
                title: "Run tests".to_owned(),
                kind: "success".to_owned(),
                occurred_label: "25m ago".to_owned(),
            },
            ActivityItemView {
                id: "a3".to_owned(),
                title: "Waiting for permission".to_owned(),
                kind: "warning".to_owned(),
                occurred_label: "1h ago".to_owned(),
            },
            ActivityItemView {
                id: "a4".to_owned(),
                title: "Review PR".to_owned(),
                kind: "review".to_owned(),
                occurred_label: "2h ago".to_owned(),
            },
        ],
    }
}
