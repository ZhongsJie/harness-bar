# Session Window Activation Design

## Goal

Allow users to click a Harness Bar session row or a macOS system notification
and return to the application hosting the related Codex session.

The first release prioritizes:

- Exact Ghostty terminal focus when a reliable terminal locator is available.
- Quiet fallback to activating Ghostty when exact focus is unavailable.
- Quiet fallback to activating an already-running GoLand instance for Codex
  sessions launched from a GoLand integrated terminal.
- Reusing one activation service for session-row clicks and notification
  clicks.

The design must not wrap the `codex` executable, create terminal tabs, launch
new IDE windows, or open GoLand projects.

## Constraints

Official Codex hook payloads provide `session_id`, `turn_id`, `cwd`, and hook
event information, but they do not provide a terminal window, tab, or pane
identifier. Harness Bar must enrich the payload with non-sensitive host
environment information in its hook forwarding script.

Ghostty exact focus is best effort because the design intentionally avoids a
`codex` wrapper. If the user changes focus before a hook is delivered, the
captured Ghostty terminal may be incorrect. The implementation must prefer a
quiet host-app fallback over pretending to have an exact mapping.

GoLand integrated terminal tabs do not expose a stable public external locator
for this use case. GoLand support is therefore application-level activation
only.

## Architecture

Add a `session_activation` module with one public operation:

```text
activate_session(session_id)
```

Both frontend session-row clicks and macOS notification clicks call this
operation. The hook server remains responsible for ingestion and notification
dispatch; it does not implement host-specific activation logic.

The module owns:

- Host environment parsing.
- Session locator persistence updates.
- Session freshness checks.
- Host adapter selection.
- Ghostty exact focus and application-level fallback.
- GoLand application-level activation.
- Harness Bar fallback activation.

Host adapters implement a narrow interface:

```text
activate(locator) -> ActivationOutcome
```

The first adapters are:

- `GhosttyActivationAdapter`
- `GoLandActivationAdapter`
- `HarnessBarActivationAdapter`

Future adapters for iTerm2, WezTerm, Terminal.app, Trae, and tmux can implement
the same boundary without changing frontend or notification behavior.

## Data Model

Extend `codex_sessions` with:

```text
host_kind             TEXT  -- ghostty | goland | unknown
host_app_bundle_id    TEXT
terminal_id           TEXT
locator_captured_at   TEXT
```

`terminal_id` stores a Ghostty terminal identifier when exact focus capture
succeeds. The existing `terminal_hint` column remains for backward
compatibility but is not required by the new flow.

Expose host metadata in the session summary DTO only when needed by the UI.
The frontend needs an activation capability flag for hover and keyboard
behavior, but it must not receive internal AppleScript details.

## Hook Enrichment

Update `scripts/harness-bar-codex-hook` to parse stdin as structured JSON,
merge a `harness_bar_host` object, and forward the enriched payload:

```json
{
  "harness_bar_host": {
    "term_program": "...",
    "term_session_id": "...",
    "terminal_emulator": "...",
    "jetbrains_ide": "...",
    "tty": "..."
  }
}
```

Only the allowlisted non-sensitive fields are attached. The script must not
forward the complete environment, command history, shell history, tokens, or
unrelated process metadata. If enrichment fails, it forwards the original
payload unchanged so analytics remain available.

Host detection rules:

1. Recognize Ghostty from `TERM_PROGRAM=ghostty`.
2. Recognize GoLand from JetBrains integrated-terminal environment markers.
3. Otherwise save `unknown`.

## Ghostty Locator Capture

When a hook arrives for a Ghostty session:

1. If the stored `terminal_id` still resolves in Ghostty, retain it.
2. If no locator exists or the stored locator is stale, query Ghostty through
   AppleScript for the currently focused terminal id.
3. Save the captured terminal id and `locator_captured_at`.
4. If AppleScript access is denied or Ghostty cannot provide a locator, keep
   the session classified as Ghostty with no terminal id.

The implementation must not use `cwd` to infer a terminal because multiple
Codex sessions may run in the same directory.

## Session Row Interaction

Keep the existing session row visual structure. Do not replace the row with a
native HTML button.

The row becomes interactive with:

```tsx
<div
  className="sessionItem clickable"
  role="button"
  tabIndex={0}
  onClick={...}
  onKeyDown={...}
/>
```

