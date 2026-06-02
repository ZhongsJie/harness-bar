use harness_bar::models::UsageSource;
use harness_bar::providers::codex::parse_codex_status_snapshot;
use harness_bar::providers::codex_usage::{
    codex_cli_rpc_plan, codex_usage_source_order, discover_codex_auth_path,
    discover_codex_session_dirs, fetch_codex_cli_usage_with_plan,
    parse_codex_cli_rate_limits_response, CodexCliRpcPlan, CodexUsageSource,
};
use harness_bar::usage::{choose_usage_snapshot, UsageCandidate};
use std::fs;
use std::os::unix::fs::PermissionsExt;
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

    assert!(
        plan.executable == "codex" || plan.executable.ends_with("/codex"),
        "unexpected Codex CLI executable: {}",
        plan.executable
    );
    assert_eq!(plan.args, vec!["app-server"]);
    assert_eq!(plan.startup_timeout_ms, 4_000);
    assert_eq!(plan.request_timeout_ms, 8_000);
}

#[test]
fn parses_codex_cli_rpc_rate_limits_response() {
    let limits = parse_codex_cli_rate_limits_response(&serde_json::json!({
        "rateLimits": {
            "primary": {
                "usedPercent": 12,
                "windowDurationMins": 300,
                "resetsAt": 1766948068
            },
            "secondary": {
                "usedPercent": 43,
                "windowDurationMins": 10080,
                "resetsAt": 1767407914
            },
            "credits": {
                "hasCredits": true,
                "unlimited": false,
                "balance": "7"
            },
            "planType": "pro"
        }
    }))
    .expect("rate limits parse");

    assert_eq!(limits.primary.expect("primary").used_percent, 12.0);
    assert_eq!(limits.secondary.expect("secondary").used_percent, 43.0);
    assert_eq!(
        limits.credits.expect("credits").balance.as_deref(),
        Some("7")
    );
    assert_eq!(limits.plan_type.as_deref(), Some("pro"));
}

#[tokio::test]
async fn codex_cli_rpc_fetches_rate_limits_and_account() {
    let dir = tempfile::tempdir().expect("tempdir opens");
    let executable = dir.path().join("codex-app-server-stub");
    fs::write(
        &executable,
        r#"#!/usr/bin/env python3
import json
import sys

for line in sys.stdin:
    if not line.strip():
        continue
    message = json.loads(line)
    method = message.get("method")
    if method == "initialized":
        continue
    identifier = message.get("id")
    if method == "initialize":
        payload = {"id": identifier, "result": {}}
    elif method == "account/rateLimits/read":
        payload = {"id": identifier, "result": {"rateLimits": {
            "primary": {"usedPercent": 12, "windowDurationMins": 300, "resetsAt": 1766948068},
            "secondary": {"usedPercent": 43, "windowDurationMins": 10080, "resetsAt": 1767407914},
            "credits": {"hasCredits": True, "unlimited": False, "balance": "7"}
        }}}
    elif method == "account/read":
        payload = {"id": identifier, "result": {"account": {
            "type": "chatgpt", "email": "stub@example.com", "planType": "pro"
        }, "requiresOpenaiAuth": False}}
    else:
        payload = {"id": identifier, "result": {}}
    print(json.dumps(payload), flush=True)
"#,
    )
    .expect("stub writes");
    let mut permissions = fs::metadata(&executable)
        .expect("stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&executable, permissions).expect("stub is executable");

    let snapshot = fetch_codex_cli_usage_with_plan(&CodexCliRpcPlan {
        executable: executable.to_string_lossy().into_owned(),
        args: vec![],
        startup_timeout_ms: 3_000,
        request_timeout_ms: 1_000,
    })
    .await
    .expect("RPC snapshot loads");

    assert_eq!(snapshot.primary.expect("primary").used_percent, 12.0);
    assert_eq!(snapshot.secondary.expect("secondary").used_percent, 43.0);
    assert_eq!(
        snapshot.credits.expect("credits").balance.as_deref(),
        Some("7")
    );
    assert_eq!(snapshot.account_email.as_deref(), Some("stub@example.com"));
    assert_eq!(snapshot.account_plan_type.as_deref(), Some("pro"));
}
