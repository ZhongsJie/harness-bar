# Codex hooks reference

Retrieved: 2026-05-29

Primary sources:

- OpenAI Codex hooks docs: https://developers.openai.com/codex/hooks
- OpenAI Codex source, hook event list: https://raw.githubusercontent.com/openai/codex/main/codex-rs/hooks/src/lib.rs
- OpenAI Codex source, generated hook schemas: https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated
- OpenAI Codex config schema: https://raw.githubusercontent.com/openai/codex/main/codex-rs/core/config.schema.json

## What Codex runs

Codex hooks are lifecycle handlers. A handler is selected by event name and optional matcher, then Codex starts the configured command and writes a JSON payload to the command's stdin.

The current hook event names are:

- `PreToolUse`
- `PermissionRequest`
- `PostToolUse`
- `PreCompact`
- `PostCompact`
- `SessionStart`
- `UserPromptSubmit`
- `SubagentStart`
- `SubagentStop`
- `Stop`

`PreToolUse`, `PermissionRequest`, `PostToolUse`, `PreCompact`, `PostCompact`, `SessionStart`, `SubagentStart`, and `SubagentStop` have meaningful matcher fields. `UserPromptSubmit` and `Stop` can be configured as lifecycle events, but their matcher field is not used for dispatch.

## Configuration shape

The schema-backed inline configuration key is top-level `hooks` in `config.toml`. Each event key maps to an array of matcher groups. A matcher group has:

- `matcher`: optional string, generally a regex or matcher value for tool/session/compaction/subagent dispatch.
- `hooks`: array of handlers.

Command handlers support:

- `type = "command"`
- `command`: command string to run.
- `commandWindows`: optional Windows-specific command.
- `timeout`: optional integer timeout.
- `async`: optional boolean, default `false`.
- `statusMessage`: optional text shown while the hook runs.

Codex also has handler types `prompt` and `agent` in the config schema, but Harness Bar should use command hooks for local HTTP forwarding.

Example TOML for Harness Bar should include session, prompt, status/tool, permission, and stop events. If only `PermissionRequest` is enabled, notifications can work but usage/session analytics will remain empty.

Example TOML:

```toml
[hooks]

[[hooks.SessionStart]]
matcher = ".*"

[[hooks.SessionStart.hooks]]
type = "command"
command = "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook"
timeout = 5

[[hooks.UserPromptSubmit]]

[[hooks.UserPromptSubmit.hooks]]
type = "command"
command = "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook"
timeout = 5

[[hooks.PostToolUse]]
matcher = ".*"

[[hooks.PostToolUse.hooks]]
type = "command"
command = "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook"
timeout = 5

[[hooks.PermissionRequest]]
matcher = ".*"

[[hooks.PermissionRequest.hooks]]
type = "command"
command = "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook"
timeout = 5
statusMessage = "Notify Harness Bar"

[[hooks.Stop]]

[[hooks.Stop.hooks]]
type = "command"
command = "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook"
timeout = 5
```

Equivalent JSON shape, useful for plugin `hooks.json` style files:

```json
{
  "PermissionRequest": [
    {
      "matcher": ".*",
      "hooks": [
        {
          "type": "command",
          "command": "/Users/zhongsjie/.codex/hooks/harness-bar-codex-hook",
          "timeout": 5,
          "statusMessage": "Notify Harness Bar"
        }
      ]
    }
  ]
}
```

Hook trust and enablement are managed in Codex itself. In the TUI, use `/hooks` to inspect and toggle registered hooks. The CLI help also exposes `--dangerously-bypass-hook-trust` for automation, but that should not be used for normal interactive sessions.

Harness Bar installs an equivalent `~/.codex/hooks.json` configuration with:

```bash
make install-codex-hooks
```

The installer merges Harness Bar handlers into an existing `hooks.json` file and preserves unrelated user hooks.

## Common stdin fields

Most hook payloads include these fields:

- `session_id`
- `turn_id` for turn-scoped events
- `transcript_path`
- `cwd`
- `hook_event_name`
- `model`
- `permission_mode`
- optional `agent_id` and `agent_type` when the event occurs inside a subagent

Known `permission_mode` values from the schema:

- `default`
- `acceptEdits`
- `plan`
- `dontAsk`
- `bypassPermissions`

## Event payloads

`SessionStart`

Required fields: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `source`.

`source` is one of `startup`, `resume`, `clear`, `compact`.

`UserPromptSubmit`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `prompt`.

Optional fields: `agent_id`, `agent_type`.

`PreToolUse`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `tool_name`, `tool_input`, `tool_use_id`.

Optional fields: `agent_id`, `agent_type`.

`PermissionRequest`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `tool_name`, `tool_input`.

Optional fields: `agent_id`, `agent_type`.

This is the primary event for Harness Bar's "Codex needs human intervention" notification, because it runs before the normal approval UI.

`PostToolUse`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `tool_name`, `tool_input`, `tool_response`, `tool_use_id`.

Optional fields: `agent_id`, `agent_type`.

`PreCompact` and `PostCompact`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `trigger`.

Optional fields: `agent_id`, `agent_type`.

`trigger` is one of `manual`, `auto`.

`SubagentStart`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `agent_id`, `agent_type`.

`SubagentStop`

Required fields: `session_id`, `turn_id`, `transcript_path`, `agent_transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `stop_hook_active`, `agent_id`, `agent_type`, `last_assistant_message`.

`Stop`

Required fields: `session_id`, `turn_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`, `permission_mode`, `stop_hook_active`, `last_assistant_message`.

## Command output behavior

Hook commands can be passive: exit `0` and emit no stdout.

For control hooks, Codex also parses structured JSON on stdout. Important shapes:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PermissionRequest",
    "decision": {
      "behavior": "deny",
      "message": "Reason shown to Codex"
    }
  }
}
```

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "permissionDecision": "deny",
    "permissionDecisionReason": "Reason shown to Codex"
  }
}
```

For Harness Bar notifications, the adapter should normally be passive. It should forward the stdin JSON to Harness Bar and exit `0`, without denying or rewriting Codex behavior.

## Harness Bar integration notes

Current Harness Bar hook server accepts:

```json
{
  "event_id": "...",
  "event_type": "permission.waiting",
  "occurred_at": "2026-05-29T00:00:00Z",
  "session_id": "...",
  "task_id": "...",
  "reason": "..."
}
```

Official Codex hooks do not send this shape. They send `hook_event_name` payloads via stdin. The correct next step is an adapter script:

1. Read JSON from stdin.
2. Map `PermissionRequest` to local `event_type = "permission.waiting"`.
3. Map `UserPromptSubmit` to `task.started` if we want prompt/session tracking.
4. Map `PostToolUse` status output to `status.snapshot`.
5. Map `Stop` to `task.completed`. Codex fires it after a response, not when the CLI process exits.
6. Forward the mapped payload to `http://127.0.0.1:17382/hooks/codex`.
7. Exit `0` so Codex continues its normal approval flow.

Minimal shell sketch:

```bash
#!/usr/bin/env bash
set -euo pipefail

payload="$(cat)"
python3 /Users/zhongsjie/.codex/hooks/harness_bar_codex_adapter.py \
  --endpoint "http://127.0.0.1:17382/hooks/codex" \
  --payload "$payload"
```

The adapter should be implemented with a structured JSON parser. Avoid parsing the hook payload with grep/sed because `tool_input`, `tool_response`, and prompts can contain nested JSON and arbitrary text.
