use chrono::{TimeZone, Utc};
use harness_bar::codex_tokens::parse_codex_transcript_tokens;
use std::io::Write;

#[test]
fn session_total_uses_last_total_token_snapshot() {
    let mut file = tempfile::NamedTempFile::new().expect("temp file");
    write!(
        file,
        "{}\n{}\n",
        token_count_line("2026-06-04T00:00:01Z", 100, 100),
        token_count_line("2026-06-04T00:00:02Z", 250, 150)
    )
    .expect("write jsonl");

    let usage = parse_codex_transcript_tokens(file.path()).expect("tokens parse");

    assert_eq!(usage.session_total_tokens, Some(250));
}

#[test]
fn task_tokens_sum_last_usage_between_matching_task_boundaries() {
    let mut file = tempfile::NamedTempFile::new().expect("temp file");
    write!(
        file,
        "{}\n{}\n{}\n{}\n{}\n{}\n",
        task_started_line("2026-06-04T00:00:00Z", "turn-1"),
        token_count_line("2026-06-04T00:00:01Z", 100, 100),
        token_count_line("2026-06-04T00:00:02Z", 250, 150),
        task_complete_line("2026-06-04T00:00:03Z", "turn-1"),
        token_count_line("2026-06-04T00:00:04Z", 999, 749),
        task_complete_line("2026-06-04T00:00:05Z", "turn-other")
    )
    .expect("write jsonl");

    let usage = parse_codex_transcript_tokens(file.path()).expect("tokens parse");

    assert_eq!(usage.session_total_tokens, Some(999));
    assert_eq!(usage.tasks.len(), 1);
    assert_eq!(usage.tasks[0].turn_id, "turn-1");
    assert_eq!(usage.tasks[0].token_count, 250);
    assert_eq!(
        usage.tasks[0].started_at,
        Utc.with_ymd_and_hms(2026, 6, 4, 0, 0, 0).unwrap()
    );
    assert_eq!(
        usage.tasks[0].completed_at,
        Utc.with_ymd_and_hms(2026, 6, 4, 0, 0, 3).unwrap()
    );
}

fn task_started_line(timestamp: &str, turn_id: &str) -> String {
    serde_json::json!({
        "timestamp": timestamp,
        "type": "event_msg",
        "payload": {
            "type": "task_started",
            "turn_id": turn_id
        }
    })
    .to_string()
}

fn task_complete_line(timestamp: &str, turn_id: &str) -> String {
    serde_json::json!({
        "timestamp": timestamp,
        "type": "event_msg",
        "payload": {
            "type": "task_complete",
            "turn_id": turn_id
        }
    })
    .to_string()
}

fn token_count_line(timestamp: &str, total_tokens: i64, last_tokens: i64) -> String {
    serde_json::json!({
        "timestamp": timestamp,
        "type": "event_msg",
        "payload": {
            "type": "token_count",
            "info": {
                "total_token_usage": {
                    "total_tokens": total_tokens
                },
                "last_token_usage": {
                    "total_tokens": last_tokens
                }
            }
        }
    })
    .to_string()
}
