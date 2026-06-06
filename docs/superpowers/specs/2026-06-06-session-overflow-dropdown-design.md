# Session Overflow Dropdown Design

## Context

Harness Bar currently shows active Codex sessions in the menu popover. The inline list is intentionally compact and should remain capped at three visible rows. Session row clicks already try to activate or open the corresponding terminal, and that behavior must remain unchanged.

When there are more than three live sessions, the additional sessions need to be discoverable without expanding the main popover height or disturbing the adaptive-height behavior.

## Goals

- Keep the main session list capped at three rows.
- Show an overflow affordance only when there are hidden sessions.
- Communicate the number of hidden sessions, not the total number of sessions.
- Show hidden sessions in a native-menu-like side panel.
- Preserve session row activation behavior everywhere.
- Sort sessions by latest activity while keeping waiting sessions prominent.
- Avoid continuous resizing or bottom-edge flashing.

## Non-Goals

- Do not replace row click behavior with expansion.
- Do not show all sessions inline in the main popover.
- Do not add a separate full-screen or navigation-style Sessions page.
- Do not add new terminal activation behavior beyond the existing row activation path.

## Data Model

Add `latestEventAt` to `SessionSummary`.

Backend source:
- `StoredCodexSession.latest_event_at`

Frontend type:
- `SessionSummary.latestEventAt: string`

The frontend sort order is:

1. Waiting sessions first.
2. Within each status group, `latestEventAt` descending.
3. Fallback to `startedAt` descending if `latestEventAt` is missing.

This uses the best available backend signal for “latest activation/activity” and keeps sessions needing attention visible.

## Session List Behavior

The frontend derives:

- `liveSessionSummaries`: active and waiting sessions after sorting.
- `visibleSessionSummaries`: first three live sessions.
- `overflowSessionSummaries`: all live sessions after the first three.
- `overflowCount`: `overflowSessionSummaries.length`.

Inline rendering:

- If there are no visible sessions, show `No active sessions`.
- If there are one to three live sessions, show those rows only.
- If there are more than three live sessions, still show only the first three rows.

Footer rendering:

- If `overflowCount > 0`, render a full-width hover target with text:
  - `Remaining 1  View >`
  - `Remaining 4  View >`
- The footer displays hidden count only.
- The entire footer row is interactive, not only the `View >` text.
- If `overflowCount === 0`, use the existing passive footer behavior or hide the footer if no useful summary remains.

## Overflow Panel Behavior

The side panel behaves like an attached native submenu.

Open behavior:

- Hovering the overflow footer row opens the side panel.
- The panel remains open while the pointer is over either the footer row or the side panel.
- The footer row is also focusable for keyboard users.
- Pressing Enter or Space on the footer toggles the panel.

Close behavior:

- Pointer leaves both the footer row and side panel.
- Escape is pressed.
- A session row is activated.
- A modal opens.
- The popover hides.

Panel content:

- No title.
- Shows only `overflowSessionSummaries`.
- Does not duplicate the first three sessions already visible in the main list.
- Rows use the same information order and density as the main session rows:
  - project name plus session id
  - compact token usage
  - active duration
  - status dot at the end
- Clicking a row tries to activate/open that session’s terminal.

Panel sizing:

- The side panel shows up to 10 rows without scrolling.
- If there are more than 10 overflow sessions, the panel scrolls.
- The side panel does not resize the main popover.
- Prefer placement on the right side of the popover.
- If there is not enough room on the right, flip to the left.

## Visual Style

- Use the same frosted-glass / NSMenu-like material as the main popover.
- Match session row height, typography, and spacing to the main session list.
- Use subtle hover states consistent with existing menu rows.
- Avoid panel title or explanatory text.
- Keep the panel visually attached to the session footer row, similar to a macOS submenu.

## Accessibility

- The footer overflow row uses `button` semantics or `role="button"` with `tabIndex=0`.
- The footer announces the hidden count, for example `View remaining 4 sessions`.
- Enter and Space toggle the panel.
- Escape closes the panel.
- Session rows in the panel retain keyboard activation behavior.

## Testing

Frontend tests:

- Shows only the first three live sessions in the inline list.
- Renders `Remaining 1 View >` when exactly one session is hidden.
- Hovering the full footer row opens the side panel.
- The side panel contains only overflow sessions.
- The side panel excludes the first three visible sessions.
- More than 10 overflow sessions applies the scrollable panel class.
- Clicking a session row in the panel calls `hide_popover` then `activate_agent_session`.
- Existing inline session activation behavior remains unchanged.

Backend tests:

- `SessionSummaryView` includes `latestEventAt`.
- App summary maps `StoredCodexSession.latest_event_at` into `latestEventAt`.

Regression tests:

- Existing refresh and adaptive height tests should keep counting `get_app_summary` independently from resize commands.
- The overflow panel should not trigger popover resizing on hover.

## Implementation Notes

- Keep expansion state in the frontend, for example `isSessionOverflowOpen`.
- Track hover state for footer and panel so the panel does not flicker between them.
- Close the panel before invoking session activation.
- Use a measured or CSS-positioned panel anchored to the session section/footer.
- Avoid `ResizeObserver` for the overflow panel; the panel should be overlayed and should not affect popover height.
