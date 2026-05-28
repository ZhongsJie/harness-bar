# Harness Bar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust + Tauri 2 macOS menu bar utility that tracks Codex usage, records individual sessions, and alerts when Codex requires user intervention.

**Architecture:** Tauri 2 hosts a macOS tray app with a React web UI. Rust owns provider adapters, Codex hook ingestion, CodexBar-informed usage probes, SQLite persistence, usage rollups, and notification state. The UI reads normalized view models through Tauri commands and renders the supplied menu bar design.

**Tech Stack:** Rust 2021, Tauri 2, React, TypeScript, Vite, SQLite via `sqlx`, Axum for local hook HTTP, `serde` for event models, Vitest for UI tests, Cargo tests for Rust behavior.

---

## File Structure

- `Cargo.toml`: Rust workspace root.
- `.gitignore`: ignore Rust, Node, Tauri, SQLite, and Superpowers runtime output.
- `package.json`: frontend scripts and dependency declarations.
- `index.html`: Vite app shell.
- `src/main.tsx`: React entrypoint.
- `src/App.tsx`: menu bar popover UI composition.
- `src/styles.css`: macOS visual tokens and responsive popover layout.
- `src/types.ts`: shared UI-facing TypeScript models.
- `src/mocks.ts`: deterministic UI data used before the Tauri bridge is connected.
- `src-tauri/Cargo.toml`: Tauri application crate.
- `src-tauri/tauri.conf.json`: Tauri app and bundle configuration.
- `src-tauri/src/main.rs`: app bootstrap, tray setup, state wiring, command registration.
- `src-tauri/src/lib.rs`: Rust module exports.
- `src-tauri/src/models.rs`: provider, session, event, usage, and intervention domain types.
- `src-tauri/src/providers/mod.rs`: provider trait and registry.
- `src-tauri/src/providers/codex.rs`: Codex adapter, hook parser, status parser, hook install config builder.
- `src-tauri/src/providers/codex_usage.rs`: Codex usage source discovery and probe planning inspired by CodexBar's Codex provider strategy.
- `src-tauri/src/storage.rs`: SQLite migrations and repository methods.
- `src-tauri/src/usage.rs`: usage source priority, session rollups, daily/weekly aggregates.
- `src-tauri/src/hook_server.rs`: local HTTP hook receiver and CLI payload ingestion.
- `src-tauri/src/notifications.rs`: notification state and action mapping.
- `src-tauri/src/commands.rs`: Tauri commands consumed by the web UI.
- `src-tauri/tests/codex_hook.rs`: hook parser and dedup tests.
- `src-tauri/tests/usage_rollup.rs`: rollup and data source priority tests.
- `src-tauri/tests/storage_repo.rs`: SQLite migration and repository tests.
- `src/App.test.tsx`: UI rendering tests.

## Task 1: Repository and Tauri Scaffold

**Files:**
- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `package.json`
- Create: `tsconfig.json`
- Create: `index.html`
- Create: `src/main.tsx`
- Create: `src/App.tsx`
- Create: `src/styles.css`
- Create: `src/types.ts`
- Create: `src/mocks.ts`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/icons/icon.png`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`

- [ ] **Step 1: Initialize git**

Run:

```bash
git init
git add docs/designs/ui/ui.png docs/superpowers/specs/2026-05-28-harness-bar-design.md docs/superpowers/plans/2026-05-28-harness-bar-implementation.md
git commit -m "docs: add harness bar design and implementation plan"
```

Expected: repository initializes and creates the first documentation commit.

- [ ] **Step 2: Create `.gitignore`**

Write:

```gitignore
/target/
/src-tauri/target/
/node_modules/
/dist/
/.tauri/
/.superpowers/
*.db
*.sqlite
*.log
.DS_Store
```

- [ ] **Step 3: Create Rust workspace `Cargo.toml`**

Write:

```toml
[workspace]
members = ["src-tauri"]
resolver = "2"
```

- [ ] **Step 4: Create frontend package manifest**

Write `package.json`:

```json
{
  "name": "harness-bar",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite --host 127.0.0.1",
    "tauri": "tauri",
    "test": "vitest run",
    "typecheck": "tsc --noEmit",
    "build": "tsc --noEmit && vite build"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.0.0",
    "lucide-react": "^0.468.0",
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@testing-library/jest-dom": "^6.6.3",
    "@testing-library/react": "^16.1.0",
    "@tauri-apps/cli": "^2.0.0",
    "@types/react": "^18.3.12",
    "@types/react-dom": "^18.3.1",
    "@vitejs/plugin-react": "^4.3.4",
    "typescript": "^5.6.3",
    "vite": "^5.4.11",
    "vitest": "^2.1.5"
  }
}
```

- [ ] **Step 5: Create Vite entry files**

Write `tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "ES2020",
    "useDefineForClassFields": true,
    "lib": ["DOM", "DOM.Iterable", "ES2020"],
    "allowJs": false,
    "skipLibCheck": true,
    "esModuleInterop": true,
    "allowSyntheticDefaultImports": true,
    "strict": true,
    "forceConsistentCasingInFileNames": true,
    "module": "ESNext",
    "moduleResolution": "Node",
    "resolveJsonModule": true,
    "isolatedModules": true,
    "noEmit": true,
    "jsx": "react-jsx"
  },
  "include": ["src"],
  "references": []
}
```

Write `index.html`:

```html
<div id="root"></div>
<script type="module" src="/src/main.tsx"></script>
```

Write `src/main.tsx`:

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
```

- [ ] **Step 6: Create initial UI types and mock data**

Write `src/types.ts`:

```ts
export type ProviderStatus = "active" | "waiting" | "degraded" | "disconnected";
export type UsageSource = "official" | "status" | "hook" | "estimated";

export interface ProviderSummary {
  id: string;
  name: string;
  status: ProviderStatus;
  usagePercent: number | null;
  usageSource: UsageSource;
  resetLabel: string;
  tasksThisWeek: number;
  activeSecondsThisWeek: number;
  interventionsThisWeek: number;
  averageTaskSeconds: number;
  planLabel: string;
  modelLabel: string;
  creditsLabel: string;
}

export interface DailyUsage {
  day: string;
  percent: number;
  source: UsageSource;
}

export interface ActivityItem {
  id: string;
  title: string;
  kind: "code" | "success" | "warning" | "review";
  occurredLabel: string;
}
```

Write `src/mocks.ts`:

```ts
import type { ActivityItem, DailyUsage, ProviderSummary } from "./types";

export const codexSummary: ProviderSummary = {
  id: "codex",
  name: "Codex",
  status: "active",
  usagePercent: 68,
  usageSource: "status",
  resetLabel: "Resets in 2d 14h",
  tasksThisWeek: 42,
  activeSecondsThisWeek: 66960,
  interventionsThisWeek: 7,
  averageTaskSeconds: 1560,
  planLabel: "ChatGPT Plus",
  modelLabel: "GPT-5.1-Codex",
  creditsLabel: "available",
};

export const weeklyUsage: DailyUsage[] = [
  { day: "Mon", percent: 52, source: "status" },
  { day: "Tue", percent: 74, source: "hook" },
  { day: "Wed", percent: 88, source: "status" },
  { day: "Thu", percent: 72, source: "status" },
  { day: "Fri", percent: 62, source: "hook" },
  { day: "Sat", percent: 33, source: "estimated" },
  { day: "Sun", percent: 16, source: "estimated" }
];

export const recentActivity: ActivityItem[] = [
  { id: "a1", title: "Refactor auth flow", kind: "code", occurredLabel: "10m ago" },
  { id: "a2", title: "Run tests", kind: "success", occurredLabel: "25m ago" },
  { id: "a3", title: "Waiting for permission", kind: "warning", occurredLabel: "1h ago" },
  { id: "a4", title: "Review PR", kind: "review", occurredLabel: "2h ago" }
];
```

- [ ] **Step 7: Create minimal React app**

Write `src/App.tsx`:

```tsx
import { AlertCircle, Bot, CheckCircle2, ChevronDown, Code2, FileText, Info, Plus } from "lucide-react";
import { codexSummary, recentActivity, weeklyUsage } from "./mocks";

