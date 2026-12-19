use crate::models::{CodexHookEvent, CodexHookEventType};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Row, SqlitePool,
};
use std::path::Path;

pub const DATA_RETENTION_DAYS: i64 = 7;

#[derive(Clone)]
pub struct Storage {
    pool: SqlitePool,
}

#[derive(Debug, Clone)]
pub struct StoredCodexSession {
    pub session_id: String,
    pub workspace_path: Option<String>,
    pub terminal_hint: Option<String>,
    pub model: Option<String>,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub latest_event_at: DateTime<Utc>,
    pub task_count: i64,
    pub intervention_count: i64,
    pub latest_status_snapshot_id: Option<String>,
    pub host_kind: Option<String>,
    pub host_app_bundle_id: Option<String>,
    pub terminal_id: Option<String>,
    pub locator_captured_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct StoredCodexEvent {
    pub event_id: String,
    pub event_type: CodexHookEventType,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexTaskTokenRecord {
    pub turn_id: String,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub token_count: i64,
}

impl Storage {
    pub async fn in_memory() -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        let storage = Self { pool };
        storage.migrate().await?;
        Ok(storage)
    }

    pub async fn open(path: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(path)
            .await?;
        let storage = Self { pool };
        storage.migrate().await?;
        Ok(storage)
    }

    pub async fn open_file(path: impl AsRef<Path>) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path.as_ref())
            .create_if_missing(true)
            .pragma("auto_vacuum", "FULL");
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        let storage = Self { pool };
        storage.enable_auto_vacuum().await?;
        storage.migrate().await?;
        Ok(storage)
    }

    async fn enable_auto_vacuum(&self) -> Result<()> {
        let mode: i64 = sqlx::query_scalar("PRAGMA auto_vacuum")
            .fetch_one(&self.pool)
            .await?;
        if mode != 1 {
            sqlx::query("PRAGMA auto_vacuum = FULL")
                .execute(&self.pool)
                .await?;
            // Existing databases need one rebuild before auto_vacuum takes effect.
            sqlx::query("VACUUM").execute(&self.pool).await?;
        }
        Ok(())
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS providers (
                provider_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS codex_sessions (
                session_id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT,
                workspace_path TEXT,
                terminal_hint TEXT,
                model TEXT,
                status TEXT NOT NULL,
                active_duration_seconds INTEGER NOT NULL DEFAULT 0,
                task_count INTEGER NOT NULL DEFAULT 0,
                intervention_count INTEGER NOT NULL DEFAULT 0,
                latest_status_snapshot_id TEXT,
                latest_event_at TEXT,
                host_kind TEXT,
                host_app_bundle_id TEXT,
                terminal_id TEXT,
                locator_captured_at TEXT
            );
            CREATE TABLE IF NOT EXISTS codex_events (
                event_id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                occurred_at TEXT NOT NULL,
                session_id TEXT,
                task_id TEXT,
                payload TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS codex_task_token_usages (
                session_id TEXT NOT NULL,
                turn_id TEXT NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT NOT NULL,
                token_count INTEGER NOT NULL,
                PRIMARY KEY (session_id, turn_id)
            );
            CREATE TABLE IF NOT EXISTS app_preferences (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_codex_events_provider_time ON codex_events(provider_id, occurred_at);
            CREATE INDEX IF NOT EXISTS idx_codex_events_session ON codex_events(session_id);
            CREATE INDEX IF NOT EXISTS idx_codex_task_token_usages_session ON codex_task_token_usages(session_id, started_at);
            "#
        )
        .execute(&self.pool)
        .await?;
        let columns = sqlx::query("PRAGMA table_info(codex_sessions)")
            .fetch_all(&self.pool)
            .await?;
        let column_names: Vec<String> = columns
            .iter()
            .filter_map(|row| row.try_get::<String, _>("name").ok())
            .collect();
        for (name, kind) in [
            ("latest_event_at", "TEXT"),
            ("host_kind", "TEXT"),
            ("host_app_bundle_id", "TEXT"),
            ("terminal_id", "TEXT"),
            ("locator_captured_at", "TEXT"),
        ] {
            if !column_names.iter().any(|column| column == name) {
                sqlx::query(&format!(
                    "ALTER TABLE codex_sessions ADD COLUMN {name} {kind}"
                ))
                .execute(&self.pool)
                .await?;
            }
        }
        sqlx::query(
            r#"
            UPDATE codex_sessions
            SET ended_at = NULL, status = 'active'
            WHERE EXISTS (
                SELECT 1
                FROM codex_events
                WHERE codex_events.session_id = codex_sessions.session_id
                  AND codex_events.event_type = 'session.ended'
                  AND json_extract(codex_events.payload, '$.hook_event_name') = 'Stop'
                  AND codex_events.occurred_at = codex_sessions.ended_at
            )
            "#,
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            r#"
            UPDATE codex_events
            SET event_type = 'task.completed'
            WHERE event_type = 'session.ended'
              AND json_extract(payload, '$.hook_event_name') = 'Stop'
            "#,
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            r#"
            UPDATE codex_sessions
            SET latest_event_at = COALESCE(
                (
                    SELECT MAX(codex_events.occurred_at)
                    FROM codex_events
                    WHERE codex_events.session_id = codex_sessions.session_id
                ),
                started_at
            )
            WHERE latest_event_at IS NULL
            "#,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn record_codex_event(&self, event: &CodexHookEvent) -> Result<()> {
        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO codex_events
            (event_id, provider_id, event_type, occurred_at, session_id, task_id, payload)
            VALUES (?, 'codex', ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_id)
        .bind(event_type_to_text(&event.event_type))
        .bind(event.occurred_at.to_rfc3339())
        .bind(&event.session_id)
        .bind(&event.task_id)
        .bind(event.payload.to_string())
        .execute(&self.pool)
        .await?;

        if result.rows_affected() > 0 {
            self.apply_event_to_session(event).await?;
        }
        Ok(())
    }

    async fn apply_event_to_session(&self, event: &CodexHookEvent) -> Result<()> {
        let Some(session_id) = &event.session_id else {
            return Ok(());
        };
        let locator = SessionHostLocator::from_event(event);

        sqlx::query(
            r#"
            INSERT OR IGNORE INTO codex_sessions
            (session_id, provider_id, started_at, workspace_path, terminal_hint, model, status, latest_event_at, host_kind, host_app_bundle_id, terminal_id, locator_captured_at)
            VALUES (?, 'codex', ?, ?, ?, ?, 'active', ?, ?, ?, ?, ?)
            "#,
        )
        .bind(session_id)
        .bind(event.occurred_at.to_rfc3339())
        .bind(
            event
                .workspace_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string()),
        )
        .bind(&event.terminal_hint)
        .bind(&event.model)
        .bind(event.occurred_at.to_rfc3339())
        .bind(&locator.host_kind)
        .bind(&locator.host_app_bundle_id)
        .bind(&locator.terminal_id)
        .bind(locator.captured_at.map(|captured_at| captured_at.to_rfc3339()))
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            UPDATE codex_sessions
            SET host_kind = COALESCE(?, host_kind),
                host_app_bundle_id = COALESCE(?, host_app_bundle_id),
                terminal_id = COALESCE(?, terminal_id),
                locator_captured_at = COALESCE(?, locator_captured_at)
            WHERE session_id = ?
            "#,
        )
        .bind(&locator.host_kind)
        .bind(&locator.host_app_bundle_id)
        .bind(&locator.terminal_id)
        .bind(
            locator
                .captured_at
                .map(|captured_at| captured_at.to_rfc3339()),
        )
        .bind(session_id)
        .execute(&self.pool)
        .await?;

        if event.event_type == CodexHookEventType::SessionEnded {
            sqlx::query(
                "UPDATE codex_sessions SET ended_at = ?, latest_event_at = ?, status = 'ended' WHERE session_id = ?",
            )
            .bind(event.occurred_at.to_rfc3339())
            .bind(event.occurred_at.to_rfc3339())
            .bind(session_id)
            .execute(&self.pool)
            .await?;
        } else {
            let status = if matches!(
                event.event_type,
                CodexHookEventType::PermissionWaiting | CodexHookEventType::InputWaiting
            ) {
                "waiting"
            } else {
                "active"
            };
            sqlx::query(
                "UPDATE codex_sessions SET ended_at = NULL, latest_event_at = ?, status = ? WHERE session_id = ?",
            )
                .bind(event.occurred_at.to_rfc3339())
                .bind(status)
                .bind(session_id)
                .execute(&self.pool)
                .await?;
        }

        if event.event_type == CodexHookEventType::TaskStarted {
            sqlx::query(
                "UPDATE codex_sessions SET task_count = task_count + 1 WHERE session_id = ?",
            )
            .bind(session_id)
            .execute(&self.pool)
            .await?;
        }

        if matches!(
            event.event_type,
            CodexHookEventType::PermissionWaiting | CodexHookEventType::InputWaiting
        ) {
            sqlx::query(
                "UPDATE codex_sessions SET intervention_count = intervention_count + 1 WHERE session_id = ?",
            )
            .bind(session_id)
            .execute(&self.pool)
            .await?;
        }

        if event.event_type == CodexHookEventType::StatusSnapshot {
            sqlx::query(
                "UPDATE codex_sessions SET latest_status_snapshot_id = ? WHERE session_id = ?",
            )
            .bind(&event.event_id)
            .bind(session_id)
            .execute(&self.pool)
            .await?;
        }

        Ok(())
    }

    pub async fn get_codex_session(&self, session_id: &str) -> Result<Option<StoredCodexSession>> {
        let row = sqlx::query(
            r#"
            SELECT session_id, workspace_path, terminal_hint, model, status, started_at, ended_at, latest_event_at, task_count, intervention_count, latest_status_snapshot_id, host_kind, host_app_bundle_id, terminal_id, locator_captured_at
            FROM codex_sessions WHERE session_id = ?
            "#,
        )
        .bind(session_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_session).transpose()
    }

    pub async fn update_session_terminal_locator(
        &self,
        session_id: &str,
        terminal_id: &str,
        captured_at: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE codex_sessions SET terminal_id = ?, locator_captured_at = ? WHERE session_id = ?",
        )
        .bind(terminal_id)
        .bind(captured_at.to_rfc3339())
        .bind(session_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_codex_sessions_since(
        &self,
        since: DateTime<Utc>,
    ) -> Result<Vec<StoredCodexSession>> {
        let rows = sqlx::query(
            r#"
            SELECT session_id, workspace_path, terminal_hint, model, status, started_at, ended_at, latest_event_at, task_count, intervention_count, latest_status_snapshot_id, host_kind, host_app_bundle_id, terminal_id, locator_captured_at
            FROM codex_sessions
            WHERE started_at >= ? OR ended_at >= ? OR ended_at IS NULL
            ORDER BY started_at DESC
            "#,
        )
        .bind(since.to_rfc3339())
        .bind(since.to_rfc3339())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_session).collect()
    }

    pub async fn list_codex_events(
        &self,
        provider_id: &str,
        limit: i64,
    ) -> Result<Vec<StoredCodexEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_id, event_type, session_id, task_id, occurred_at, payload
            FROM codex_events
            WHERE provider_id = ?
            ORDER BY occurred_at DESC
            LIMIT ?
            "#,
        )
        .bind(provider_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_event).collect()
    }

    pub async fn list_codex_events_since(
        &self,
        provider_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<StoredCodexEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_id, event_type, session_id, task_id, occurred_at, payload
            FROM codex_events
            WHERE provider_id = ? AND occurred_at >= ?
            ORDER BY occurred_at DESC
            "#,
        )
        .bind(provider_id)
        .bind(since.to_rfc3339())
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_event).collect()
    }

    pub async fn delete_codex_events_before(
        &self,
        provider_id: &str,
        before: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query(
            r#"
            DELETE FROM codex_events
            WHERE provider_id = ? AND occurred_at < ?
            "#,
        )
        .bind(provider_id)
        .bind(before.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn prune_expired_data(&self, now: DateTime<Utc>) -> Result<()> {
        let cutoff = (now - Duration::days(DATA_RETENTION_DAYS)).to_rfc3339();
        let mut transaction = self.pool.begin().await?;

        sqlx::query("DELETE FROM codex_task_token_usages WHERE completed_at < ?")
            .bind(&cutoff)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("DELETE FROM codex_events WHERE occurred_at < ?")
            .bind(&cutoff)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("DELETE FROM codex_sessions WHERE COALESCE(latest_event_at, started_at) < ?")
            .bind(&cutoff)
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await?;
        sqlx::query("PRAGMA optimize").execute(&self.pool).await?;
        Ok(())
    }

    pub async fn list_codex_events_for_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<StoredCodexEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_id, event_type, session_id, task_id, occurred_at, payload
            FROM codex_events
            WHERE provider_id = 'codex' AND session_id = ?
            ORDER BY occurred_at DESC
            "#,
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_event).collect()
    }

    pub async fn upsert_codex_task_token_usages(
        &self,
        session_id: &str,
        usages: &[CodexTaskTokenRecord],
    ) -> Result<()> {
        for usage in usages {
            sqlx::query(
                r#"
                INSERT INTO codex_task_token_usages
                (session_id, turn_id, started_at, completed_at, token_count)
                VALUES (?, ?, ?, ?, ?)
                ON CONFLICT(session_id, turn_id) DO UPDATE SET
                    started_at = excluded.started_at,
                    completed_at = excluded.completed_at,
                    token_count = excluded.token_count
                "#,
            )
            .bind(session_id)
            .bind(&usage.turn_id)
            .bind(usage.started_at.to_rfc3339())
            .bind(usage.completed_at.to_rfc3339())
            .bind(usage.token_count)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub async fn list_codex_task_token_usages(
        &self,
        session_id: &str,
    ) -> Result<Vec<CodexTaskTokenRecord>> {
        let rows = sqlx::query(
            r#"
            SELECT turn_id, started_at, completed_at, token_count
            FROM codex_task_token_usages
            WHERE session_id = ?
            ORDER BY started_at DESC
            "#,
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_task_token_record).collect()
    }

    pub async fn notification_preference_enabled(&self) -> Result<bool> {
        let value =
            sqlx::query("SELECT value FROM app_preferences WHERE key = 'notifications_enabled'")
                .fetch_optional(&self.pool)
                .await?
                .and_then(|row| row.try_get::<String, _>("value").ok());
        Ok(matches!(value.as_deref(), Some("true")))
    }

    pub async fn set_notification_preference_enabled(&self, enabled: bool) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO app_preferences (key, value, updated_at)
            VALUES ('notifications_enabled', ?, ?)
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(if enabled { "true" } else { "false" })
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn latest_codex_status_snapshot(&self) -> Result<Option<StoredCodexEvent>> {
        let row = sqlx::query(
            r#"
            SELECT event_id, event_type, session_id, task_id, occurred_at, payload
            FROM codex_events
            WHERE provider_id = 'codex' AND event_type = 'status.snapshot'
            ORDER BY occurred_at DESC
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_event).transpose()
    }
}

fn row_to_session(row: sqlx::sqlite::SqliteRow) -> Result<StoredCodexSession> {
    Ok(StoredCodexSession {
        session_id: row.try_get("session_id")?,
        workspace_path: row.try_get("workspace_path")?,
        terminal_hint: row.try_get("terminal_hint")?,
        model: row.try_get("model")?,
        status: row.try_get("status")?,
        started_at: DateTime::parse_from_rfc3339(row.try_get::<String, _>("started_at")?.as_str())?
            .with_timezone(&Utc),
        ended_at: row
            .try_get::<Option<String>, _>("ended_at")?
            .map(|value| DateTime::parse_from_rfc3339(&value).map(|dt| dt.with_timezone(&Utc)))
            .transpose()?,
        latest_event_at: DateTime::parse_from_rfc3339(
            row.try_get::<String, _>("latest_event_at")?.as_str(),
        )?
        .with_timezone(&Utc),
        task_count: row.try_get("task_count")?,
        intervention_count: row.try_get("intervention_count")?,
        latest_status_snapshot_id: row.try_get("latest_status_snapshot_id")?,
        host_kind: row.try_get("host_kind")?,
        host_app_bundle_id: row.try_get("host_app_bundle_id")?,
        terminal_id: row.try_get("terminal_id")?,
        locator_captured_at: row
            .try_get::<Option<String>, _>("locator_captured_at")?
            .map(|value| DateTime::parse_from_rfc3339(&value).map(|dt| dt.with_timezone(&Utc)))
            .transpose()?,
    })
}

fn row_to_task_token_record(row: sqlx::sqlite::SqliteRow) -> Result<CodexTaskTokenRecord> {
    Ok(CodexTaskTokenRecord {
        turn_id: row.try_get("turn_id")?,
        started_at: DateTime::parse_from_rfc3339(row.try_get::<String, _>("started_at")?.as_str())?
            .with_timezone(&Utc),
        completed_at: DateTime::parse_from_rfc3339(
            row.try_get::<String, _>("completed_at")?.as_str(),
        )?
        .with_timezone(&Utc),
        token_count: row.try_get("token_count")?,
    })
}

#[derive(Debug, Default)]
struct SessionHostLocator {
    host_kind: Option<String>,
    host_app_bundle_id: Option<String>,
    terminal_id: Option<String>,
    captured_at: Option<DateTime<Utc>>,
}

impl SessionHostLocator {
    fn from_event(event: &CodexHookEvent) -> Self {
        let Some(host) = event.payload.get("harness_bar_host") else {
            return Self::default();
        };
        let term_program = host.get("term_program").and_then(serde_json::Value::as_str);
        let terminal_emulator = host
            .get("terminal_emulator")
            .and_then(serde_json::Value::as_str);
        let jetbrains_ide = host
            .get("jetbrains_ide")
            .and_then(serde_json::Value::as_str);
        let app_bundle_id = host
            .get("app_bundle_id")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty());
        let is_ghostty = term_program == Some("ghostty") || terminal_emulator == Some("ghostty");
        let (host_kind, host_app_bundle_id) = if is_ghostty {
            (
                Some("ghostty".to_owned()),
                Some("com.mitchellh.ghostty".to_owned()),
            )
        } else if jetbrains_ide.is_some() {
            (
                Some("goland".to_owned()),
                Some("com.jetbrains.goland".to_owned()),
            )
        } else if let Some(bundle_id) = app_bundle_id {
            (Some("app".to_owned()), Some(bundle_id.to_owned()))
        } else {
            (Some("unknown".to_owned()), None)
        };
        let terminal_id = is_ghostty
            .then(|| {
                host.get("term_session_id")
                    .and_then(serde_json::Value::as_str)
            })
            .flatten()
            .map(str::to_owned);

        Self {
            host_kind,
            host_app_bundle_id,
            captured_at: terminal_id.as_ref().map(|_| event.occurred_at),
            terminal_id,
        }
    }
}

