# Agent Hook Architecture Design

Date: 2026-05-29

## Goal

Unify hook ingestion behind a provider-neutral agent event model so Harness Bar can ingest official Codex hooks now and add future agents without rewriting the HTTP server or notification path.

## Scope

This change covers backend hook ingestion only. It does not change the menu UI, notification delivery mechanics, usage chart rendering, or installer UX.

## Architecture

Introduce a new `agent_hooks` module with three responsibilities:

- Define `AgentHookEvent`, `AgentHookEventKind`, and provider ids.
- Adapt raw provider payloads into the unified event model.
- Convert unified events back to the existing Codex storage model while storage is still Codex-specific.

The HTTP server becomes provider-routed:

- `POST /hooks/:provider` is the canonical endpoint.
- `POST /hooks/codex` remains valid and uses the same code path.
- Unknown providers return `400 Bad Request` with a clear message.

The Codex adapter accepts both official Codex hook payloads and the legacy Harness Bar payload. Official payloads are identified by `hook_event_name`; legacy payloads are identified by `event_type`.

## Event Mapping

Official Codex events map into local event kinds as follows:

- `SessionStart` -> `session.started`
- `UserPromptSubmit` -> `task.started`
- `PermissionRequest` -> `permission.waiting`
- `PreToolUse` -> `task.started`
- `PostToolUse` -> `status.snapshot` when the payload is a `/status` result, otherwise `task.completed`
- `PreCompact` -> `compaction.started`
- `PostCompact` -> `compaction.completed`
- `Stop` -> `session.ended`
- `SubagentStart` -> `task.started`
- `SubagentStop` -> `task.completed`

Unsupported Codex hook events return a parse error instead of silently storing unknown data.

## Data Shape

`AgentHookEvent` carries provider-neutral fields:

- `provider_id`
- `event_id`
- `event_kind`
- `occurred_at`
- `session_id`
- `task_id`
- `workspace_path`
- `terminal_hint`
- `model`
- `reason`
- `payload`

For official Codex hooks, `occurred_at` is generated at ingest time because the official hook payload does not include a timestamp. The event id is derived deterministically from provider, event kind, session, turn/tool identifiers, and a canonicalized payload.

## Storage Compatibility

Storage remains backed by `codex_events` and `codex_sessions` for this iteration. The adapter path converts `AgentHookEvent` to `CodexHookEvent` before calling existing storage methods. This keeps UI summary behavior stable and limits database migration risk.

## Notification Behavior

Notifications continue to use existing `intervention_from_event` behavior. `PermissionRequest` payloads should produce a local `permission.waiting` event with a readable reason derived from `reason`, `message`, or `tool_name`.

## Testing

Add tests before implementation for:

- Official `PermissionRequest` payload ingests as `permission.waiting`.
- Official `UserPromptSubmit` maps to `task.started`.
- Official `Stop` maps to `session.ended`.
- Legacy `event_type` payload remains compatible.
- Unknown provider is rejected by the shared ingestion API.
