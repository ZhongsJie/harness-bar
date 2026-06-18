<p align="center">
  <img src="src/assets/app-icon.png" alt="Harness Bar app icon" width="128" height="128">
</p>

# Harness Bar

Harness Bar is a macOS menu bar companion for OpenAI Codex. It keeps Codex usage,
active sessions, recent activity, and intervention alerts visible without
opening the Codex terminal UI.

The app is built with Tauri 2, Rust, React, and TypeScript. It runs as a compact
menu bar utility, listens for local Codex lifecycle hooks, stores session events
locally, and renders a native-feeling popover for quick status checks.

<p align="center">
  <img src="docs/assets/harness-bar-popover.png" alt="Harness Bar menu bar popover showing Codex usage, token activity, sessions, and recent activity" width="400">
</p>

The popover is designed as the primary workflow surface: it shows Codex setup
status, 5-hour and weekly quota usage, weekly token activity, active sessions,
recent activity, plan/model details, and quick access to settings from the menu
bar.

## Why Harness Bar?

Codex is easiest to drive from a terminal, but terminal sessions are not always
easy to monitor once several tasks are running. Harness Bar gives you a small
system-level surface for:

- tracking 5-hour and weekly usage windows;
- seeing active Codex sessions across projects;
- reviewing this week's token activity;
- opening a session's terminal from the menu bar;
- receiving alerts when Codex needs human input or finishes a response;
- keeping recent Codex activity visible without reading raw transcript files.

## Current Capabilities

- **Menu bar popover**: a dark, translucent macOS-style popover with Codex status,
  usage, weekly token activity, sessions, recent activity, plan, and model.
- **Usage tracking**: combines official Codex usage data when available with
  local hook/session-derived fallback data.
- **Weekly activity retention**: keeps current-week activity and prunes older
  stored Codex events each week.
- **Session list**: shows currently active or waiting Codex sessions, sorted by
  waiting state and latest activity.
- **Session overflow menu**: displays additional sessions in a lightweight
  submenu with project name and session id.
- **Recent activity**: records current-week Codex hook events such as task
  started, task completed, permission waiting, compaction, and session start.
- **Terminal activation**: attempts to return you to the originating terminal
  session when a session row or notification is clicked. If the exact terminal
  cannot be located, Harness Bar falls back to activating the host app when it
  can identify one.
- **Native notifications**: sends macOS notifications for intervention events,
  task failures, and official Codex `Stop` events.
- **Development preview fallback**: the web preview can render mock data when it
  is opened outside the Tauri runtime.

## Platform Support

Harness Bar currently targets **macOS**. The app uses macOS menu bar behavior,
Tauri window APIs, and native UserNotifications integration.

## Requirements

- macOS
- Node.js 20 or newer
- Rust stable with Cargo
- OpenAI Codex CLI installed and signed in
- Tauri prerequisites for macOS development

## Installation

Clone the repository and install dependencies:

```bash
git clone https://github.com/<your-org>/harness-bar.git
cd harness-bar
make install
```

Run the app in development mode:

```bash
make dev
```

Build release `.app` and `.dmg` bundles:

```bash
make release
```

The release bundles are generated at:

```text
target/release/bundle/macos/Harness Bar.app
target/release/bundle/dmg/*.dmg
```

`make release` also ad-hoc signs and verifies the generated app bundle with the
stable bundle identifier `cn.atomage.harnessbar`, then creates the `.dmg` from
that signed app. This is required for macOS to attach notification permissions
to both direct release launches and DMG-installed copies consistently during
local release testing.

Open the release app:

```bash
make open-release
```

Open the generated dmg:

```bash
make open-dmg
```

## First Run Setup

For a DMG install, open `Harness Bar.app` from the mounted image or copy it to
Applications, then click the menu bar icon. If Codex hooks or notifications are
not ready, Harness Bar shows a **Set up Codex** action in the popover. That
single action:

1. Installs the bundled hook forwarder into `~/.codex/hooks`.
2. Merges Harness Bar handlers into `~/.codex/hooks.json` while preserving
   unrelated hooks.
3. Requests macOS notification permission for Harness Bar.

After setup, start a new Codex CLI session and run `/hooks` once to review and
trust the Harness Bar command hooks. Codex requires non-managed command hooks to
be reviewed before they run. If a hook changes, Codex may ask you to review it
again.

## Codex Hook Setup

Harness Bar receives Codex lifecycle events through a local HTTP endpoint:

```text
http://127.0.0.1:17382/hooks/codex
```

The app installs the hook forwarder from bundled assets during first-run setup.
For development or troubleshooting, you can also install the same hook files
from the repository:

```bash
scripts/install-codex-hooks.sh
```

This installs:

```text
~/.codex/hooks/harness-bar-codex-hook
~/.codex/hooks/enrich-codex-hook.py
~/.codex/hooks.json
```

The installer merges Harness Bar handlers into `~/.codex/hooks.json` and
preserves unrelated hooks.

You can also install into a custom Codex home:

```bash
scripts/install-codex-hooks.sh --codex-home /path/to/.codex
```

Preview the files that would be written:

```bash
scripts/install-codex-hooks.sh --dry-run
```

The Makefile target remains available for development workflows:

```bash
make install-codex-hooks
```

After installing hooks manually, start or restart Harness Bar, then start a new
Codex CLI session and run `/hooks` to review and trust the Harness Bar command
hooks.

### Hook Events Used

Harness Bar currently registers handlers for:

```text
SessionStart
UserPromptSubmit
PreToolUse
PostToolUse
PermissionRequest
Stop
```

`SessionStart` is used to identify a thread/session. Turn-scoped events such as
`UserPromptSubmit`, `PostToolUse`, `PermissionRequest`, and `Stop` are used as
activity updates. Codex does not currently expose a dedicated session-end hook,
so Harness Bar uses recent activity and a TTL to decide whether a session should
remain visible.

### Manual Hook Configuration

If you prefer to configure hooks manually, add command handlers like this to
`~/.codex/hooks.json`:

```json
{
  "hooks": {
    "SessionStart": [
      {
        "matcher": ".*",
        "hooks": [
          {
            "type": "command",
            "command": "/Users/you/.codex/hooks/harness-bar-codex-hook",
            "timeout": 5,
            "statusMessage": "Update Harness Bar"
          }
        ]
      }
    ],
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/Users/you/.codex/hooks/harness-bar-codex-hook",
            "timeout": 5,
            "statusMessage": "Update Harness Bar"
          }
        ]
      }
    ],
    "PostToolUse": [
      {
        "matcher": ".*",
        "hooks": [
          {
            "type": "command",
            "command": "/Users/you/.codex/hooks/harness-bar-codex-hook",
            "timeout": 5,
            "statusMessage": "Update Harness Bar"
          }
        ]
      }
    ],
    "PermissionRequest": [
      {
        "matcher": ".*",
        "hooks": [
          {
            "type": "command",
            "command": "/Users/you/.codex/hooks/harness-bar-codex-hook",
            "timeout": 5,
            "statusMessage": "Update Harness Bar"
          }
        ]
      }
    ],
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/Users/you/.codex/hooks/harness-bar-codex-hook",
            "timeout": 5,
            "statusMessage": "Update Harness Bar"
          }
        ]
      }
    ]
  }
}
```

The hook forwarder reads Codex's JSON payload from stdin, enriches it with
terminal metadata when possible, and posts it to Harness Bar. If Harness Bar is
not running, Codex continues normally and the forwarder writes diagnostics to:

```text
${TMPDIR:-/tmp}/harness-bar-codex-hook.log
```

## Usage Sources

Harness Bar normalizes usage from several sources:

1. official Codex account/app-server usage, when available;
2. Codex `/status` output or status snapshots;
3. local hook and session activity;
4. estimated usage when no higher-confidence data is available.

Session token totals are parsed from Codex transcript JSONL files through
`transcript_path` values supplied by hooks.

## Development

Run the frontend only:

```bash
make web-dev
```

Run the Tauri menu bar app:

```bash
make dev
```

Run the full test suite:

```bash
make test
```

Useful targeted commands:

```bash
make frontend-test
make rust-test
make typecheck
make test-codex-hooks
```

## Troubleshooting

### No sessions appear

- Confirm Harness Bar is running.
- Open the Harness Bar popover and run **Set up Codex** if it appears.
- For manual installs, confirm `scripts/install-codex-hooks.sh` or
  `make install-codex-hooks` has been run.
- Start a new Codex process after installing hooks.
- Run `/hooks` in Codex and trust the Harness Bar hooks.
- Check `${TMPDIR:-/tmp}/harness-bar-codex-hook.log`.

### Session opens Harness Bar instead of the terminal

- Exact terminal activation is currently supported for Ghostty.
- JetBrains and app-hosted terminals fall back to opening the host application
  when Harness Bar can identify it.
- For Trae or other VS Code-like integrated terminals, restart Codex after
  reinstalling hooks so the updated enrichment helper can capture host app
  metadata.

### No notifications appear

- Make sure the triggering event is notification-worthy. Current notification
  events are intervention events, task failures, and official Codex `Stop`
  events.
- Check macOS notification permissions for Harness Bar.
- Prefer testing notifications from the bundled `.app`; development runs may
  behave differently depending on how macOS sees the process bundle.
- If logs show `UNErrorDomain Code=1`, macOS rejected notification access for
  the current app identity. Rebuild with `make release`, quit old instances,
  and launch the newly signed bundle.

### Hook server unavailable

Harness Bar binds `127.0.0.1:17382` at startup. Only one development or release
instance should be running at a time.

## Privacy

Harness Bar stores Codex session metadata and hook payloads locally in the app's
data directory. Hook delivery happens over localhost. No Harness Bar server is
required.

## Status

Harness Bar is Codex-first today. The provider switcher already reserves space
for additional providers, but Claude, Gemini, and OpenRouter are not implemented
yet.
