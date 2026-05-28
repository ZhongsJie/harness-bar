use harness_bar::models::UsageSource;
use harness_bar::providers::codex::parse_codex_status_snapshot;
use harness_bar::providers::codex_usage::{
    codex_cli_rpc_plan, codex_usage_source_order, discover_codex_auth_path,
    discover_codex_session_dirs, CodexUsageSource,
};
use harness_bar::usage::{choose_usage_snapshot, UsageCandidate};
use std::path::PathBuf;

#[test]
fn official_usage_wins_over_status_and_estimated() {
    let candidates = vec![
        UsageCandidate {
            source: UsageSource::Estimated,
            usage_percent: Some(55.0),
        },
        UsageCandidate {
            source: UsageSource::Status,
            usage_percent: Some(68.0),
        },
        UsageCandidate {
            source: UsageSource::Official,
            usage_percent: Some(72.0),
        },
    ];

    let chosen = choose_usage_snapshot(candidates).expect("candidate exists");

    assert_eq!(chosen.source, UsageSource::Official);
    assert_eq!(chosen.usage_percent, Some(72.0));
}

#[test]
fn status_usage_wins_when_official_is_absent() {
    let candidates = vec![
        UsageCandidate {
            source: UsageSource::Estimated,
            usage_percent: Some(40.0),
        },
        UsageCandidate {
            source: UsageSource::Status,
            usage_percent: Some(68.0),
        },
    ];

    let chosen = choose_usage_snapshot(candidates).expect("candidate exists");

    assert_eq!(chosen.source, UsageSource::Status);
}

#[test]
fn lower_priority_usage_with_percent_wins_over_empty_official_candidate() {
    let candidates = vec![
        UsageCandidate {
            source: UsageSource::Official,
            usage_percent: None,
        },
        UsageCandidate {
            source: UsageSource::Status,
            usage_percent: Some(68.0),
        },
    ];

    let chosen = choose_usage_snapshot(candidates).expect("candidate exists");

    assert_eq!(chosen.source, UsageSource::Status);
    assert_eq!(chosen.usage_percent, Some(68.0));
}

#[test]
fn parses_status_snapshot_text() {
    let snapshot = parse_codex_status_snapshot(
        "Plan: ChatGPT Plus\nModel: GPT-5.1-Codex\nAgentic usage: 68% used\nResets in 2d 14h\nCredits: available",
    );

    assert_eq!(snapshot.plan.as_deref(), Some("ChatGPT Plus"));
    assert_eq!(snapshot.model.as_deref(), Some("GPT-5.1-Codex"));
    assert_eq!(snapshot.usage_percent, Some(68.0));
    assert_eq!(snapshot.limit_label.as_deref(), Some("available"));
}

#[test]
fn codex_usage_source_order_matches_codexbar_informed_ladder() {
    assert_eq!(
        codex_usage_source_order(),
        vec![
            CodexUsageSource::OAuthApi,
            CodexUsageSource::CliRpc,
            CodexUsageSource::WebDashboard,
            CodexUsageSource::StatusSnapshot,
            CodexUsageSource::LocalLogScan,
            CodexUsageSource::HookLedger,
        ]
    );
}

#[test]
fn discovers_codex_auth_path_from_codex_home_first() {
    let path = discover_codex_auth_path(
        Some(PathBuf::from("/tmp/codex-home")),
        PathBuf::from("/Users/example"),
    );

    assert_eq!(path, PathBuf::from("/tmp/codex-home/auth.json"));
}

#[test]
fn discovers_known_codex_session_dirs() {
    let dirs = discover_codex_session_dirs(
        Some(PathBuf::from("/tmp/codex-home")),
        PathBuf::from("/Users/example"),
    );

    assert_eq!(
        dirs,
        vec![
            PathBuf::from("/tmp/codex-home/sessions"),
            PathBuf::from("/tmp/codex-home/archived_sessions"),
            PathBuf::from("/Users/example/.codex/sessions"),
            PathBuf::from("/Users/example/.codex/archived_sessions"),
        ]
    );
}

#[test]
fn codex_cli_rpc_plan_uses_app_server_with_timeouts() {
    let plan = codex_cli_rpc_plan();

    assert_eq!(plan.executable, "codex");
    assert_eq!(plan.args, vec!["app-server"]);
    assert_eq!(plan.startup_timeout_ms, 4_000);
    assert_eq!(plan.request_timeout_ms, 3_000);
}
