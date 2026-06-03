# Session Window Activation Implementation Plan

> **For Codex:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make active Codex sessions clickable, focus their best-known Ghostty or GoLand host, and route macOS notification clicks through the same activation service.

**Architecture:** Enrich official Codex hook payloads with a small allowlisted host object, persist a locator beside each session, and keep activation decisions in a Rust service with testable pure routing. Use Ghostty AppleScript for best-effort terminal capture/focus, app-only GoLand fallback, and an isolated Objective-C `UNUserNotificationCenter` bridge for clickable notifications.

**Tech Stack:** Rust, Tauri 2, SQLite/sqlx, React/TypeScript, macOS AppleScript, Objective-C `UserNotifications`.

---

### Task 1: Enrich Codex Hook Payloads

**Files:**
- Create: `scripts/enrich-codex-hook.py`
- Modify: `scripts/harness-bar-codex-hook`
- Create: `scripts/test-enrich-codex-hook.sh`
- Modify: `Makefile`

**Step 1: Write the failing script test**

Cover allowlisted environment forwarding, omission of absent keys, preservation of the official payload, and rejection of unrelated environment variables.

**Step 2: Run the test to verify it fails**

Run: `bash scripts/test-enrich-codex-hook.sh`

**Step 3: Implement the minimal enrichment helper**

Read JSON from stdin, attach `harness_bar_host`, write compact JSON to stdout, and leave malformed input as a non-zero failure so the forwarder can fall back to the original payload.

**Step 4: Update the hook forwarder**

Capture stdin once, pipe enriched JSON to curl when enrichment succeeds, and send the untouched payload when it does not.

**Step 5: Run the script tests**

Run: `bash scripts/test-enrich-codex-hook.sh && bash scripts/test-install-codex-hooks.sh`

### Task 2: Persist Session Host Locators

**Files:**
- Modify: `src-tauri/src/storage.rs`
- Modify: `src-tauri/src/agent_hooks.rs`
- Modify: `src-tauri/tests/codex_hook.rs`

**Step 1: Write failing storage tests**

Verify that a hook with `harness_bar_host.term_program=ghostty` persists `host_kind=ghostty`, preserves a terminal id when present, and migrates existing databases without losing sessions.

**Step 2: Run focused tests to verify failure**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook session_host`

**Step 3: Add the additive SQLite migration**

Add nullable `host_kind`, `host_app_bundle_id`, `terminal_id`, and `locator_captured_at` columns and expose them on `StoredCodexSession`.

**Step 4: Parse and persist allowlisted locator hints**

Store Ghostty, GoLand, or unknown host details during event application. Preserve an existing usable Ghostty terminal id when later hooks do not provide one.

**Step 5: Run focused tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook`

### Task 3: Add the Shared Activation Service

**Files:**
- Create: `src-tauri/src/session_activation.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/menubar.rs`
- Modify: `src-tauri/src/hook_server.rs`
- Modify: `src-tauri/src/storage.rs`
- Create: `src-tauri/tests/session_activation.rs`

**Step 1: Write failing routing tests**

Cover exact Ghostty terminal focus, Ghostty app fallback, running GoLand activation, non-running GoLand Harness Bar fallback, unknown host fallback, and session expiry after 30 minutes.

**Step 2: Run focused tests to verify failure**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test session_activation`

**Step 3: Implement pure activation routing**

Separate lookup/routing from platform side effects with a small activator trait. Keep the TTL and fallback policy explicit.

**Step 4: Implement the macOS activator**

Use `/usr/bin/osascript` for Ghostty terminal capture/focus and app activation. For GoLand, activate only when already running. Add no Accessibility API or terminal wrapper.

**Step 5: Capture missing Ghostty locators after hook ingestion**

Schedule best-effort locator refresh without delaying the HTTP hook response.

**Step 6: Add Tauri commands**

Expose `hide_popover` and `activate_agent_session`. Keep menubar visibility changes centralized in `menubar.rs`.

**Step 7: Run focused tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test session_activation`

### Task 4: Make Session Rows Interactive

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/styles.css`
- Modify: `src/App.test.tsx`

**Step 1: Write failing frontend tests**

Verify a live session row remains a `div` with `role=button`, supports mouse click plus Enter/Space, hides the popover first, and then invokes `activate_agent_session`.

**Step 2: Run focused tests to verify failure**

Run: `npm test -- --run src/App.test.tsx`

**Step 3: Implement row interaction**

Add the click handler, keyboard handling, focus styling, and a concise title tooltip without changing the row into a button.

**Step 4: Run focused tests**

Run: `npm test -- --run src/App.test.tsx`

### Task 5: Add Native macOS Notification Click Handling

**Files:**
- Create: `src-tauri/macos/HarnessNotifications.m`
- Create: `src-tauri/src/macos_notifications.rs`
- Modify: `src-tauri/build.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/hook_server.rs`
- Modify: `src-tauri/src/notifications.rs`
- Modify: `src-tauri/tests/codex_hook.rs`

**Step 1: Extend notification model tests**

Verify notification payloads include `session_id`, `event_id`, and notification kind for interventions, official Stop completion, and failures while ordinary tool events remain silent.

**Step 2: Run focused tests to verify failure**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook notification`

**Step 3: Add the Objective-C bridge**

Register a `UNUserNotificationCenterDelegate`, request notification permission, deliver notifications with `userInfo`, and call a Rust callback with the clicked session id.

**Step 4: Wire the Rust bridge**

Initialize it after storage setup, send native notifications from hook processing, and route callback activation through `session_activation`.

**Step 5: Run Rust tests and compile**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

### Task 6: Verify the Complete Feature

**Files:**
- Modify: `docs/reference/codex-hooks.md`

**Step 1: Document the host enrichment contract**

Record the Harness Bar extension payload, locator TTL behavior, and manual Ghostty/GoLand verification steps.

**Step 2: Run formatting and static checks**

Run: `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`
Run: `git diff --check`

**Step 3: Run full automated verification**

Run: `make test`
Run: `npm run build`
Run: `npm run tauri -- build`

**Step 4: Review the diff**

Run: `git status --short`
Run: `git diff --stat`

