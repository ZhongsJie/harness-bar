# Usage Refresh Design

## Goal

Refresh Codex usage when the menu bar popover opens and while it remains visible, without running `codex app-server` continuously in the background.

## Behavior

- Fetch the app summary once when the WebView mounts.
- Emit `harness-bar://popover-visibility` with a boolean payload whenever the native popover is shown or hidden.
- Fetch immediately when the frontend receives `true`.
- While visible, fetch every 60 seconds.
- Stop the timer when the frontend receives `false` or unmounts.
- Keep the last successful summary when a refresh fails.

## Boundaries

The Rust command remains responsible for querying Codex and building the summary. The React view owns the refresh lifecycle because it updates view state and can dispose timers reliably.

## Verification

Frontend tests cover immediate refresh on show, periodic refresh while visible, cancellation on hide, and preservation of the previous summary after a failed refresh.