function formatHours(seconds: number): string {
  return `${(seconds / 3600).toFixed(1)}h`;
}

function formatMinutes(seconds: number): string {
  return `${Math.round(seconds / 60)}m`;
}

export function App() {
  return (
    <main className="popover">
      <header className="header">
        <h1>Harness Bar</h1>
        <span className="statusBadge">Codex active</span>
      </header>

      <section className="providerRow">
        <button className="providerButton">
          <Bot size={20} />
          <span>{codexSummary.name}</span>
          <ChevronDown size={16} className="chevron" />
        </button>
        <button className="iconButton" aria-label="Add provider">
          <Plus size={20} />
        </button>
      </section>

      <section className="usageCard">
        <div>
          <h2>Agentic usage</h2>
          <p className="usageValue">{codexSummary.usagePercent}% <span>used</span></p>
          <p className="muted">{codexSummary.resetLabel}</p>
          <p className="note"><Info size={14} /> Codex counts toward ChatGPT agentic usage</p>
        </div>
        <div className="ring" style={{ "--percent": codexSummary.usagePercent ?? 0 } as React.CSSProperties}>
          <span>{codexSummary.usagePercent}%</span>
        </div>
      </section>

      <section className="chartCard">
        <h2>This week</h2>
        <div className="chart">
          {weeklyUsage.map((day) => (
            <div className="barSlot" key={day.day}>
              <div className={`bar ${day.source}`} style={{ height: `${day.percent}%` }} />
              <span>{day.day}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="metrics">
        <div><strong>{codexSummary.tasksThisWeek}</strong><span>tasks</span></div>
        <div><strong>{formatHours(codexSummary.activeSecondsThisWeek)}</strong><span>active</span></div>
        <div><strong>{codexSummary.interventionsThisWeek}</strong><span>interventions</span></div>
        <div><strong>{formatMinutes(codexSummary.averageTaskSeconds)}</strong><span>avg task</span></div>
      </section>

      <section className="activityCard">
        <div className="sectionTitle"><h2>Recent activity</h2><button>View all</button></div>
        {recentActivity.map((item) => (
          <div className="activityItem" key={item.id}>
            <span className={`activityIcon ${item.kind}`}>
              {item.kind === "code" && <Code2 size={15} />}
              {item.kind === "success" && <CheckCircle2 size={15} />}
              {item.kind === "warning" && <AlertCircle size={15} />}
              {item.kind === "review" && <FileText size={15} />}
            </span>
            <span>{item.title}</span>
            <em>{item.occurredLabel}</em>
          </div>
        ))}
      </section>

      <section className="footerCard">
        <div><span>Plan:</span><strong>{codexSummary.planLabel}</strong></div>
        <div><span>Model:</span><strong>{codexSummary.modelLabel}</strong></div>
        <div><span>Credits:</span><strong className="success">{codexSummary.creditsLabel}</strong></div>
      </section>
    </main>
  );
}
```

- [ ] **Step 8: Create initial CSS**

Write `src/styles.css`:

```css
:root {
  font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", sans-serif;
  color: #111827;
  background: #f5f5f7;
}

* { box-sizing: border-box; }
body { margin: 0; min-width: 420px; min-height: 620px; background: #f5f5f7; }
button { font: inherit; }

.popover {
  width: 420px;
  min-height: 620px;
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  background: #ffffff;
}

.header, .providerRow, .sectionTitle, .activityItem, .footerCard div {
  display: flex;
  align-items: center;
}

.header { justify-content: space-between; }
.header h1 { margin: 0; font-size: 17px; font-weight: 700; letter-spacing: 0; }
.statusBadge { color: #15803d; background: #eef9f0; border: 1px solid #b8e6c1; border-radius: 8px; padding: 6px 10px; font-size: 12px; }
.providerRow { gap: 12px; }
.providerButton, .iconButton, .usageCard, .chartCard, .activityCard, .footerCard, .infoCard {
  border: 1px solid #d8dce3;
  background: #ffffff;
  border-radius: 8px;
}
.providerButton { flex: 1; height: 44px; display: flex; align-items: center; gap: 10px; padding: 0 14px; font-size: 16px; }
.providerButton .chevron { margin-left: auto; color: #6b7280; }
.iconButton { width: 44px; height: 44px; display: grid; place-items: center; color: #4b5563; }
.usageCard { display: flex; justify-content: space-between; align-items: center; padding: 14px; }
h2 { margin: 0 0 8px; font-size: 15px; font-weight: 700; letter-spacing: 0; }
.usageValue { margin: 0; font-size: 34px; font-weight: 700; letter-spacing: 0; }
.usageValue span { font-size: 14px; font-weight: 400; color: #6b7280; }
.muted { margin: 4px 0 0; color: #6b7280; font-size: 13px; }
.note { margin: 14px 0 0; display: flex; align-items: center; gap: 8px; color: #6b7280; font-size: 12px; }
.ring { width: 92px; height: 92px; border-radius: 50%; display: grid; place-items: center; background: conic-gradient(#0a84ff calc(var(--percent) * 1%), #e5e7eb 0); }
.ring::before { content: ""; width: 68px; height: 68px; border-radius: 50%; background: #ffffff; position: absolute; }
.ring span { position: relative; font-size: 22px; font-weight: 700; }
.chartCard { padding: 14px; }
.chart { height: 138px; display: grid; grid-template-columns: repeat(7, 1fr); gap: 12px; align-items: end; border-bottom: 1px solid #e5e7eb; }
.barSlot { height: 116px; display: flex; flex-direction: column; align-items: center; justify-content: end; gap: 6px; font-size: 11px; color: #6b7280; }
.bar { width: 22px; min-height: 6px; border-radius: 4px 4px 0 0; background: #0a84ff; }
.bar.hook { background: #34c759; }
.bar.estimated { background: #ff9f0a; }
.metrics { display: grid; grid-template-columns: repeat(4, 1fr); border: 1px solid #d8dce3; border-radius: 8px; overflow: hidden; }
.metrics div { padding: 10px 8px; text-align: center; border-left: 1px solid #e5e7eb; }
.metrics div:first-child { border-left: 0; }
.metrics strong { display: block; font-size: 22px; font-weight: 600; }
.metrics span { font-size: 12px; color: #6b7280; }
.activityCard { padding: 10px 14px; }
.sectionTitle { justify-content: space-between; }
.sectionTitle button { border: 0; background: transparent; color: #0a84ff; font-size: 12px; }
.activityItem { min-height: 36px; gap: 10px; border-top: 1px solid #eef0f3; font-size: 13px; }
.activityItem:first-of-type { border-top: 0; }
.activityItem em { margin-left: auto; color: #6b7280; font-style: normal; font-size: 12px; }
.activityIcon { width: 24px; height: 24px; border-radius: 6px; display: grid; place-items: center; color: white; }
.activityIcon.code { background: #0a84ff; }
.activityIcon.success { background: #34c759; }
.activityIcon.warning { background: #ff9f0a; }
.activityIcon.review { background: #8b949e; }
.footerCard { padding: 10px 14px; font-size: 12px; gap: 4px; display: flex; flex-direction: column; }
.footerCard div { gap: 8px; }
.footerCard span { width: 52px; color: #6b7280; }
.footerCard strong { font-weight: 500; }
.success { color: #15803d; }
```

- [ ] **Step 9: Create Tauri Rust manifest**

Write `src-tauri/Cargo.toml`:

```toml
[package]
name = "harness-bar"
version = "0.1.0"
edition = "2021"
build = "build.rs"

[lib]
name = "harness_bar"
path = "src/lib.rs"

[[bin]]
name = "harness-bar"
path = "src/main.rs"
test = false

[dependencies]
anyhow = "1"
axum = "0.7"
chrono = { version = "0.4", features = ["serde"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sha2 = "0.10"
sqlx = { version = "0.8", features = ["runtime-tokio", "sqlite", "chrono", "json"] }
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-notification = "2"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "sync"] }
uuid = { version = "1", features = ["serde", "v4"] }

[dev-dependencies]
tempfile = "3"

[build-dependencies]
tauri-build = { version = "2", features = [] }
```

- [ ] **Step 10: Create Tauri config and app stubs**

Write `src-tauri/build.rs`:

```rust
fn main() {
    tauri_build::build();
}
```

Create a temporary RGBA app icon at `src-tauri/icons/icon.png`. It can be a minimal placeholder during scaffold work, but it must be a valid RGBA PNG because `tauri::generate_context!()` reads the default icon path during Cargo builds. Replace it with a proper product icon in a later packaging task.

Write `src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Harness Bar",
  "version": "0.1.0",
  "identifier": "cn.atomage.harnessbar",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://127.0.0.1:5173",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "Harness Bar",
        "width": 420,
        "height": 620,
        "resizable": false,
        "visible": false
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": ["app"]
  }
}
```

Write `src-tauri/src/lib.rs`:

```rust
```

Write `src-tauri/src/main.rs`:

```rust
#[cfg(not(test))]
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}

#[cfg(test)]
fn main() {}
```

- [ ] **Step 11: Verify scaffold builds as far as dependency availability allows**

Run:

```bash
npm install
npm run build
cargo test --workspace
```

Expected: dependencies install, frontend build succeeds, and Rust tests report zero tests passing.

- [ ] **Step 12: Commit scaffold**

Run:

```bash
git add .gitignore Cargo.toml package.json tsconfig.json index.html src src-tauri
git commit -m "feat: scaffold tauri harness bar app"
```

Expected: scaffold commit is created.

## Task 2: Domain Models and Codex Hook Parser

**Files:**
- Create: `src-tauri/src/models.rs`
- Create: `src-tauri/src/providers/mod.rs`
- Create: `src-tauri/src/providers/codex.rs`
- Create: `src-tauri/tests/codex_hook.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write failing hook parser tests**

Write `src-tauri/tests/codex_hook.rs`:

```rust
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::models::CodexHookEventType;

#[test]
fn parses_permission_waiting_hook() {
    let raw = serde_json::json!({
        "event_id": "evt-1",
        "event_type": "permission.waiting",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1",
        "workspace_path": "/tmp/project",
        "terminal_hint": "iTerm2",
        "model": "gpt-5.1-codex",
        "reason": "Terminal task is waiting for permission"
    });

    let event = parse_codex_hook_event(&raw).expect("event parses");

    assert_eq!(event.event_id, "evt-1");
    assert_eq!(event.event_type, CodexHookEventType::PermissionWaiting);
    assert_eq!(event.session_id.as_deref(), Some("session-1"));
    assert_eq!(event.task_id.as_deref(), Some("task-1"));
    assert_eq!(event.workspace_path.as_deref().unwrap().to_string_lossy(), "/tmp/project");
    assert_eq!(event.model.as_deref(), Some("gpt-5.1-codex"));
}

#[test]
fn derives_stable_event_id_when_missing() {
    let raw = serde_json::json!({
        "event_type": "task.completed",
        "occurred_at": "2026-05-28T09:00:03Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });

    let first = parse_codex_hook_event(&raw).expect("first parses");
    let second = parse_codex_hook_event(&raw).expect("second parses");

    assert_eq!(first.event_id, second.event_id);
    assert_eq!(first.event_type, CodexHookEventType::TaskCompleted);
}

#[test]
fn rejects_unrecognized_event_type() {
    let raw = serde_json::json!({
        "event_type": "permission.maybe",
        "occurred_at": "2026-05-28T09:00:00Z"
    });

    let err = parse_codex_hook_event(&raw).expect_err("unknown event is rejected");

    assert!(err.to_string().contains("unsupported Codex hook event type"));
}
```

- [ ] **Step 2: Run parser tests and verify failure**

Run:

```bash
cargo test --test codex_hook
```

Expected: FAIL because `models` and `providers::codex` are not implemented.

- [ ] **Step 3: Implement domain models**

Write `src-tauri/src/models.rs`:

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Active,
    Waiting,
    Degraded,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    Official,
    Status,
    Hook,
    Estimated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodexHookEventType {
    #[serde(rename = "session.started")]
    SessionStarted,
    #[serde(rename = "session.ended")]
    SessionEnded,
    #[serde(rename = "task.started")]
    TaskStarted,
    #[serde(rename = "task.completed")]
    TaskCompleted,
    #[serde(rename = "task.failed")]
    TaskFailed,
    #[serde(rename = "permission.waiting")]
    PermissionWaiting,
    #[serde(rename = "input.waiting")]
    InputWaiting,
    #[serde(rename = "status.snapshot")]
    StatusSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodexHookEvent {
    pub event_id: String,
    pub event_type: CodexHookEventType,
    pub occurred_at: DateTime<Utc>,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub workspace_path: Option<PathBuf>,
    pub terminal_hint: Option<String>,
    pub model: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSnapshot {
    pub snapshot_id: String,
    pub provider_id: String,
    pub session_id: Option<String>,
    pub source: UsageSource,
    pub captured_at: DateTime<Utc>,
    pub plan: Option<String>,
    pub model: Option<String>,
    pub usage_percent: Option<f64>,
    pub limit_label: Option<String>,
    pub reset_at: Option<DateTime<Utc>>,
    pub raw_text: Option<String>,
    pub raw_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionStatus {
    Waiting,
    Opened,
    Allowed,
    Dismissed,
    Resolved,
}
```

- [ ] **Step 4: Implement provider module and Codex parser**

Write `src-tauri/src/providers/mod.rs`:

```rust
pub mod codex;

use crate::models::ProviderStatus;

pub trait ProviderAdapter {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn health(&self) -> ProviderStatus;
}
```

Write `src-tauri/src/providers/codex.rs`:

```rust
use crate::models::{CodexHookEvent, CodexHookEventType, ProviderStatus};
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub struct CodexProvider;

impl super::ProviderAdapter for CodexProvider {
    fn id(&self) -> &'static str { "codex" }
    fn name(&self) -> &'static str { "Codex" }
    fn health(&self) -> ProviderStatus { ProviderStatus::Active }
}

pub fn parse_codex_hook_event(raw: &Value) -> Result<CodexHookEvent> {
    let event_type_text = raw
        .get("event_type")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Codex hook payload is missing event_type"))?;

    let event_type = match event_type_text {
        "session.started" => CodexHookEventType::SessionStarted,
        "session.ended" => CodexHookEventType::SessionEnded,
        "task.started" => CodexHookEventType::TaskStarted,
        "task.completed" => CodexHookEventType::TaskCompleted,
        "task.failed" => CodexHookEventType::TaskFailed,
        "permission.waiting" => CodexHookEventType::PermissionWaiting,
        "input.waiting" => CodexHookEventType::InputWaiting,
        "status.snapshot" => CodexHookEventType::StatusSnapshot,
        other => return Err(anyhow!("unsupported Codex hook event type: {other}")),
    };

    let occurred_at = raw
        .get("occurred_at")
        .and_then(Value::as_str)
        .map(DateTime::parse_from_rfc3339)
        .transpose()
        .context("occurred_at must be RFC3339 when present")?
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);

    let session_id = string_field(raw, "session_id");
    let task_id = string_field(raw, "task_id");
    let event_id = string_field(raw, "event_id")
        .unwrap_or_else(|| derive_event_id(event_type_text, occurred_at, session_id.as_deref(), task_id.as_deref(), raw));

    Ok(CodexHookEvent {
        event_id,
        event_type,
        occurred_at,
        session_id,
        task_id,
        workspace_path: string_field(raw, "workspace_path").map(PathBuf::from),
        terminal_hint: string_field(raw, "terminal_hint"),
        model: string_field(raw, "model"),
        payload: raw.clone(),
    })
}

fn string_field(raw: &Value, key: &str) -> Option<String> {
    raw.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(ToOwned::to_owned)
}

fn derive_event_id(event_type: &str, occurred_at: DateTime<Utc>, session_id: Option<&str>, task_id: Option<&str>, raw: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(event_type.as_bytes());
    hasher.update(occurred_at.timestamp().to_string().as_bytes());
    hasher.update(session_id.unwrap_or_default().as_bytes());
    hasher.update(task_id.unwrap_or_default().as_bytes());
    hasher.update(raw.to_string().as_bytes());
    format!("codex-{:x}", hasher.finalize())
}
```

- [ ] **Step 5: Run parser tests and verify pass**

Run:

```bash
cargo test --test codex_hook
```

Expected: PASS with 3 tests.

- [ ] **Step 6: Commit domain parser**

Run:

```bash
git add src-tauri/src/models.rs src-tauri/src/providers src-tauri/tests/codex_hook.rs
git commit -m "feat: add codex hook domain parser"
```

Expected: domain parser commit is created.

## Task 3: SQLite Storage Repository

**Files:**
- Create: `src-tauri/src/storage.rs`
- Create: `src-tauri/tests/storage_repo.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Write failing storage tests**

Write `src-tauri/tests/storage_repo.rs`:

```rust
use harness_bar::models::{CodexHookEventType};
use harness_bar::providers::codex::parse_codex_hook_event;
use harness_bar::storage::Storage;

#[tokio::test]
async fn stores_codex_events_once_by_event_id() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-1",
        "event_type": "task.started",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    storage.record_codex_event(&event).await.expect("first insert succeeds");
    storage.record_codex_event(&event).await.expect("duplicate insert succeeds");

    let events = storage.list_codex_events("codex", 10).await.expect("events load");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_id, "evt-1");
    assert_eq!(events[0].event_type, CodexHookEventType::TaskStarted);
}

#[tokio::test]
async fn creates_session_from_session_started_event() {
    let storage = Storage::in_memory().await.expect("storage opens");
    let raw = serde_json::json!({
        "event_id": "evt-session",
        "event_type": "session.started",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "workspace_path": "/tmp/project",
        "terminal_hint": "Terminal",
        "model": "gpt-5.1-codex"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    storage.record_codex_event(&event).await.expect("event inserts");

    let session = storage.get_codex_session("session-1").await.expect("query succeeds").expect("session exists");
    assert_eq!(session.session_id, "session-1");
    assert_eq!(session.workspace_path.as_deref(), Some("/tmp/project"));
    assert_eq!(session.model.as_deref(), Some("gpt-5.1-codex"));
}
```

- [ ] **Step 2: Run storage tests and verify failure**

Run:

```bash
cargo test --test storage_repo
```

Expected: FAIL because `Storage` is not implemented.

- [ ] **Step 3: Implement SQLite storage**

Write `src-tauri/src/storage.rs`:

```rust
use crate::models::{CodexHookEvent, CodexHookEventType};
use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};

#[derive(Clone)]
pub struct Storage {
    pool: SqlitePool,
}

#[derive(Debug, Clone)]
pub struct StoredCodexSession {
    pub session_id: String,
    pub workspace_path: Option<String>,
    pub terminal_hint: Option<String>,
    pub model: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub task_count: i64,
    pub intervention_count: i64,
}

#[derive(Debug, Clone)]
pub struct StoredCodexEvent {
    pub event_id: String,
    pub event_type: CodexHookEventType,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

impl Storage {
    pub async fn in_memory() -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        let storage = Self { pool };
        storage.migrate().await?;
        Ok(storage)
    }

    pub async fn open(path: &str) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(path)
            .await?;
        let storage = Self { pool };
        storage.migrate().await?;
        Ok(storage)
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS providers (
                provider_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS codex_sessions (
                session_id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT,
                workspace_path TEXT,
                terminal_hint TEXT,
                model TEXT,
                status TEXT NOT NULL,
                active_duration_seconds INTEGER NOT NULL DEFAULT 0,
                task_count INTEGER NOT NULL DEFAULT 0,
                intervention_count INTEGER NOT NULL DEFAULT 0,
                latest_status_snapshot_id TEXT
            );
            CREATE TABLE IF NOT EXISTS codex_events (
                event_id TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                occurred_at TEXT NOT NULL,
                session_id TEXT,
                task_id TEXT,
                payload TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_codex_events_provider_time ON codex_events(provider_id, occurred_at);
            CREATE INDEX IF NOT EXISTS idx_codex_events_session ON codex_events(session_id);
            "#
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn record_codex_event(&self, event: &CodexHookEvent) -> Result<()> {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO codex_events
            (event_id, provider_id, event_type, occurred_at, session_id, task_id, payload)
            VALUES (?, 'codex', ?, ?, ?, ?, ?)
            "#
        )
        .bind(&event.event_id)
        .bind(event_type_to_text(&event.event_type))
        .bind(event.occurred_at.to_rfc3339())
        .bind(&event.session_id)
        .bind(&event.task_id)
        .bind(event.payload.to_string())
        .execute(&self.pool)
        .await?;

        self.apply_event_to_session(event).await?;
        Ok(())
    }

    async fn apply_event_to_session(&self, event: &CodexHookEvent) -> Result<()> {
        let Some(session_id) = &event.session_id else {
            return Ok(());
        };

        if event.event_type == CodexHookEventType::SessionStarted {
            sqlx::query(
                r#"
                INSERT OR IGNORE INTO codex_sessions
                (session_id, provider_id, started_at, workspace_path, terminal_hint, model, status)
                VALUES (?, 'codex', ?, ?, ?, ?, 'active')
                "#
            )
            .bind(session_id)
            .bind(event.occurred_at.to_rfc3339())
            .bind(event.workspace_path.as_ref().map(|p| p.to_string_lossy().to_string()))
            .bind(&event.terminal_hint)
            .bind(&event.model)
            .execute(&self.pool)
            .await?;
        }

        if event.event_type == CodexHookEventType::TaskStarted {
            sqlx::query("UPDATE codex_sessions SET task_count = task_count + 1 WHERE session_id = ?")
                .bind(session_id)
                .execute(&self.pool)
                .await?;
        }

        if matches!(event.event_type, CodexHookEventType::PermissionWaiting | CodexHookEventType::InputWaiting) {
            sqlx::query("UPDATE codex_sessions SET intervention_count = intervention_count + 1, status = 'waiting' WHERE session_id = ?")
                .bind(session_id)
                .execute(&self.pool)
                .await?;
        }

        if event.event_type == CodexHookEventType::SessionEnded {
            sqlx::query("UPDATE codex_sessions SET ended_at = ?, status = 'ended' WHERE session_id = ?")
                .bind(event.occurred_at.to_rfc3339())
                .bind(session_id)
                .execute(&self.pool)
                .await?;
        }

        Ok(())
    }

    pub async fn get_codex_session(&self, session_id: &str) -> Result<Option<StoredCodexSession>> {
        let row = sqlx::query(
            r#"
            SELECT session_id, workspace_path, terminal_hint, model, started_at, ended_at, task_count, intervention_count
            FROM codex_sessions WHERE session_id = ?
            "#
        )
        .bind(session_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(row_to_session).transpose()
    }

    pub async fn list_codex_events(&self, provider_id: &str, limit: i64) -> Result<Vec<StoredCodexEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_id, event_type, session_id, task_id, occurred_at
            FROM codex_events
            WHERE provider_id = ?
            ORDER BY occurred_at DESC
            LIMIT ?
            "#
        )
        .bind(provider_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_event).collect()
    }
}

fn row_to_session(row: sqlx::sqlite::SqliteRow) -> Result<StoredCodexSession> {
    Ok(StoredCodexSession {
        session_id: row.try_get("session_id")?,
        workspace_path: row.try_get("workspace_path")?,
        terminal_hint: row.try_get("terminal_hint")?,
        model: row.try_get("model")?,
        started_at: DateTime::parse_from_rfc3339(row.try_get::<String, _>("started_at")?.as_str())?.with_timezone(&Utc),
        ended_at: row.try_get::<Option<String>, _>("ended_at")?
            .map(|value| DateTime::parse_from_rfc3339(&value).map(|dt| dt.with_timezone(&Utc)))
            .transpose()?,
        task_count: row.try_get("task_count")?,
        intervention_count: row.try_get("intervention_count")?,
    })
}

fn row_to_event(row: sqlx::sqlite::SqliteRow) -> Result<StoredCodexEvent> {
    Ok(StoredCodexEvent {
        event_id: row.try_get("event_id")?,
        event_type: event_type_from_text(row.try_get::<String, _>("event_type")?.as_str())?,
        session_id: row.try_get("session_id")?,
        task_id: row.try_get("task_id")?,
        occurred_at: DateTime::parse_from_rfc3339(row.try_get::<String, _>("occurred_at")?.as_str())?.with_timezone(&Utc),
    })
}

fn event_type_to_text(event_type: &CodexHookEventType) -> &'static str {
    match event_type {
        CodexHookEventType::SessionStarted => "session.started",
        CodexHookEventType::SessionEnded => "session.ended",
        CodexHookEventType::TaskStarted => "task.started",
        CodexHookEventType::TaskCompleted => "task.completed",
        CodexHookEventType::TaskFailed => "task.failed",
        CodexHookEventType::PermissionWaiting => "permission.waiting",
        CodexHookEventType::InputWaiting => "input.waiting",
        CodexHookEventType::StatusSnapshot => "status.snapshot",
    }
}

fn event_type_from_text(value: &str) -> Result<CodexHookEventType> {
    Ok(match value {
        "session.started" => CodexHookEventType::SessionStarted,
        "session.ended" => CodexHookEventType::SessionEnded,
        "task.started" => CodexHookEventType::TaskStarted,
        "task.completed" => CodexHookEventType::TaskCompleted,
        "task.failed" => CodexHookEventType::TaskFailed,
        "permission.waiting" => CodexHookEventType::PermissionWaiting,
        "input.waiting" => CodexHookEventType::InputWaiting,
        "status.snapshot" => CodexHookEventType::StatusSnapshot,
        other => anyhow::bail!("unsupported stored Codex event type: {other}"),
    })
}
```

- [ ] **Step 4: Run storage tests and verify pass**

Run:

```bash
cargo test --test storage_repo
```

Expected: PASS with 2 tests.

- [ ] **Step 5: Commit storage repository**

Run:

```bash
git add src-tauri/src/storage.rs src-tauri/tests/storage_repo.rs
git commit -m "feat: persist codex sessions and events"
```

Expected: storage commit is created.

## Task 4: CodexBar-Informed Usage Sources and Rollups

**Files:**
- Create: `src-tauri/src/usage.rs`
- Create: `src-tauri/src/providers/codex_usage.rs`
- Create: `src-tauri/tests/usage_rollup.rs`
- Modify: `src-tauri/src/providers/codex.rs`
- Modify: `src-tauri/src/providers/mod.rs`
- Modify: `src-tauri/src/models.rs`

- [ ] **Step 1: Write failing usage tests**

Write `src-tauri/tests/usage_rollup.rs`:

```rust
use harness_bar::models::UsageSource;
use harness_bar::providers::codex::parse_codex_status_snapshot;
use harness_bar::providers::codex_usage::{
    codex_cli_rpc_plan, codex_usage_source_order, discover_codex_auth_path,
    discover_codex_session_dirs, CodexUsageSource,
};
use harness_bar::usage::{choose_usage_snapshot, UsageCandidate};
use std::path::PathBuf;

#[test]
fn official_usage_wins_over_status_and_estimated() {
    let candidates = vec![
        UsageCandidate { source: UsageSource::Estimated, usage_percent: Some(55.0) },
        UsageCandidate { source: UsageSource::Status, usage_percent: Some(68.0) },
        UsageCandidate { source: UsageSource::Official, usage_percent: Some(72.0) },
    ];

    let chosen = choose_usage_snapshot(candidates).expect("candidate exists");

    assert_eq!(chosen.source, UsageSource::Official);
    assert_eq!(chosen.usage_percent, Some(72.0));
}

#[test]
fn status_usage_wins_when_official_is_absent() {
    let candidates = vec![
        UsageCandidate { source: UsageSource::Estimated, usage_percent: Some(40.0) },
        UsageCandidate { source: UsageSource::Status, usage_percent: Some(68.0) },
    ];

    let chosen = choose_usage_snapshot(candidates).expect("candidate exists");

    assert_eq!(chosen.source, UsageSource::Status);
}

#[test]
fn parses_status_snapshot_text() {
    let snapshot = parse_codex_status_snapshot(
        "Plan: ChatGPT Plus\nModel: GPT-5.1-Codex\nAgentic usage: 68% used\nResets in 2d 14h\nCredits: available"
    );

    assert_eq!(snapshot.plan.as_deref(), Some("ChatGPT Plus"));
    assert_eq!(snapshot.model.as_deref(), Some("GPT-5.1-Codex"));
    assert_eq!(snapshot.usage_percent, Some(68.0));
    assert_eq!(snapshot.limit_label.as_deref(), Some("available"));
}

#[test]
fn codex_usage_source_order_matches_codexbar_informed_ladder() {
    assert_eq!(
        codex_usage_source_order(),
        vec![
            CodexUsageSource::OAuthApi,
            CodexUsageSource::CliRpc,
            CodexUsageSource::WebDashboard,
            CodexUsageSource::StatusSnapshot,
            CodexUsageSource::LocalLogScan,
            CodexUsageSource::HookLedger,
        ]
    );
}

#[test]
fn discovers_codex_auth_path_from_codex_home_first() {
    let path = discover_codex_auth_path(Some(PathBuf::from("/tmp/codex-home")), PathBuf::from("/Users/example"));

    assert_eq!(path, PathBuf::from("/tmp/codex-home/auth.json"));
}

#[test]
fn discovers_known_codex_session_dirs() {
    let dirs = discover_codex_session_dirs(Some(PathBuf::from("/tmp/codex-home")), PathBuf::from("/Users/example"));

    assert_eq!(
        dirs,
        vec![
            PathBuf::from("/tmp/codex-home/sessions"),
            PathBuf::from("/tmp/codex-home/archived_sessions"),
            PathBuf::from("/Users/example/.codex/sessions"),
            PathBuf::from("/Users/example/.codex/archived_sessions"),
        ]
    );
}

#[test]
fn codex_cli_rpc_plan_uses_app_server_with_timeouts() {
    let plan = codex_cli_rpc_plan();

    assert_eq!(plan.executable, "codex");
    assert_eq!(plan.args, vec!["app-server"]);
    assert_eq!(plan.startup_timeout_ms, 4_000);
    assert_eq!(plan.request_timeout_ms, 3_000);
}
```

- [ ] **Step 2: Run usage tests and verify failure**

Run:

```bash
cargo test --test usage_rollup
```

Expected: FAIL because usage chooser, status parser, and Codex usage source discovery are not implemented.

- [ ] **Step 3: Implement usage priority**

Write `src-tauri/src/usage.rs`:

```rust
use crate::models::UsageSource;

#[derive(Debug, Clone, PartialEq)]
pub struct UsageCandidate {
    pub source: UsageSource,
    pub usage_percent: Option<f64>,
}

pub fn choose_usage_snapshot(candidates: Vec<UsageCandidate>) -> Option<UsageCandidate> {
    candidates.into_iter().max_by_key(|candidate| source_priority(candidate.source))
}

fn source_priority(source: UsageSource) -> u8 {
    match source {
        UsageSource::Official => 4,
        UsageSource::Status => 3,
        UsageSource::Hook => 2,
        UsageSource::Estimated => 1,
    }
}
```

- [ ] **Step 4: Implement status snapshot parser**

Append to `src-tauri/src/providers/codex.rs`:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCodexStatusSnapshot {
    pub plan: Option<String>,
    pub model: Option<String>,
    pub usage_percent: Option<f64>,
    pub reset_label: Option<String>,
    pub limit_label: Option<String>,
    pub raw_text: String,
}

pub fn parse_codex_status_snapshot(raw_text: &str) -> ParsedCodexStatusSnapshot {
    let mut snapshot = ParsedCodexStatusSnapshot {
        plan: None,
        model: None,
        usage_percent: None,
        reset_label: None,
        limit_label: None,
        raw_text: raw_text.to_owned(),
    };

    for line in raw_text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(value) = line.strip_prefix("Plan:") {
            snapshot.plan = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("Model:") {
            snapshot.model = Some(value.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("Credits:") {
            snapshot.limit_label = Some(value.trim().to_owned());
        } else if line.to_ascii_lowercase().starts_with("resets ") {
            snapshot.reset_label = Some(line.to_owned());
        } else if line.to_ascii_lowercase().contains("usage") {
            snapshot.usage_percent = first_percent(line);
        }
    }

    snapshot
}

fn first_percent(line: &str) -> Option<f64> {
    line.split_whitespace()
        .find_map(|part| part.strip_suffix('%'))
        .and_then(|number| number.parse::<f64>().ok())
}
```

- [ ] **Step 5: Implement Codex usage source discovery and probe planning**

Write `src-tauri/src/providers/codex_usage.rs`:

```rust
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexUsageSource {
    OAuthApi,
    CliRpc,
    WebDashboard,
    StatusSnapshot,
    LocalLogScan,
    HookLedger,
}

pub fn codex_usage_source_order() -> Vec<CodexUsageSource> {
    vec![
        CodexUsageSource::OAuthApi,
        CodexUsageSource::CliRpc,
        CodexUsageSource::WebDashboard,
        CodexUsageSource::StatusSnapshot,
        CodexUsageSource::LocalLogScan,
        CodexUsageSource::HookLedger,
    ]
}

pub fn discover_codex_auth_path(codex_home: Option<PathBuf>, home_dir: PathBuf) -> PathBuf {
    codex_home
        .unwrap_or_else(|| home_dir.join(".codex"))
        .join("auth.json")
}

pub fn discover_codex_session_dirs(codex_home: Option<PathBuf>, home_dir: PathBuf) -> Vec<PathBuf> {
    let primary_home = codex_home.unwrap_or_else(|| home_dir.join(".codex"));
    let default_home = home_dir.join(".codex");
    let mut dirs = vec![
        primary_home.join("sessions"),
        primary_home.join("archived_sessions"),
    ];

    if primary_home != default_home {
        dirs.push(default_home.join("sessions"));
        dirs.push(default_home.join("archived_sessions"));
    }

    dirs
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexCliRpcPlan {
    pub executable: String,
    pub args: Vec<String>,
    pub startup_timeout_ms: u64,
    pub request_timeout_ms: u64,
}

pub fn codex_cli_rpc_plan() -> CodexCliRpcPlan {
    CodexCliRpcPlan {
        executable: "codex".to_owned(),
        args: vec!["app-server".to_owned()],
        startup_timeout_ms: 4_000,
        request_timeout_ms: 3_000,
    }
}
```

Replace `src-tauri/src/providers/mod.rs`:

```rust
pub mod codex;
pub mod codex_usage;

use crate::models::ProviderStatus;

pub trait ProviderAdapter {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn health(&self) -> ProviderStatus;
}
```

- [ ] **Step 6: Run usage tests and verify pass**

Run:

```bash
cargo test --test usage_rollup
```

Expected: PASS with 7 tests.

- [ ] **Step 7: Commit usage source foundation**

Run:

```bash
git add src-tauri/src/usage.rs src-tauri/src/providers/codex.rs src-tauri/src/providers/codex_usage.rs src-tauri/src/providers/mod.rs src-tauri/tests/usage_rollup.rs
git commit -m "feat: add codexbar-informed usage sources"
```

Expected: usage source foundation commit is created.

## Task 5: Hook Receiver and Intervention State

**Files:**
- Create: `src-tauri/src/hook_server.rs`
- Create: `src-tauri/src/notifications.rs`
- Modify: `src-tauri/src/storage.rs`
- Modify: `src-tauri/src/main.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/codex_hook.rs`

- [ ] **Step 1: Extend hook tests for intervention creation**

Append to `src-tauri/tests/codex_hook.rs`:

```rust
use harness_bar::notifications::{intervention_from_event, NotificationAction};

#[test]
fn permission_waiting_event_creates_intervention() {
    let raw = serde_json::json!({
        "event_id": "evt-permission",
        "event_type": "permission.waiting",
        "occurred_at": "2026-05-28T09:00:00Z",
        "session_id": "session-1",
        "task_id": "task-1",
        "reason": "Terminal task is waiting for permission"
    });
    let event = parse_codex_hook_event(&raw).expect("event parses");

    let intervention = intervention_from_event(&event).expect("intervention exists");

    assert_eq!(intervention.event_id, "evt-permission");
    assert_eq!(intervention.title, "Codex needs input");
    assert_eq!(intervention.body, "Terminal task is waiting for permission");
    assert_eq!(intervention.actions, vec![NotificationAction::OpenTerminal, NotificationAction::Dismiss]);
}
```

- [ ] **Step 2: Run hook tests and verify failure**

Run:

```bash
cargo test --test codex_hook
```

Expected: FAIL because notification models are not implemented.

- [ ] **Step 3: Implement notification state mapping**

Write `src-tauri/src/notifications.rs`:

```rust
use crate::models::{CodexHookEvent, CodexHookEventType, InterventionStatus};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationAction {
    OpenTerminal,
    AllowOnce,
    Dismiss,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterventionNotification {
    pub intervention_id: String,
    pub event_id: String,
    pub session_id: Option<String>,
    pub title: String,
    pub body: String,
    pub status: InterventionStatus,
    pub actions: Vec<NotificationAction>,
    pub created_at: DateTime<Utc>,
}

pub fn intervention_from_event(event: &CodexHookEvent) -> Option<InterventionNotification> {
    if !matches!(event.event_type, CodexHookEventType::PermissionWaiting | CodexHookEventType::InputWaiting) {
        return None;
    }

    let reason = event.payload
        .get("reason")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Terminal task is waiting for input")
        .to_owned();

    let mut actions = vec![NotificationAction::OpenTerminal, NotificationAction::Dismiss];
    if event.payload.get("approval_token").and_then(serde_json::Value::as_str).is_some() {
        actions.insert(1, NotificationAction::AllowOnce);
    }

    Some(InterventionNotification {
        intervention_id: format!("intervention-{}", event.event_id),
        event_id: event.event_id.clone(),
        session_id: event.session_id.clone(),
        title: "Codex needs input".to_owned(),
        body: reason,
        status: InterventionStatus::Waiting,
        actions,
        created_at: event.occurred_at,
    })
}
```

- [ ] **Step 4: Implement hook server ingestion function**

Write `src-tauri/src/hook_server.rs`:

```rust
use crate::providers::codex::parse_codex_hook_event;
use crate::storage::Storage;
use anyhow::Result;
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;

#[derive(Clone)]
pub struct HookServerState {
    pub storage: Storage,
}

pub fn router(state: HookServerState) -> Router {
    Router::new()
        .route("/hooks/codex", post(receive_codex_hook))
        .with_state(state)
}

pub async fn ingest_codex_hook(storage: &Storage, payload: &Value) -> Result<String> {
    let event = parse_codex_hook_event(payload)?;
    storage.record_codex_event(&event).await?;
    Ok(event.event_id)
}

async fn receive_codex_hook(
    State(state): State<HookServerState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    ingest_codex_hook(&state.storage, &payload)
        .await
        .map(|event_id| Json(json!({ "ok": true, "event_id": event_id })))
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))
}

pub async fn serve_hooks(storage: Storage, addr: SocketAddr) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(HookServerState { storage })).await?;
    Ok(())
}
```

- [ ] **Step 5: Run hook tests and verify pass**

Run:

```bash
cargo test --test codex_hook
```

Expected: PASS including intervention mapping.

- [ ] **Step 6: Commit hook and notification foundation**

Run:

```bash
git add src-tauri/src/hook_server.rs src-tauri/src/notifications.rs src-tauri/tests/codex_hook.rs
git commit -m "feat: map codex hooks to interventions"
```

Expected: hook receiver commit is created.

## Task 6: Tauri Commands and UI Data Bridge

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/main.rs`
- Modify: `src/types.ts`
- Modify: `src/App.tsx`
- Create: `src/App.test.tsx`

- [ ] **Step 1: Write UI rendering test**

Write `src/App.test.tsx`:

```tsx
import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";
import { App } from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => ({
    provider: {
      id: "codex",
      name: "Codex",
      status: "waiting",
      usagePercent: 68,
      usageSource: "status",
      resetLabel: "Resets in 2d 14h",
      tasksThisWeek: 42,
      activeSecondsThisWeek: 66960,
      interventionsThisWeek: 7,
      averageTaskSeconds: 1560,
      planLabel: "ChatGPT Plus",
      modelLabel: "GPT-5.1-Codex",
      creditsLabel: "available"
    },
    weeklyUsage: [],
    recentActivity: []
  }))
}));

test("renders waiting badge from app summary command", async () => {
  render(<App />);

  expect(await screen.findByText("Waiting for input")).toBeInTheDocument();
  expect(screen.getByText("Codex")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run UI test and verify failure**

Run:

```bash
npm test
```

Expected: FAIL because `App` does not call the Tauri command.

- [ ] **Step 3: Implement Rust app summary command**

Write `src-tauri/src/commands.rs`:

```rust
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummaryView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub usage_percent: Option<f64>,
    pub usage_source: String,
    pub reset_label: String,
    pub tasks_this_week: i64,
    pub active_seconds_this_week: i64,
    pub interventions_this_week: i64,
    pub average_task_seconds: i64,
    pub plan_label: String,
    pub model_label: String,
    pub credits_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageView {
    pub day: String,
    pub percent: f64,
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityItemView {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub occurred_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSummaryView {
    pub provider: ProviderSummaryView,
    pub weekly_usage: Vec<DailyUsageView>,
    pub recent_activity: Vec<ActivityItemView>,
}

#[tauri::command]
pub async fn get_app_summary() -> AppSummaryView {
    AppSummaryView {
        provider: ProviderSummaryView {
            id: "codex".to_owned(),
            name: "Codex".to_owned(),
            status: "active".to_owned(),
            usage_percent: Some(68.0),
            usage_source: "status".to_owned(),
            reset_label: "Resets in 2d 14h".to_owned(),
            tasks_this_week: 42,
            active_seconds_this_week: 66_960,
            interventions_this_week: 7,
            average_task_seconds: 1_560,
            plan_label: "ChatGPT Plus".to_owned(),
            model_label: "GPT-5.1-Codex".to_owned(),
            credits_label: "available".to_owned(),
        },
        weekly_usage: vec![
            DailyUsageView { day: "Mon".to_owned(), percent: 52.0, source: "status".to_owned() },
            DailyUsageView { day: "Tue".to_owned(), percent: 74.0, source: "hook".to_owned() },
            DailyUsageView { day: "Wed".to_owned(), percent: 88.0, source: "status".to_owned() },
            DailyUsageView { day: "Thu".to_owned(), percent: 72.0, source: "status".to_owned() },
            DailyUsageView { day: "Fri".to_owned(), percent: 62.0, source: "hook".to_owned() },
            DailyUsageView { day: "Sat".to_owned(), percent: 33.0, source: "estimated".to_owned() },
            DailyUsageView { day: "Sun".to_owned(), percent: 16.0, source: "estimated".to_owned() },
        ],
        recent_activity: vec![
            ActivityItemView { id: "a1".to_owned(), title: "Refactor auth flow".to_owned(), kind: "code".to_owned(), occurred_label: "10m ago".to_owned() },
            ActivityItemView { id: "a2".to_owned(), title: "Run tests".to_owned(), kind: "success".to_owned(), occurred_label: "25m ago".to_owned() },
            ActivityItemView { id: "a3".to_owned(), title: "Waiting for permission".to_owned(), kind: "warning".to_owned(), occurred_label: "1h ago".to_owned() },
            ActivityItemView { id: "a4".to_owned(), title: "Review PR".to_owned(), kind: "review".to_owned(), occurred_label: "2h ago".to_owned() },
        ],
    }
}
```

Modify `src-tauri/src/main.rs`:

```rust
use harness_bar::commands::get_app_summary;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![get_app_summary])
        .run(tauri::generate_context!())
        .expect("failed to run Harness Bar");
}
```

- [ ] **Step 4: Update UI to load command data**

Replace `src/App.tsx` with:

```tsx
import { invoke } from "@tauri-apps/api/core";
import { AlertCircle, Bot, CheckCircle2, ChevronDown, Code2, FileText, Info, Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { codexSummary, recentActivity as fallbackActivity, weeklyUsage as fallbackWeeklyUsage } from "./mocks";
import type { ActivityItem, DailyUsage, ProviderSummary } from "./types";

interface AppSummary {
  provider: ProviderSummary;
  weeklyUsage: DailyUsage[];
  recentActivity: ActivityItem[];
}

function formatHours(seconds: number): string { return `${(seconds / 3600).toFixed(1)}h`; }
function formatMinutes(seconds: number): string { return `${Math.round(seconds / 60)}m`; }
function statusLabel(status: ProviderSummary["status"]): string {
  if (status === "waiting") return "Waiting for input";
  if (status === "degraded") return "Codex degraded";
  if (status === "disconnected") return "Disconnected";
  return "Codex active";
}

export function App() {
  const [summary, setSummary] = useState<AppSummary>({
    provider: codexSummary,
    weeklyUsage: fallbackWeeklyUsage,
    recentActivity: fallbackActivity,
  });

  useEffect(() => {
    invoke<AppSummary>("get_app_summary")
      .then(setSummary)
      .catch(() => {
        setSummary({ provider: codexSummary, weeklyUsage: fallbackWeeklyUsage, recentActivity: fallbackActivity });
      });
  }, []);

  const { provider, weeklyUsage, recentActivity } = summary;

  return (
    <main className="popover">
      <header className="header">
        <h1>Harness Bar</h1>
        <span className={`statusBadge ${provider.status}`}>{statusLabel(provider.status)}</span>
      </header>
      <section className="providerRow">
        <button className="providerButton"><Bot size={20} /><span>{provider.name}</span><ChevronDown size={16} className="chevron" /></button>
        <button className="iconButton" aria-label="Add provider"><Plus size={20} /></button>
      </section>
      <section className="usageCard">
        <div>
          <h2>Agentic usage</h2>
          <p className="usageValue">{provider.usagePercent ?? 0}% <span>used</span></p>
          <p className="muted">{provider.resetLabel}</p>
          <p className="note"><Info size={14} /> Codex counts toward ChatGPT agentic usage</p>
        </div>
        <div className="ring" style={{ "--percent": provider.usagePercent ?? 0 } as React.CSSProperties}><span>{provider.usagePercent ?? 0}%</span></div>
      </section>
      <section className="chartCard">
        <h2>This week</h2>
        <div className="chart">{weeklyUsage.map((day) => <div className="barSlot" key={day.day}><div className={`bar ${day.source}`} style={{ height: `${day.percent}%` }} /><span>{day.day}</span></div>)}</div>
      </section>
      <section className="metrics">
        <div><strong>{provider.tasksThisWeek}</strong><span>tasks</span></div>
        <div><strong>{formatHours(provider.activeSecondsThisWeek)}</strong><span>active</span></div>
        <div><strong>{provider.interventionsThisWeek}</strong><span>interventions</span></div>
        <div><strong>{formatMinutes(provider.averageTaskSeconds)}</strong><span>avg task</span></div>
      </section>
      <section className="activityCard">
        <div className="sectionTitle"><h2>Recent activity</h2><button>View all</button></div>
        {recentActivity.map((item) => <div className="activityItem" key={item.id}><span className={`activityIcon ${item.kind}`}>{item.kind === "code" && <Code2 size={15} />}{item.kind === "success" && <CheckCircle2 size={15} />}{item.kind === "warning" && <AlertCircle size={15} />}{item.kind === "review" && <FileText size={15} />}</span><span>{item.title}</span><em>{item.occurredLabel}</em></div>)}
      </section>
      <section className="footerCard">
        <div><span>Plan:</span><strong>{provider.planLabel}</strong></div>
        <div><span>Model:</span><strong>{provider.modelLabel}</strong></div>
        <div><span>Credits:</span><strong className="success">{provider.creditsLabel}</strong></div>
      </section>
    </main>
  );
}
```

- [ ] **Step 5: Run UI and Rust checks**

Run:

```bash
npm test
npm run typecheck
cargo test --workspace
```

Expected: UI test passes, TypeScript passes, Rust tests pass.

- [ ] **Step 6: Commit Tauri command bridge**

Run:

```bash
git add src-tauri/src/commands.rs src-tauri/src/main.rs src/App.tsx src/App.test.tsx src/types.ts
git commit -m "feat: expose app summary to menu UI"
```

Expected: command bridge commit is created.

## Task 7: Provider Modal and Hook Installation UI

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/styles.css`
- Modify: `src/types.ts`
- Modify: `src-tauri/src/providers/codex.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src/App.test.tsx`

- [ ] **Step 1: Add UI test for Add Provider modal**

Append to `src/App.test.tsx`:

```tsx
import { fireEvent } from "@testing-library/react";

test("opens provider modal and shows codex configured", async () => {
  render(<App />);

  fireEvent.click(screen.getByLabelText("Add provider"));

  expect(await screen.findByText("Add provider")).toBeInTheDocument();
  expect(screen.getByText("AI coding agent by OpenAI")).toBeInTheDocument();
  expect(screen.getByText("Configured")).toBeInTheDocument();
  expect(screen.getAllByText("Coming soon").length).toBeGreaterThan(0);
});
```

- [ ] **Step 2: Run UI test and verify failure**

Run:

```bash
npm test
```

Expected: FAIL because modal is not implemented.

- [ ] **Step 3: Implement modal state and markup**

Edit `src/App.tsx`:

```tsx
// Add to imports:
import { X } from "lucide-react";

// Add inside App component before return:
const [isProviderModalOpen, setProviderModalOpen] = useState(false);

// Replace Add provider button:
<button className="iconButton" aria-label="Add provider" onClick={() => setProviderModalOpen(true)}><Plus size={20} /></button>

// Add before closing </main>:
{isProviderModalOpen && (
  <div className="modalScrim" role="dialog" aria-modal="true" aria-label="Add provider">
    <section className="providerModal">
      <header>
        <h2>Add provider</h2>
        <button className="iconButton small" aria-label="Close provider modal" onClick={() => setProviderModalOpen(false)}><X size={16} /></button>
      </header>
      <p>Connect additional AI providers to track usage in Harness Bar.</p>
      {[
        ["Codex", "AI coding agent by OpenAI", "Configured"],
        ["Claude", "Anthropic's AI assistant", "Coming soon"],
        ["Gemini", "Google's AI assistant", "Coming soon"],
        ["OpenRouter", "Access multiple models via OpenRouter", "Coming soon"]
      ].map(([name, description, state]) => (
        <div className="providerOption" key={name}>
          <span className="providerLogo">{name.slice(0, 1)}</span>
          <div><strong>{name}</strong><em>{description}</em></div>
          <button disabled={state !== "Configured"} className={state === "Configured" ? "configuredButton" : "disabledButton"}>{state}</button>
        </div>
      ))}
    </section>
  </div>
)}
```

- [ ] **Step 4: Add modal styles**

Append to `src/styles.css`:

```css
.modalScrim {
  position: fixed;
  inset: 0;
  display: grid;
  place-items: center;
  background: rgba(17, 24, 39, 0.12);
}
.providerModal {
  width: 380px;
  background: #ffffff;
  border: 1px solid #d8dce3;
  border-radius: 12px;
  box-shadow: 0 18px 48px rgba(17, 24, 39, 0.18);
  padding: 18px;
}
.providerModal header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.providerModal > p {
  margin: 8px 0 16px;
  color: #6b7280;
  font-size: 13px;
}
.iconButton.small {
  width: 32px;
  height: 32px;
}
.providerOption {
  min-height: 68px;
  display: grid;
  grid-template-columns: 36px 1fr auto;
  gap: 12px;
  align-items: center;
  border-top: 1px solid #eef0f3;
}
.providerOption:first-of-type { border-top: 0; }
.providerLogo {
  width: 30px;
  height: 30px;
  border-radius: 8px;
  display: grid;
  place-items: center;
  background: #111827;
  color: #ffffff;
  font-weight: 700;
}
.providerOption strong { display: block; font-size: 14px; }
.providerOption em { display: block; font-style: normal; color: #6b7280; font-size: 12px; margin-top: 3px; }
.configuredButton, .disabledButton {
  border-radius: 7px;
  height: 30px;
  padding: 0 12px;
  border: 1px solid #d8dce3;
  background: #ffffff;
}
.configuredButton { color: #15803d; background: #eef9f0; border-color: #b8e6c1; }
.disabledButton { color: #6b7280; background: #f7f8fa; }
```

- [ ] **Step 5: Run UI tests**

Run:

```bash
npm test
npm run typecheck
```

Expected: tests and typecheck pass.

- [ ] **Step 6: Commit provider modal**

Run:

```bash
git add src/App.tsx src/styles.css src/App.test.tsx
git commit -m "feat: add provider modal"
```

Expected: provider modal commit is created.

## Task 8: Final Verification and Runbook

**Files:**
- Create: `docs/runbook.md`
- Modify: `docs/superpowers/plans/2026-05-28-harness-bar-implementation.md`

- [ ] **Step 1: Write runbook**

Write `docs/runbook.md`:

```markdown
# Harness Bar Runbook

## Development

Install dependencies:

```bash
npm install
```

Run the frontend:

```bash
npm run dev
```

Run the Tauri app:

```bash
npm run tauri dev
```

## Tests

Run frontend tests:

```bash
npm test
```

Run TypeScript checks:

```bash
npm run typecheck
```

Run Rust tests:

```bash
cargo test --workspace
```

## Codex Hook Payload Example

```json
{
  "event_id": "evt-local-1",
  "event_type": "permission.waiting",
  "occurred_at": "2026-05-28T09:00:00Z",
  "session_id": "session-local-1",
  "task_id": "task-local-1",
  "workspace_path": "/Users/example/project",
  "terminal_hint": "Terminal",
  "model": "gpt-5.1-codex",
  "reason": "Terminal task is waiting for permission"
}
```

## Data Confidence

Harness Bar displays official usage when official usage is available. When official usage is not available, it displays Codex status snapshots, hook-derived local session accounting, or estimated data with source labels.
```

- [ ] **Step 2: Run full verification**

Run:

```bash
npm run build
npm test
cargo test --workspace
```

Expected: frontend builds, UI tests pass, Rust tests pass.

- [ ] **Step 3: Run Tauri dev app**

Run:

```bash
npm run tauri dev
```

Expected: Harness Bar launches with a 420 x 620 window showing Codex usage UI. On macOS, the app can be moved into tray/popover behavior in a follow-up task once the data and UI foundations are verified.

- [ ] **Step 4: Commit runbook and verification updates**

Run:

```bash
git add docs/runbook.md docs/superpowers/plans/2026-05-28-harness-bar-implementation.md
git commit -m "docs: add harness bar development runbook"
```

Expected: runbook commit is created.

## Self-Review

Spec coverage:

- Rust + Tauri 2 scaffold: Task 1.
- Codex provider-first data model: Tasks 2, 3, and 4.
- CodexBar-informed usage source ladder covering OAuth/API, CLI RPC, optional web dashboard, `/status`, local log scan, and hook ledger: Task 4.
- Official/status/hook/estimated fallback priority: Task 4.
- Individual session ledger: Task 3.
- Codex hook intervention alerts: Task 5.
- Menu bar popover UI matching supplied design: Tasks 1, 6, and 7.
- Add Provider modal with Codex configured and other providers disabled: Task 7.
- Testing strategy: Tasks 2 through 8.

Plan constraints:

- Each task has exact files.
- Test-first steps are present for parser, storage, usage, notification, command bridge, and modal behavior.
- Commands include expected outcomes.
- Commit steps are included after each cohesive change.
