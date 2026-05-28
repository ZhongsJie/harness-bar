# Harness Bar Design Spec

Date: 2026-05-28

## Summary

Harness Bar is a macOS menu bar utility for tracking AI provider usage and surfacing Codex intervention alerts. The MVP prioritizes Codex. It uses Rust with Tauri 2: Rust owns data ingestion, session accounting, persistence, aggregation, and notifications; the Tauri web UI renders the menu bar popover and provider management surfaces from the existing UI design.

The product must work even when official usage data is unavailable. It therefore combines official data, Codex CLI/RPC usage probes, Codex status snapshots, hook-driven local session accounting, and fallback probe patterns inspired by open-source tools such as CodexBar and ClaudeBar.

## Goals

- Implement a macOS menu bar utility matching the supplied design direction.
- Support adding providers, with Codex fully implemented first.
- Track Codex usage at provider, weekly, daily, and individual session levels.
- Show task count, active time, interventions, average task duration, recent activity, plan/model/credit metadata, and reset information when available.
- Alert the user when Codex requires manual intervention in Terminal.
- Prefer official usage data when available; otherwise use Codex `/status` snapshots and local hook-derived usage accounting.
- Keep provider integration extensible for Claude, Gemini, OpenRouter, and future providers.

## Non-Goals For MVP

- Full implementation of non-Codex providers.
- Guaranteed real-time official ChatGPT/Codex quota if OpenAI does not expose a stable user-facing API.
- Direct control of arbitrary Terminal sessions unless Codex hook payloads provide enough context.
- Cloud sync.
- Team or organization analytics beyond locally available account/session data.

## Current Project State

The repository currently contains the UI design image at `docs/designs/ui/ui.png`. There is no Rust/Tauri project scaffold yet, and the directory is not currently a git repository.

The design defines:

- 420 x 620 px main menu bar popover.
- 520 x 420 px add provider modal.
- 380 x 156 px Codex intervention notification.
- macOS visual tokens based on SF Pro, 8/16 pt spacing, subtle shadows, rounded surfaces, and system blue primary actions.

## Product Architecture

The app uses Tauri 2 with a Rust core and web UI.

Rust core responsibilities:

- Provider registry and provider adapter interfaces.
- Codex hook receiver.
- Codex `/status` snapshot capture and parsing where available.
- Local session ledger.
- Usage aggregation and daily/weekly rollups.
- SQLite persistence.
- macOS notification/action bridge.
- Tauri commands exposed to the UI.

Web UI responsibilities:

- Menu bar popover.
- Add provider modal.
- Provider selector.
- Usage cards, weekly chart, recent activity, and footer metadata.
- Hook installation settings.
- Notification and intervention state presentation.

Storage responsibilities:

- Persist providers, provider accounts, Codex sessions, Codex events, usage snapshots, interventions, daily rollups, and settings in local SQLite.

## Provider Model

All providers implement a common provider interface. Codex is the first complete implementation.

Provider adapter capabilities:

- `connect`: configure credentials or local integration.
- `disconnect`: remove active configuration.
- `refresh_usage`: load usage from official API, status snapshot, probe, or local ledger.
- `list_sessions`: return recent sessions.
- `list_activity`: return normalized event stream.
- `install_hooks`: install integration hooks where supported.
- `health`: return connected, degraded, disconnected, or waiting state.

MVP provider status:

- Codex: configured and functional.
- Claude, Gemini, OpenRouter: visible in Add Provider modal with Connect actions disabled or marked coming soon unless implementation is added later.

## Codex Data Source Priority

Codex usage data is resolved through a fallback ladder:

1. Codex OAuth/API adapter

   Harness Bar first checks whether Codex account credentials are available in the local Codex config path, normally `~/.codex/auth.json` or `$CODEX_HOME/auth.json`. If a stable OpenAI/Codex usage endpoint is available for those credentials, Harness Bar uses it for account identity, plan, usage windows, limits, reset timing, and credits. Data from this path is marked `official`.

2. Codex CLI RPC adapter

   If the OAuth/API path is unavailable, Harness Bar attempts a bounded local CLI RPC probe using Codex's app-server style interface when present. The adapter must request account and rate-limit data and enforce startup and per-request timeouts so a hung CLI process cannot stall refresh. Data from this path is marked `status` unless the response is documented as official account data.

