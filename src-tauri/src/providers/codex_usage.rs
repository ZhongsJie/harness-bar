use std::path::PathBuf;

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

pub fn discover_codex_session_dirs(
    codex_home: Option<PathBuf>,
    home_dir: PathBuf,
) -> Vec<PathBuf> {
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
        executable: "codex".to_owned(),
        args: vec!["app-server".to_owned()],
        startup_timeout_ms: 4_000,
        request_timeout_ms: 3_000,
    }
}
