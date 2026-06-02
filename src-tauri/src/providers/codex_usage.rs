use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexUsageSource {
    OAuthApi,
    CliRpc,
    WebDashboard,
    StatusSnapshot,
    LocalLogScan,
    HookLedger,
}

pub fn codex_usage_source_order() -> Vec<CodexUsageSource> {
    vec![
        CodexUsageSource::OAuthApi,
        CodexUsageSource::CliRpc,
        CodexUsageSource::WebDashboard,
        CodexUsageSource::StatusSnapshot,
        CodexUsageSource::LocalLogScan,
        CodexUsageSource::HookLedger,
    ]
}

pub fn discover_codex_auth_path(codex_home: Option<PathBuf>, home_dir: PathBuf) -> PathBuf {
    codex_home
        .unwrap_or_else(|| home_dir.join(".codex"))
        .join("auth.json")
}

pub fn discover_codex_session_dirs(codex_home: Option<PathBuf>, home_dir: PathBuf) -> Vec<PathBuf> {
    let primary_home = codex_home.unwrap_or_else(|| home_dir.join(".codex"));
    let default_home = home_dir.join(".codex");
    let mut dirs = vec![
        primary_home.join("sessions"),
        primary_home.join("archived_sessions"),
    ];

    if primary_home != default_home {
        dirs.push(default_home.join("sessions"));
        dirs.push(default_home.join("archived_sessions"));
    }

    dirs
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexCliRpcPlan {
    pub executable: String,
    pub args: Vec<String>,
    pub startup_timeout_ms: u64,
    pub request_timeout_ms: u64,
}

pub fn codex_cli_rpc_plan() -> CodexCliRpcPlan {
    CodexCliRpcPlan {
        executable: resolve_codex_executable(),
        args: vec!["app-server".to_owned()],
        startup_timeout_ms: 4_000,
        request_timeout_ms: 8_000,
    }
}

fn resolve_codex_executable() -> String {
    if let Some(path) = std::env::var_os("CODEX_CLI_PATH") {
        return path.to_string_lossy().into_owned();
    }

    ["/opt/homebrew/bin/codex", "/usr/local/bin/codex"]
        .iter()
        .find(|path| Path::new(path).is_file())
        .map(|path| (*path).to_owned())
        .unwrap_or_else(|| "codex".to_owned())
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodexRateLimitWindow {
    pub used_percent: f64,
    pub window_duration_mins: Option<i64>,
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodexCreditsSnapshot {
    pub has_credits: bool,
    pub unlimited: bool,
    pub balance: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodexCliUsageSnapshot {
    pub primary: Option<CodexRateLimitWindow>,
    pub secondary: Option<CodexRateLimitWindow>,
    pub credits: Option<CodexCreditsSnapshot>,
    pub plan_type: Option<String>,
    #[serde(default)]
    pub account_email: Option<String>,
    #[serde(default)]
    pub account_plan_type: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexRateLimitsResponse {
    rate_limits: CodexCliUsageSnapshot,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexAccountResponse {
    account: Option<CodexAccountDetails>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexAccountDetails {
    email: Option<String>,
    plan_type: Option<String>,
}

pub fn parse_codex_cli_rate_limits_response(value: &Value) -> Result<CodexCliUsageSnapshot> {
    Ok(
        serde_json::from_value::<CodexRateLimitsResponse>(value.clone())
            .context("Codex CLI rate limits response is invalid")?
            .rate_limits,
    )
}

pub async fn fetch_codex_cli_usage() -> Result<CodexCliUsageSnapshot> {
    fetch_codex_cli_usage_with_plan(&codex_cli_rpc_plan()).await
}

pub async fn fetch_codex_cli_usage_with_plan(
    plan: &CodexCliRpcPlan,
) -> Result<CodexCliUsageSnapshot> {
    let mut child = Command::new(&plan.executable)
        .args(&plan.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("failed to start {}", plan.executable))?;
    let mut stdin = child
        .stdin
        .take()
        .context("Codex CLI stdin is unavailable")?;
    let stdout = child
        .stdout
        .take()
        .context("Codex CLI stdout is unavailable")?;
    let mut lines = BufReader::new(stdout).lines();

    request(
        &mut stdin,
        &mut lines,
        1,
        "initialize",
        json!({"clientInfo": {"name": "harness-bar", "version": env!("CARGO_PKG_VERSION")}}),
        plan.startup_timeout_ms,
    )
    .await?;
    notify(&mut stdin, "initialized", json!({})).await?;
    let rate_limits = request(
        &mut stdin,
        &mut lines,
        2,
        "account/rateLimits/read",
        json!({}),
        plan.request_timeout_ms,
    )
    .await?;
    let mut snapshot = parse_codex_cli_rate_limits_response(&rate_limits)?;
    if let Ok(account) = request(
        &mut stdin,
        &mut lines,
        3,
        "account/read",
        json!({}),
        plan.request_timeout_ms,
    )
    .await
    {
        if let Ok(account) = serde_json::from_value::<CodexAccountResponse>(account) {
            snapshot.account_email = account
                .account
                .as_ref()
                .and_then(|value| value.email.clone());
            snapshot.account_plan_type = account.account.and_then(|value| value.plan_type);
        }
    }

    let _ = child.kill().await;
    Ok(snapshot)
}

async fn notify(stdin: &mut ChildStdin, method: &str, params: Value) -> Result<()> {
    write_message(stdin, &json!({"method": method, "params": params})).await
}

async fn request(
    stdin: &mut ChildStdin,
    lines: &mut Lines<BufReader<ChildStdout>>,
    id: u64,
    method: &str,
    params: Value,
    timeout_ms: u64,
) -> Result<Value> {
    write_message(
        stdin,
        &json!({"id": id, "method": method, "params": params}),
    )
    .await?;

    loop {
        let line = timeout(Duration::from_millis(timeout_ms), lines.next_line())
            .await
            .with_context(|| format!("timed out waiting for Codex CLI response to {method}"))??
            .with_context(|| format!("Codex CLI closed stdout while handling {method}"))?;
        let message: Value =
            serde_json::from_str(&line).context("Codex CLI returned invalid JSON")?;
        if message.get("id").and_then(Value::as_u64) != Some(id) {
            continue;
        }
        if let Some(error) = message.get("error") {
            bail!("Codex CLI {method} failed: {error}");
        }
        return message
            .get("result")
            .cloned()
            .with_context(|| format!("Codex CLI {method} response has no result"));
    }
}

async fn write_message(stdin: &mut ChildStdin, message: &Value) -> Result<()> {
    stdin
        .write_all(format!("{}\n", serde_json::to_string(message)?).as_bytes())
        .await?;
    stdin.flush().await?;
    Ok(())
}