3. Optional OpenAI web dashboard adapter

   If explicitly enabled by the user, Harness Bar can use the ChatGPT/Codex web dashboard for extras such as credits, code review remaining, detailed usage breakdowns, and usage history. This path must be opt-in because it may require browser cookies, WebView/session handling, and additional background network activity.

4. Codex `/status` snapshot adapter

   Harness Bar can parse saved or manually captured Codex `/status` output for diagnostics and fallback coverage. This adapter is not the default background path because launching a bare interactive Codex TUI can trigger auth flows or browser tabs. Parsed fields may include credits, 5-hour limit, weekly limit, reset text, plan, model, and raw text.

5. Local Codex cost/session log scan

   Harness Bar scans known Codex session log locations when the user enables local usage scanning: `$CODEX_HOME/sessions`, `$CODEX_HOME/archived_sessions`, `~/.codex/sessions`, and `~/.codex/archived_sessions`. The scanner records token/count evidence, model buckets, dates, and source file metadata without crawling unrelated filesystem paths.

6. Hook-based local session ledger

   Every Codex hook event updates the local ledger. This source records session timing, task state, interventions, workspace, model, terminal metadata, and active duration. Weekly charts, task count, active time, interventions, and average task time must remain available from this ledger even when quota data is unavailable.

7. Open-source probe fallback patterns

   If the sources above are insufficient, implementation can reference provider/probe/central monitor patterns from mature open-source menu bar tools such as CodexBar and ClaudeBar. This is a design reference only; Harness Bar must not tightly couple to their internals.

## Codex Hook Integration

Harness Bar supports both user-level and project-level Codex hooks.

Default install target:

- User-level `~/.codex/hooks.json`.

Experimental install target:

- Project-level `<repo>/.codex/hooks.json`.

Event delivery:

- Primary: local HTTP endpoint at `http://127.0.0.1:<port>/hooks/codex`.
- Fallback: CLI entrypoint `harness-bar hook codex --event <json>`.

Normalized event type:

```rust
struct CodexHookEvent {
    event_id: String,
    event_type: CodexHookEventType,
    occurred_at: DateTime<Utc>,
    session_id: Option<String>,
    task_id: Option<String>,
    workspace_path: Option<PathBuf>,
    terminal_hint: Option<String>,
    model: Option<String>,
    payload: serde_json::Value,
}
```

MVP event types:

- `session.started`
- `session.ended`
- `task.started`
- `task.completed`
- `task.failed`
- `permission.waiting`
- `input.waiting`
- `status.snapshot`

Deduplication:

- Prefer hook-provided event ids.
- If no id exists, derive a stable hash from event type, session id, task id, timestamp bucket, and payload.
- Duplicate events do not create duplicate interventions or rollup rows.

## Intervention Alerts

`permission.waiting` and `input.waiting` create intervention records and trigger a macOS notification.

Notification UI:

- Title: `Codex needs input`.
- Body: concise reason such as `Terminal task is waiting for permission`.
- Actions: `Open Terminal`, `Allow once`, `Dismiss`.

Action behavior:

- `Open Terminal`: focus the related terminal/session when reliable metadata exists. If focus is not reliable in MVP, open Harness Bar session detail and show workspace/path context.
- `Allow once`: enabled only when the hook payload includes a safe approval token or command. Otherwise hide or disable it.
- `Dismiss`: closes the notification but keeps the intervention record.

Intervention lifecycle:

- `waiting`
- `opened`
- `allowed`
- `dismissed`
- `resolved`

The menu bar badge must switch to `Waiting for input` while unresolved interventions exist.

## Session Accounting

Harness Bar records individual Codex sessions even when official usage is unavailable.

Session fields:

- `session_id`
- `provider_id`
- `started_at`
- `ended_at`
- `workspace_path`
- `terminal_hint`
- `model`
- `status`
- `active_duration_seconds`
- `task_count`
- `intervention_count`
- `latest_status_snapshot_id`

Usage snapshot fields:

- `snapshot_id`
- `provider_id`
- `session_id`
- `source`: `official`, `status`, `hook`, or `estimated`
- `captured_at`
- `plan`
- `model`
- `usage_percent`
- `limit_label`
- `reset_at`
- `raw_text`
- `raw_json`

Daily rollups:

- Date.
- Provider id.
- Task count.
- Active duration.
- Intervention count.
- Estimated usage percent or official usage percent where available.
- Source confidence.

## UI Design

The web UI follows the supplied macOS-style design.

