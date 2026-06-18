# Harness Bar Runbook

Harness Bar is a Rust + Tauri 2 macOS menu bar utility for tracking AI provider usage. The current provider implementation is Codex-first: it stores Codex sessions and hook events, rolls up weekly usage, and maps waiting-for-human events to intervention notifications.

## Prerequisites

- Node.js 20 or newer.
- Rust stable with Cargo.
- The user's Cargo mirror configuration in `~/.cargo/config.toml`:

```toml
[source.crates-io]
replace-with = 'mirror'

[source.mirror]
registry = "sparse+https://mirrors.tuna.tsinghua.edu.cn/crates.io-index/"

[registries.mirror]
index = "sparse+https://mirrors.tuna.tsinghua.edu.cn/crates.io-index/"
```

## Install

```bash
npm install
```

Cargo dependencies are resolved by the workspace when running tests or Tauri commands.

## Development

Run the web UI only:

```bash
npm run dev
```

Run the Tauri app:

```bash
npm run tauri dev
```

The app is configured as a macOS menu bar utility. It starts without a Dock-facing window, shows a template icon in the top menu bar, opens the popover when that icon is clicked, and hides the popover when it loses focus or receives a close request.

Install Codex lifecycle hooks for session, task, and intervention analytics:

```bash
make install-codex-hooks
```

Then start a new Codex process and use `/hooks` in the Codex TUI to review and enable the Harness Bar command hooks. Harness Bar must be running while Codex sessions are active. The hook forwarder does not interrupt Codex when delivery fails, but writes diagnostics to `${TMPDIR:-/tmp}/harness-bar-codex-hook.log`. Historical sessions are not backfilled.

Build the release app, dmg installer, and install the current Codex hook
forwarder:

```bash
make release
```

The release artifacts are written to:

```text
target/release/bundle/macos/Harness Bar.app
target/release/bundle/dmg/*.dmg
```

The DMG is created from the ad-hoc signed app bundle. If notification
authorization fails only after installing from the DMG, rerun `make release` and
verify the mounted DMG app with `codesign --verify --deep --strict`.

For first-run QA from the DMG:

1. Launch the DMG-installed `Harness Bar.app`.
2. Click the menu bar icon.
3. If the setup row appears, click **Set up Codex**.
4. Confirm `~/.codex/hooks/harness-bar-codex-hook`,
   `~/.codex/hooks/enrich-codex-hook.py`, and `~/.codex/hooks.json` exist.
5. Accept the macOS notification prompt if it appears.
6. Start a new Codex CLI session and run `/hooks` to trust the Harness Bar
   command hooks.

Harness Bar binds its local hook endpoint during app startup. If another development or release instance already owns `127.0.0.1:17382`, the new instance exits instead of opening with stale session data.

## Verification

Run frontend tests:

```bash
npm test
```

Run TypeScript checks:

```bash
npm run typecheck
```

Run the production web build:

```bash
npm run build
```

Run Rust tests:

```bash
cargo test --workspace
```

## Codex Usage Sources

Usage is normalized through a priority ladder informed by CodexBar-style provider probing:

1. Official account or app-server usage, when available.
2. Codex `/status` output or status snapshots.
3. Hook/session-derived usage from local Codex activity.
4. Estimated usage when no higher-confidence source is available.

The app records individual sessions and deduplicates hook events by event id. If Codex does not expose a reliable usage API, `/status` parsing and local session history remain the fallback path.

## Codex Hook Payloads

Example session start:

```json
{
  "event": "session_started",
  "event_id": "evt-session-1",
  "session_id": "codex-session-1",
  "provider": "codex",
  "occurred_at": "2026-05-29T10:00:00Z",
  "cwd": "/Users/zhongsjie/Documents/Repository/atomage.cn/harness-bar",
  "model": "gpt-5.1-codex"
}
```

Example task completion:

```json
{
  "event": "task_completed",
  "event_id": "evt-task-1",
  "session_id": "codex-session-1",
  "provider": "codex",
  "occurred_at": "2026-05-29T10:08:00Z",
  "task": "implement provider modal",
  "duration_seconds": 480
}
```

Example intervention:

```json
{
  "event": "permission_waiting",
  "event_id": "evt-permission-1",
  "session_id": "codex-session-1",
  "provider": "codex",
  "occurred_at": "2026-05-29T10:12:00Z",
  "reason": "command_requires_approval",
  "command": "npm run tauri dev"
}
```

Intervention events should show as user-action notifications and increment weekly intervention metrics. System notifications are also emitted when Codex finishes a response (`Stop`) or records a task failure. Regular `PostToolUse` events do not emit completion notifications.
