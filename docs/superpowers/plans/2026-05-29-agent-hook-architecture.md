# Agent Hook Architecture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a provider-neutral hook ingestion layer that accepts official Codex hooks and leaves room for future agents.

**Architecture:** Add `agent_hooks` as the adapter boundary, keep existing Codex storage as the persistence backend, and route HTTP ingestion through `POST /hooks/:provider`. Codex remains the only implemented provider, but its parser accepts both official `hook_event_name` payloads and legacy `event_type` payloads.

**Tech Stack:** Rust, Tauri, Axum, Serde JSON, Chrono, SQLx, existing Cargo test suite.

---

### Task 1: Agent hook model and adapter tests

**Files:**
- Create: `src-tauri/src/agent_hooks.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tests/codex_hook.rs`

- [ ] **Step 1: Write failing tests**

Add tests covering official Codex `PermissionRequest`, `UserPromptSubmit`, and `Stop`, plus unknown provider rejection through a shared ingestion function.

- [ ] **Step 2: Verify red**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook`

Expected: compile failure or failing tests because `agent_hooks` and provider-routed ingestion do not exist yet.

- [ ] **Step 3: Implement model and Codex adapter**

Create `AgentHookEventKind`, `AgentHookEvent`, `parse_agent_hook_event`, and Codex mapping functions. Keep legacy `event_type` payload support by delegating to the existing Codex parser.

- [ ] **Step 4: Verify green**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook`

Expected: all `codex_hook` tests pass.

### Task 2: HTTP route integration

**Files:**
- Modify: `src-tauri/src/hook_server.rs`
- Modify: `src-tauri/tests/codex_hook.rs`

- [ ] **Step 1: Write failing route tests**

Add coverage for `ingest_provider_hook("codex", ...)` and `ingest_provider_hook("unknown", ...)`.

- [ ] **Step 2: Verify red**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook`

Expected: failing tests because route-level provider dispatch is not fully wired.

- [ ] **Step 3: Implement provider-routed ingestion**

Add `POST /hooks/:provider`, keep `POST /hooks/codex`, route all ingestion through `ingest_provider_hook`, and return clear bad-request errors.

- [ ] **Step 4: Verify green and regression suite**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test codex_hook`

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: all tests pass.