Main popover:

- Provider selector with Codex selected by default.
- Add provider button.
- Status badge: `Codex active`, `Waiting for input`, `Disconnected`, or `Degraded`.
- Agentic usage card with percent ring. Official data shows as authoritative; estimated data is labeled `estimated`.
- Weekly bar chart from daily rollups.
- Summary metrics: tasks, active time, interventions, average task duration.
- Recent activity list from normalized Codex events.
- Footer metadata for plan, model, and credits/limit status.
- Informational note explaining that usage varies by task complexity and reset rules.

Add Provider modal:

- Codex row shows `Configured` once hooks and provider setup are complete.
- Claude, Gemini, and OpenRouter rows are visible for future expansion.
- Connect actions for incomplete providers are disabled and labeled `Coming soon` until their adapters are implemented.

Intervention notification:

- Uses the design's warning icon, compact title/body, and three action buttons.
- Notification content mirrors the latest unresolved intervention.

## Storage Schema

Initial SQLite tables:

- `providers`
- `provider_accounts`
- `codex_sessions`
- `codex_events`
- `usage_snapshots`
- `interventions`
- `daily_rollups`
- `settings`

Indexes:

- Provider and timestamp indexes for activity and chart queries.
- Session id indexes for session detail.
- Event id unique index for deduplication.
- Intervention status index for badge state.

## Rust Module Boundaries

- `providers`: shared provider trait, registry, provider status types.
- `providers::codex`: Codex adapter, hook parser, status snapshot parser, hook installer.
- `hook_server`: localhost HTTP receiver and CLI hook dispatch.
- `usage`: aggregation, daily/weekly rollups, confidence/source priority.
- `storage`: SQLite repositories and migrations.
- `notifications`: macOS notification and action bridge.
- `commands`: Tauri commands exposed to UI.
- `settings`: app configuration, install paths, feature flags.

## Error Handling

- Official API failure falls back to status snapshots and local ledger without breaking the UI.
- `/status` parsing failure stores raw status text and marks parsed fields unavailable.
- Hook install failure reports exact path and permission reason.
- Hook delivery failure is observable through a setup health check.
- Notification actions that cannot be completed move the intervention to a visible unresolved state instead of silently dropping it.
- Data source confidence is displayed or available to the UI so estimated data is not confused with official quota.

## Testing Strategy

Rust tests:

- Hook payload parsing.
- Event deduplication.
- Session ledger updates.
- `/status` parser tolerance for incomplete or changed output.
- Data source priority and fallback behavior.
- Daily and weekly rollup generation.
- Intervention lifecycle transitions.

UI tests:

- Provider state rendering.
- Official versus estimated usage labels.
- Waiting intervention badge state.
- Recent activity rendering.
- Add Provider modal states.

Integration tests:

- Local hook HTTP endpoint accepts valid events.
- CLI hook fallback accepts equivalent payloads.
- SQLite migrations initialize correctly.
- Notification command layer receives expected intervention actions.

## External References

- OpenAI Codex CLI documentation: https://developers.openai.com/codex/cli
- OpenAI Help article indicating Codex usage counts toward ChatGPT agentic usage: https://help.openai.com/es-es/articles/11369540-usar-codex-con-tu-plan-de-chatgpt
- OpenAI Codex issue requesting non-interactive `/status` output: https://github.com/openai/codex/issues/10233
- OpenAI Codex issue discussing hook configuration behavior: https://github.com/openai/codex/issues/17532
- CodexBar reference project: https://github.com/steipete/CodexBar
- CodexBar Codex provider data-source notes: https://github.com/steipete/CodexBar/blob/main/docs/codex.md
- ClaudeBar reference project: https://github.com/tddworks/ClaudeBar

## Open Implementation Notes

- Treat official usage APIs and Codex CLI RPC methods as optional until confirmed by implementation-time testing.
- Implement OAuth/API, CLI RPC, web dashboard, `/status`, local log scan, and hook ledger as separate adapters behind one Codex usage facade.
- Implement `/status` capture behind a narrow manual/diagnostic adapter so parser changes do not affect the rest of the app.
- Keep local log scanning limited to known Codex session directories and cache scan results to avoid repeated expensive reads.
- Keep project-level hooks marked experimental until Codex hook behavior is verified across interactive and non-interactive sessions.
- Do not expose `Allow once` unless the incoming hook payload contains a safe and explicit approval mechanism.