fn row_to_event(row: sqlx::sqlite::SqliteRow) -> Result<StoredCodexEvent> {
    Ok(StoredCodexEvent {
        event_id: row.try_get("event_id")?,
        event_type: event_type_from_text(row.try_get::<String, _>("event_type")?.as_str())?,
        session_id: row.try_get("session_id")?,
        task_id: row.try_get("task_id")?,
        occurred_at: DateTime::parse_from_rfc3339(
            row.try_get::<String, _>("occurred_at")?.as_str(),
        )?
        .with_timezone(&Utc),
        payload: serde_json::from_str(&row.try_get::<String, _>("payload")?)?,
    })
}

fn event_type_to_text(event_type: &CodexHookEventType) -> &'static str {
    match event_type {
        CodexHookEventType::SessionStarted => "session.started",
        CodexHookEventType::SessionEnded => "session.ended",
        CodexHookEventType::TaskStarted => "task.started",
        CodexHookEventType::TaskCompleted => "task.completed",
        CodexHookEventType::TaskFailed => "task.failed",
        CodexHookEventType::PermissionWaiting => "permission.waiting",
        CodexHookEventType::InputWaiting => "input.waiting",
        CodexHookEventType::StatusSnapshot => "status.snapshot",
        CodexHookEventType::CompactionStarted => "compaction.started",
        CodexHookEventType::CompactionCompleted => "compaction.completed",
    }
}

fn event_type_from_text(value: &str) -> Result<CodexHookEventType> {
    Ok(match value {
        "session.started" => CodexHookEventType::SessionStarted,
        "session.ended" => CodexHookEventType::SessionEnded,
        "task.started" => CodexHookEventType::TaskStarted,
        "task.completed" => CodexHookEventType::TaskCompleted,
        "task.failed" => CodexHookEventType::TaskFailed,
        "permission.waiting" => CodexHookEventType::PermissionWaiting,
        "input.waiting" => CodexHookEventType::InputWaiting,
        "status.snapshot" => CodexHookEventType::StatusSnapshot,
        "compaction.started" => CodexHookEventType::CompactionStarted,
        "compaction.completed" => CodexHookEventType::CompactionCompleted,
        other => anyhow::bail!("unsupported stored Codex event type: {other}"),
    })
}
