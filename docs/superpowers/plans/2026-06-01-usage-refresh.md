# Usage Refresh Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Refresh Codex usage immediately when the menu bar popover opens and every 60 seconds while visible.

**Architecture:** Native menu bar lifecycle emits one boolean visibility event. React listens for that event, refreshes immediately on show, manages one interval while visible, and preserves the last successful summary when requests fail.

**Tech Stack:** Rust, Tauri 2, React, TypeScript, Vitest

---

### Task 1: Frontend Refresh Lifecycle

**Files:**
- Modify: `src/App.test.tsx`
- Modify: `src/App.tsx`

- [ ] Write failing tests for immediate refresh, 60-second polling, cancellation on hide, and failed-refresh state preservation.
- [ ] Run `npm run test` and confirm the new tests fail because the listener is absent.
- [ ] Add a visibility event listener and interval cleanup in `App.tsx`.
- [ ] Run `npm run test` and confirm all frontend tests pass.

### Task 2: Native Visibility Events

**Files:**
- Modify: `src-tauri/src/menubar.rs`

- [ ] Emit `harness-bar://popover-visibility` after every native show and hide path.
- [ ] Run `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`.
- [ ] Run `make test`.
- [ ] Run `npm run build`.
