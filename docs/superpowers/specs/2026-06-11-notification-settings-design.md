# Notification Settings Design

Date: 2026-06-11

## Goal

Add an application-level notification switch in Settings. The switch must reflect both user preference and macOS notification permission:

- If notification permission is unavailable or denied, the switch must be off.
- If the user turns notifications off, they stay off until the user turns them on again.
- Notification delivery must respect the application switch before attempting to send system notifications.

## Current State

The Settings dialog currently shows a static Notifications row. It does not persist user preference or control delivery.

The Rust notification path can already ask the macOS native bridge to send notifications. The native bridge can query notification authorization and now distinguishes delivery failures such as non-app-bundle execution, missing permission, and unavailable settings.

## User Experience

Settings will show a Notifications toggle.

When the user turns the toggle off:

- Save `notifications_enabled = false`.
- Do not request macOS notification permission.
- Do not send future hook notifications.

When the user turns the toggle on:

- Ask the backend to enable notifications.
- The backend requests or verifies macOS notification permission.
- If permission is granted, save `notifications_enabled = true` and keep the toggle on.
- If permission is denied, unavailable, or cannot be requested, save `notifications_enabled = false` and return the toggle to off.
- Do not show additional explanatory text in the Settings dialog.

When Settings opens or the app starts:

- Load the saved preference.
- If the saved preference is `true` but the current macOS notification status is not usable, write the preference back to `false`.
- If the saved preference is `false`, keep it off even if system permission is available.

## Backend Design

Add a persisted application preference:

- Key: `notifications_enabled`
- Type: boolean
- Default: `false`

The storage implementation can use a compact key-value preference table or an equivalent storage migration that follows existing SQLite patterns. The preference must be available from both Tauri commands and hook handling code.

Add commands:

- `get_notification_preferences()`
  - Returns the persisted `enabled` value and current system notification status.
  - If `enabled` is true but system notification status is not usable, it writes `false` before returning.

- `set_notifications_enabled(enabled: bool)`
  - If `enabled` is false, writes `false` and returns off.
  - If `enabled` is true, requests or verifies system permission first.
  - On permission success, writes `true`.
  - On permission failure, writes `false`.

The native macOS notification bridge remains responsible for checking real system status. The Rust layer should expose a small helper that converts native status into a boolean "usable for delivery" result.

## Notification Delivery

Hook-triggered notifications must check the application preference before calling the macOS delivery path.

Delivery order:

1. Convert hook event into a system notification candidate.
2. Read `notifications_enabled`.
3. If disabled, log a skip and return without requesting permission.
4. If enabled, call the macOS notification delivery path.
5. If delivery reports permission failure or unavailable settings, write `notifications_enabled = false` so the Settings toggle is consistent the next time it is opened.

This keeps the sending path authoritative even if the permission changes while the app is running.

## Debug Endpoint

`POST /debug/notification` should default to respecting `notifications_enabled`, matching production behavior.

Add an optional JSON field:

```json
{ "force": true }
```

When `force` is true, the endpoint bypasses the application preference and directly exercises the macOS notification path. This keeps it useful for diagnosing system permission and app-bundle issues.

The endpoint should continue returning initial and final system status fields.

## Frontend Design

The existing Settings dialog remains compact. Replace the static Notifications row with a toggle control.

State model:

- Load notification preferences when Settings opens.
- Optimistically disable interaction while a toggle request is in flight.
- On success, render the backend-returned `enabled` value.
- On failure, render off.

No inline explanation text is shown when permission fails. The visible behavior is simply that the switch returns to off.

## Error Handling

Permission denied, not determined without successful authorization, unavailable notification settings, unsupported platform, and non-app-bundle execution all result in:

- `notifications_enabled = false`
- Settings toggle off
- No system notification sent unless the debug endpoint is called with `force: true`

The backend should log the specific cause for diagnostics.

## Testing

Rust tests:

- Default notification preference is off.
- Setting notifications off persists false without requesting permission.
- Enabling succeeds only when system notification status is usable.
- Enabling failure persists false.
- Hook notifications are skipped when the preference is false.
- Delivery permission failure writes the preference back to false.

Frontend tests:

- Settings opens with the toggle state returned by the backend.
- Turning the toggle off updates the UI to off.
- Turning the toggle on and receiving `enabled: false` returns the UI to off.

Manual validation:

- Run a release `.app`, preferably from `/Applications` or `~/Applications`.
- Use Settings to enable notifications and confirm macOS prompts if status is not determined.
- Use `/debug/notification` without `force` to verify the preference gate.
- Use `/debug/notification` with `force: true` to verify raw macOS delivery.