Support mouse click, `Enter`, and `Space`. Add restrained hover and focus
states that preserve the compact menu-bar layout.

On activation:

1. Hide the Harness Bar popover immediately.
2. Invoke the Tauri command `activate_agent_session(session_id)`.
3. Let the Rust activation service choose exact focus or fallback behavior.

## Activation Decision Flow

The activation service uses this sequence:

1. Load the session by id.
2. Confirm that `latest_event_at` is within the existing 30-minute active
   session window.
3. If the session is missing or expired, activate Harness Bar only.
4. For Ghostty:
   - Resolve the saved terminal id.
   - If valid, activate Ghostty and focus the exact terminal.
   - If missing, stale, or denied by macOS automation permissions, activate
     Ghostty only.
5. For GoLand:
   - Activate an already-running GoLand instance by bundle id.
   - Do not launch GoLand, open a workspace, create a window, or switch
     projects.
   - If GoLand is not running, activate Harness Bar only.
6. For unknown hosts, activate Harness Bar only.

All fallback behavior is intentionally quiet. The first release does not show
additional error messages when exact focus is unavailable.

## Native Notification Clicks

Current notification delivery only shows title and body content. Add a macOS
notification bridge using `UNUserNotificationCenterDelegate`.

Every actionable notification carries:

```json
{
  "session_id": "...",
  "event_id": "...",
  "notification_kind": "intervention | completed | failed"
}
```

When a user clicks a notification body:

1. Read `session_id` from notification `userInfo`.
2. Call the same `activate_session(session_id)` operation used by session-row
   clicks.
3. If `session_id` is absent, the session no longer exists, or the session has
   expired, activate Harness Bar only.

Notification policy remains:

- `PermissionRequest` and input waiting events send intervention
  notifications.
- Official Codex `Stop` sends one completed-response notification.
- `task.failed` sends a failure notification.
- Regular `PostToolUse` events do not send completion notifications.

Keep macOS-specific notification delegate code isolated from the hook server.
Prefer a small Rust-native bridge; add minimal Objective-C or Swift glue only
if the Rust bindings cannot register the delegate cleanly.

## Permissions

Ghostty exact focus may trigger a macOS Automation permission prompt the first
time Harness Bar controls Ghostty. If the user denies permission, Harness Bar
must continue with application-level Ghostty activation.

The first release does not use Accessibility API permissions.

## Error Handling

- Hook enrichment failure: forward the original hook unchanged.
- Unknown host: persist `unknown`, activate Harness Bar on click.
- Ghostty terminal id missing or stale: activate Ghostty only.
- Ghostty AppleScript denied: activate Ghostty only.
- GoLand not running: activate Harness Bar only.
- Session missing or older than 30 minutes: activate Harness Bar only.
- Notification without session id: activate Harness Bar only.

No fallback path creates a terminal tab, starts an IDE, opens a project, or
changes a project window.

## Testing

Add automated coverage for:

1. Host detection from allowlisted hook environment fields.
2. Hook enrichment preserving the original payload while attaching only
   allowlisted environment fields.
3. SQLite migration and locator persistence.
4. Locator update behavior: preserve a valid Ghostty locator and recapture a
   stale locator.
5. Activation decisions for Ghostty exact focus, Ghostty fallback, GoLand
   activation, unknown host, missing session, and expired session.
6. Session rows remaining `div` elements while supporting click, `Enter`, and
   `Space`.
7. Popover hiding before frontend activation invocation.
8. Notification payloads including session id and click routing through the
   shared activation service.
9. Notification policy excluding ordinary `PostToolUse` completion events.

Perform macOS manual verification:

1. Start two Ghostty Codex sessions and trigger hooks in both terminals.
2. Click each Harness Bar session row and verify focus returns to the expected
   Ghostty terminal.
3. Click a completion notification and verify it focuses the related Ghostty
   terminal.
4. Launch Codex in a GoLand integrated terminal and verify clicking the row
   activates the existing GoLand instance without opening a project.
5. Close a Ghostty terminal, then click its historical notification and verify
   the fallback path does not create a new tab.

## Out of Scope

- Wrapping or replacing the `codex` executable.
- Accessibility API window traversal.
- Opening GoLand projects or creating IDE windows.
- Creating terminal tabs or panes.
- Precise GoLand integrated-terminal tab selection.
- Trae, iTerm2, WezTerm, Terminal.app, kitty, and tmux adapters.
- User-facing activation error notifications.
