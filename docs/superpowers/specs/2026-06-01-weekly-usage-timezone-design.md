# Weekly Usage And Local Reset Time Design

## Goal

Show Codex weekly quota usage and render quota reset times in the user's current system timezone.

## Data Flow

- Keep Codex RPC `primary` as the five-hour quota window.
- Expose Codex RPC `secondary` as `weeklyUsagePercent` and `weeklyResetAt`.
- Expose reset timestamps as ISO 8601 UTC strings. Do not format timezone-sensitive labels in Rust.
- Format ISO timestamps in the WebView with `Date.toLocaleString()` so display follows the current system timezone.

## UI

- Keep the existing five-hour usage ring.
- Render the five-hour reset time below the current window summary.
- Add a compact `Weekly usage N% · Resets ...` line below it.
- Keep the existing daily activity chart. It represents local session activity, not weekly quota consumption.

## Fallback

When RPC timestamps are unavailable, continue displaying the parsed `/status` reset label or the local-session fallback label.
