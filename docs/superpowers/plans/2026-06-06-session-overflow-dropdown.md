# Session Overflow Dropdown Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a native-menu-like overflow side panel for hidden Codex sessions while preserving session-row terminal activation.

**Architecture:** Extend the backend session summary with `latestEventAt`, then keep all overflow behavior in the React UI. The main list remains capped at three rows; the hidden rows render in an absolutely positioned side panel that does not affect popover height.

**Tech Stack:** Rust/Tauri commands, React 18, TypeScript, Vitest, Testing Library, CSS.

---

## File Structure

- Modify `src-tauri/src/commands.rs`
  - Add `latest_event_at` to `SessionSummaryView`.
  - Map `StoredCodexSession.latest_event_at` into the serialized summary.
- Modify `src-tauri/tests/app_summary.rs`
  - Add backend regression coverage for `latestEventAt`.
- Modify `src/types.ts`
  - Add `latestEventAt: string` to `SessionSummary`.
- Modify `src/App.tsx`
  - Add session sorting by waiting status then latest event time.
  - Split live sessions into visible and overflow lists.
  - Add overflow footer row hover/focus state.
  - Render the right/left side panel with overflow sessions only.
  - Preserve existing session row activation behavior.
- Modify `src/App.test.tsx`
  - Add tests for hidden count copy, hover panel behavior, panel content, scrolling, keyboard close/toggle, and panel-row activation.
- Modify `src/styles.css`
  - Add side panel positioning and NSMenu-like material.
  - Add interactive footer row styles.
  - Add max-10-row scroll styling.

---

### Task 1: Backend `latestEventAt` Field

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/app_summary.rs`

- [ ] **Step 1: Write the failing backend test**

Add this assertion to `session_summaries_include_only_recent_unclosed_sessions` in `src-tauri/tests/app_summary.rs`, after the existing `recent-active` presence assertion:

```rust
let recent_active = summary
    .session_summaries
    .iter()
    .find(|session| session.session_id == "recent-active")
    .expect("recent active session is summarized");
assert_eq!(
    recent_active.latest_event_at,
    "2026-05-29T08:50:00+00:00"
);
```

- [ ] **Step 2: Run the focused backend test and verify it fails**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --test app_summary session_summaries_include_only_recent_unclosed_sessions
```

Expected: compile failure because `SessionSummaryView` has no `latest_event_at` field.

- [ ] **Step 3: Add the backend field**

In `src-tauri/src/commands.rs`, update `SessionSummaryView`:

```rust
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryView {
    pub session_id: String,
    pub workspace: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub latest_event_at: String,
    pub active_seconds: i64,
    pub task_count: i64,
    pub token_count: Option<i64>,
    pub status: String,
    pub has_intervention: bool,
}
```

In the `session_summaries` mapping inside `build_app_summary_from_storage_and_cli_usage_for_timezone`, add:

```rust
latest_event_at: session.latest_event_at.to_rfc3339(),
```

The mapping block should contain these adjacent fields:

```rust
started_at: session.started_at.to_rfc3339(),
ended_at: session.ended_at.map(|dt| dt.to_rfc3339()),
latest_event_at: session.latest_event_at.to_rfc3339(),
active_seconds: overlap_seconds(session, session.started_at, now, now),
```

- [ ] **Step 4: Run the focused backend test and verify it passes**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --test app_summary session_summaries_include_only_recent_unclosed_sessions
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/tests/app_summary.rs
git commit -m "feat: expose session latest event time"
```

---

### Task 2: Frontend Types And Sorting

**Files:**
- Modify: `src/types.ts`
- Modify: `src/App.tsx`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write the failing frontend sort test**

In `src/App.test.tsx`, update the `shows waiting first and caps visible sessions at three rows` mock sessions by adding `latestEventAt` to each session:

```ts
latestEventAt: "2026-06-01T02:32:30Z",
```

Use these values:

```ts
// alpha
latestEventAt: "2026-06-01T02:36:00Z",
// beta
latestEventAt: "2026-06-01T02:33:30Z",
// gamma
latestEventAt: "2026-06-01T02:34:30Z",
// ended
latestEventAt: "2026-06-01T02:31:00Z",
// waiting
latestEventAt: "2026-06-01T02:35:30Z",
```

Then change the visible-session assertions so waiting remains first and active sessions sort by latest event time:

```ts
expect(await screen.findByText("waiting")).toBeInTheDocument();
expect(screen.getByText("alpha")).toBeInTheDocument();
expect(screen.getByText("gamma")).toBeInTheDocument();
expect(screen.queryByText("beta")).not.toBeInTheDocument();
expect(screen.queryByText("ended")).not.toBeInTheDocument();
```

- [ ] **Step 2: Run the focused frontend test and verify it fails**

Run:

```bash
npm test -- --run src/App.test.tsx -t "waiting first"
```

Expected: TypeScript or test failure because `latestEventAt` is not in `SessionSummary`, and sorting still uses `startedAt`.

- [ ] **Step 3: Add the frontend type**

In `src/types.ts`, update `SessionSummary`:

```ts
export interface SessionSummary {
  sessionId: string;
  workspace: string | null;
  startedAt: string;
  endedAt: string | null;
  latestEventAt: string;
  activeSeconds: number;
  taskCount: number;
  tokenCount: number | null;
  status: string;
  hasIntervention: boolean;
}
```

Update all `SessionSummary` test objects in `src/App.test.tsx` to include `latestEventAt`. Use the same value as `startedAt` in tests where the exact sort order is not under test.

- [ ] **Step 4: Update sort logic**

In `src/App.tsx`, replace `sessionSortValue` with:

```ts
function sessionSortValue(session: SessionSummary): number {
  return new Date(session.latestEventAt || session.startedAt).getTime() || 0;
}
```

Keep the existing waiting-first sort:

```ts
const liveSessionSummaries = sessionSummaries
  .filter((session) => session.status === "active" || session.status === "waiting")
  .sort((left, right) => {
    if (left.status !== right.status) {
      return left.status === "waiting" ? -1 : 1;
    }
    return sessionSortValue(right) - sessionSortValue(left);
  });
```

- [ ] **Step 5: Run the focused frontend test and verify it passes**

Run:

```bash
npm test -- --run src/App.test.tsx -t "waiting first"
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/types.ts src/App.tsx src/App.test.tsx
git commit -m "feat: sort sessions by latest activity"
```

---

### Task 3: Overflow Footer And Derived Lists

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write the failing footer test**

In `src/App.test.tsx`, extend `shows waiting first and caps visible sessions at three rows` to assert overflow copy:

```ts
expect(screen.getByRole("button", { name: "View remaining 1 sessions" })).toHaveTextContent(
  "Remaining 1",
);
expect(screen.getByRole("button", { name: "View remaining 1 sessions" })).toHaveTextContent(
  "View >",
);
expect(screen.queryByText("4 sessions")).not.toBeInTheDocument();
```

- [ ] **Step 2: Run the focused test and verify it fails**

Run:

```bash
npm test -- --run src/App.test.tsx -t "waiting first"
```

Expected: FAIL because footer still renders total sessions and `View all`.

- [ ] **Step 3: Derive overflow sessions**

In `src/App.tsx`, after `visibleSessionSummaries`, add:

```ts
const overflowSessionSummaries = liveSessionSummaries.slice(3);
const overflowSessionCount = overflowSessionSummaries.length;
```

- [ ] **Step 4: Replace the session footer**

In the session section footer, replace:

```tsx
<div className="sectionFooter">
  <span>{liveSessionSummaries.length} sessions</span>
  <button aria-label="View all sessions" type="button">View all</button>
</div>
```

with:

```tsx
{overflowSessionCount > 0 && (
  <button
    aria-label={`View remaining ${overflowSessionCount} sessions`}
    className="sectionFooter sessionOverflowTrigger"
    type="button"
  >
    <span>Remaining {overflowSessionCount}</span>
    <span>View &gt;</span>
  </button>
)}
```

- [ ] **Step 5: Run the focused test and verify it passes**

Run:

```bash
npm test -- --run src/App.test.tsx -t "waiting first"
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/App.tsx src/App.test.tsx
git commit -m "feat: show remaining session overflow count"
```

---

### Task 4: Hover Side Panel Rendering

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write the failing hover panel test**

Add this test to `src/App.test.tsx` after `shows waiting first and caps visible sessions at three rows`:

```tsx
test("opens remaining sessions panel on overflow footer hover", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: [
      ...Array.from({ length: 5 }, (_, index) => ({
        sessionId: `session-${index + 1}`,
        workspace: `/tmp/project-${index + 1}`,
        startedAt: `2026-06-01T02:3${index}:00Z`,
        endedAt: null,
        latestEventAt: `2026-06-01T02:4${index}:00Z`,
        activeSeconds: 120 + index,
        taskCount: 1,
        tokenCount: 1000 * (index + 1),
        status: "active",
        hasIntervention: false,
      })),
    ],
  });

  render(<App />);

  const trigger = await screen.findByRole("button", { name: "View remaining 2 sessions" });
  expect(screen.queryByTestId("session-overflow-panel")).not.toBeInTheDocument();

  fireEvent.mouseEnter(trigger);

  const panel = await screen.findByTestId("session-overflow-panel");
  expect(panel).toBeInTheDocument();
  expect(panel).toHaveTextContent("project-2");
  expect(panel).toHaveTextContent("project-1");
  expect(panel).not.toHaveTextContent("project-5");
  expect(panel).not.toHaveTextContent("project-4");
  expect(panel).not.toHaveTextContent("project-3");
});
```

The expected overflow rows are `project-2` and `project-1` because sorting by `latestEventAt` desc makes `project-5`, `project-4`, and `project-3` the visible three.

- [ ] **Step 2: Run the new test and verify it fails**

Run:

```bash
npm test -- --run src/App.test.tsx -t "remaining sessions panel"
```

Expected: FAIL because no overflow panel exists.

- [ ] **Step 3: Add panel state**

In `src/App.tsx`, add:

```ts
const [isSessionOverflowOpen, setIsSessionOverflowOpen] = useState(false);
```

Add a helper near `activateSession`:

```ts
const closeSessionOverflow = useCallback(() => {
  setIsSessionOverflowOpen(false);
}, []);
```

- [ ] **Step 4: Add hover handlers to the footer trigger**

Update the `sessionOverflowTrigger` button:

```tsx
<button
  aria-label={`View remaining ${overflowSessionCount} sessions`}
  className="sectionFooter sessionOverflowTrigger"
  onBlur={(event) => {
    if (!event.currentTarget.parentElement?.contains(event.relatedTarget as Node | null)) {
      setIsSessionOverflowOpen(false);
    }
  }}
  onFocus={() => setIsSessionOverflowOpen(true)}
  onKeyDown={(event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      setIsSessionOverflowOpen((open) => !open);
    }
    if (event.key === "Escape") {
      setIsSessionOverflowOpen(false);
    }
  }}
  onMouseEnter={() => setIsSessionOverflowOpen(true)}
  type="button"
>
  <span>Remaining {overflowSessionCount}</span>
  <span>View &gt;</span>
</button>
```

- [ ] **Step 5: Render the side panel**

Immediately after the overflow footer button, add:

```tsx
{isSessionOverflowOpen && overflowSessionCount > 0 && (
  <div
    className={`sessionOverflowPanel ${
      overflowSessionCount > 10 ? "scrollable" : ""
    }`}
    data-testid="session-overflow-panel"
    onMouseEnter={() => setIsSessionOverflowOpen(true)}
    onMouseLeave={() => setIsSessionOverflowOpen(false)}
  >
    {overflowSessionSummaries.map((session) => (
      <SessionRow
        activateSession={activateSession}
        className="sessionItem"
        key={session.sessionId}
        session={session}
      />
    ))}
  </div>
)}
```

This references `SessionRow`, which is created in Task 5. If doing tasks strictly, define `SessionRow` in this task using the code from Task 5 Step 3 before running tests.

- [ ] **Step 6: Run the new test and verify it passes**

Run:

```bash
npm test -- --run src/App.test.tsx -t "remaining sessions panel"
```

Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/App.tsx src/App.test.tsx
git commit -m "feat: open remaining sessions panel on hover"
```

---

### Task 5: Extract Reusable Session Row And Preserve Activation

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write the failing panel activation test**

Add this test to `src/App.test.tsx`:

```tsx
test("activates a session from the remaining sessions panel", async () => {
  (invokeMock as unknown as { mockImplementation: (fn: (command?: string) => Promise<unknown>) => void })
    .mockImplementation(async (command?: string) => {
      if (command === "get_app_summary") {
        return {
          ...summaryResponse,
          sessionSummaries: Array.from({ length: 4 }, (_, index) => ({
            sessionId: `panel-session-${index + 1}`,
            workspace: `/tmp/panel-${index + 1}`,
            startedAt: `2026-06-01T02:3${index}:00Z`,
            endedAt: null,
            latestEventAt: `2026-06-01T02:4${index}:00Z`,
            activeSeconds: 120 + index,
            taskCount: 1,
            tokenCount: null,
            status: "active",
            hasIntervention: false,
          })),
        };
      }
      if (command === "activate_agent_session") {
        return {
          outcome: "fallback_opened_app",
          message: "Terminal not found; opened Ghostty.",
        };
      }
      return summaryResponse;
    });

  render(<App />);

  fireEvent.mouseEnter(await screen.findByRole("button", { name: "View remaining 1 sessions" }));
  fireEvent.click(await screen.findByRole("button", { name: /panel-1/ }));

  await waitFor(() => {
    expect(invokeMock.mock.calls.slice(-2)).toEqual([
      ["hide_popover"],
      ["activate_agent_session", { sessionId: "panel-session-1" }],
    ]);
  });
});
```

- [ ] **Step 2: Run the new test and verify it fails**

Run:

```bash
npm test -- --run src/App.test.tsx -t "activates a session from the remaining sessions panel"
```

Expected: FAIL until the panel rows use the same activation path as inline rows.

- [ ] **Step 3: Extract a `SessionRow` component**

In `src/App.tsx`, above `export function App()`, add:

```tsx
function SessionRow({
  activateSession,
  className,
  session,
}: {
  activateSession: (sessionId: string) => Promise<void>;
  className: string;
  session: SessionSummary;
}) {
  return (
    <div
      aria-label={`Open ${sessionWorkspaceLabel(session.workspace)} Codex session`}
      className={className}
      onClick={() => void activateSession(session.sessionId)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          void activateSession(session.sessionId);
        }
      }}
      role="button"
      tabIndex={0}
      title="Open Codex session"
    >
      <span className="sessionIdentity">
        <span className="projectName">{sessionWorkspaceLabel(session.workspace)}</span>
        <span className="sessionId">{shortSessionLabel(session.sessionId)}</span>
      </span>
      <span className="sessionTokens">{formatCompactTokens(session.tokenCount)}</span>
      <span className="sessionDuration">{formatDuration(session.activeSeconds)}</span>
      <span
        aria-label={`${session.status} status`}
        className={`sessionStatusDot ${session.status}`}
      />
    </div>
  );
}
```

Replace the existing inline session row markup with:

```tsx
<SessionRow
  activateSession={activateSession}
  className="sessionItem"
  key={session.sessionId}
  session={session}
/>
```

Use the same `SessionRow` in the overflow panel.

- [ ] **Step 4: Close panel on activation**

Update `activateSession` in `src/App.tsx`:

```ts
const activateSession = useCallback(async (sessionId: string) => {
  setIsSessionOverflowOpen(false);
  setActivationMessage(null);
  await invoke("hide_popover");
  const result = await invoke<ActivationResult>("activate_agent_session", { sessionId });
  if (result.outcome === "opened_terminal") {
    setActivationMessage(null);
  } else {
    setActivationMessage(result.message);
  }
}, []);
```

If `setIsSessionOverflowOpen` is declared after this callback, move the state declaration above `activateSession`.

- [ ] **Step 5: Run activation tests**

Run:

```bash
npm test -- --run src/App.test.tsx -t "activates a session from the remaining sessions panel|hides the popover before activating a session row"
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/App.tsx src/App.test.tsx
git commit -m "refactor: reuse session row activation"
```

---

### Task 6: Keyboard, Dismissal, And Scroll Cap

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write keyboard and scroll tests**

Add this test to `src/App.test.tsx`:

```tsx
test("remaining sessions panel supports keyboard toggle, escape close, and scroll cap", async () => {
  invokeMock.mockResolvedValueOnce({
    ...summaryResponse,
    sessionSummaries: Array.from({ length: 14 }, (_, index) => ({
      sessionId: `many-session-${index + 1}`,
      workspace: `/tmp/many-${index + 1}`,
      startedAt: `2026-06-01T02:${String(index).padStart(2, "0")}:00Z`,
      endedAt: null,
      latestEventAt: `2026-06-01T03:${String(index).padStart(2, "0")}:00Z`,
      activeSeconds: 120 + index,
      taskCount: 1,
      tokenCount: null,
      status: "active",
      hasIntervention: false,
    })),
  });

  render(<App />);

  const trigger = await screen.findByRole("button", { name: "View remaining 11 sessions" });

  fireEvent.keyDown(trigger, { key: "Enter" });
  expect(await screen.findByTestId("session-overflow-panel")).toHaveClass("scrollable");

  fireEvent.keyDown(trigger, { key: "Escape" });
  expect(screen.queryByTestId("session-overflow-panel")).not.toBeInTheDocument();

  fireEvent.keyDown(trigger, { key: " " });
  expect(await screen.findByTestId("session-overflow-panel")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
npm test -- --run src/App.test.tsx -t "keyboard toggle"
```

Expected: FAIL until keyboard and scroll class behavior exists.

- [ ] **Step 3: Add scroll class logic**

Ensure the panel uses:

```tsx
className={`sessionOverflowPanel ${overflowSessionCount > 10 ? "scrollable" : ""}`}
```

- [ ] **Step 4: Add Escape listener for open panel**

In `src/App.tsx`, add:

```ts
useEffect(() => {
  if (!isSessionOverflowOpen) return;
  const closeOnEscape = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      setIsSessionOverflowOpen(false);
    }
  };
  window.addEventListener("keydown", closeOnEscape);
  return () => window.removeEventListener("keydown", closeOnEscape);
}, [isSessionOverflowOpen]);
```

- [ ] **Step 5: Close panel when modals open or popover hides**

Add this effect:

```ts
useEffect(() => {
  if (isProviderModalOpen || isAboutOpen || isSettingsOpen) {
    setIsSessionOverflowOpen(false);
  }
}, [isProviderModalOpen, isAboutOpen, isSettingsOpen]);
```

In the popover visibility listener, when `event.payload` is false, add:

```ts
setIsSessionOverflowOpen(false);
```

- [ ] **Step 6: Run the keyboard and scroll test**

Run:

```bash
npm test -- --run src/App.test.tsx -t "keyboard toggle"
```

Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/App.tsx src/App.test.tsx
git commit -m "feat: support session overflow keyboard dismissal"
```

---

### Task 7: Native-Style Panel CSS

**Files:**
- Modify: `src/styles.css`
- Modify: `src/App.test.tsx`

- [ ] **Step 1: Write a CSS class test**

In the hover panel test, add:

```ts
expect(panel).toHaveClass("sessionOverflowPanel");
```

In the keyboard/scroll test, keep:

```ts
expect(await screen.findByTestId("session-overflow-panel")).toHaveClass("scrollable");
```

- [ ] **Step 2: Run the panel tests and verify CSS class assertions fail if missing**

Run:

```bash
npm test -- --run src/App.test.tsx -t "remaining sessions panel|keyboard toggle"
```

Expected: PASS if classes are already present; otherwise FAIL before CSS markup is corrected.

- [ ] **Step 3: Add footer row CSS**

In `src/styles.css`, add:

```css
.sessionOverflowTrigger {
  width: 100%;
  min-height: 24px;
  border: 0;
  border-radius: 6px;
  padding: 0 4px;
  background: transparent;
  cursor: default;
}

.sessionOverflowTrigger:hover,
.sessionOverflowTrigger:focus-visible {
  background: rgba(10, 132, 255, 0.08);
  outline: none;
}
```

- [ ] **Step 4: Add side panel CSS**

In `src/styles.css`, ensure `.sessionSection` can anchor the panel:

```css
.sessionSection {
  position: relative;
  padding-bottom: 8px;
}
```

Add:

```css
.sessionOverflowPanel {
  position: absolute;
  top: 28px;
  left: calc(100% + 8px);
  z-index: 20;
  width: 270px;
  display: grid;
  gap: 1px;
  padding: 6px;
  border: 1px solid rgba(82, 87, 96, 0.24);
  border-radius: 10px;
  background:
    linear-gradient(180deg, rgba(255, 255, 255, 0.28), rgba(245, 246, 248, 0.12)),
    rgba(232, 234, 238, 0.9);
  box-shadow:
    0 24px 60px rgba(15, 23, 42, 0.24),
    0 1px 0 rgba(255, 255, 255, 0.72) inset;
  -webkit-backdrop-filter: blur(38px) saturate(180%) brightness(1.06);
  backdrop-filter: blur(38px) saturate(180%) brightness(1.06);
}

.sessionOverflowPanel.scrollable {
  max-height: 258px;
  overflow-y: auto;
  overscroll-behavior: contain;
}

.sessionOverflowPanel::-webkit-scrollbar {
  width: 6px;
}

.sessionOverflowPanel::-webkit-scrollbar-thumb {
  border-radius: 999px;
  background: rgba(138, 146, 159, 0.45);
}
```

The `258px` cap allows 10 rows at about 25px plus panel padding.

- [ ] **Step 5: Add left-flip CSS for narrow screens**

Add:

```css
@media (max-width: 700px) {
  .sessionOverflowPanel {
    right: calc(100% + 8px);
    left: auto;
  }
}
```

- [ ] **Step 6: Run frontend tests and build**

Run:

```bash
npm test -- --run src/App.test.tsx
npm run build
```

Expected: PASS and production build succeeds.

- [ ] **Step 7: Commit**

```bash
git add src/styles.css src/App.test.tsx
git commit -m "style: add native session overflow panel"
```

---

### Task 8: Final Verification

**Files:**
- No intended source changes unless tests reveal a defect.

- [ ] **Step 1: Run frontend tests**

```bash
npm test -- --run src/App.test.tsx
```

Expected: all tests pass.

- [ ] **Step 2: Run frontend build**

```bash
npm run build
```

Expected: TypeScript and Vite build succeed.

- [ ] **Step 3: Run Rust tests**

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all Rust tests pass.

- [ ] **Step 4: Check git diff**

```bash
git status --short
git diff --check
```

Expected: no whitespace errors. Only intended implementation files are modified if anything remains uncommitted.

- [ ] **Step 5: Final commit if needed**

If any verification-only fixes were made:

```bash
git add src-tauri/src/commands.rs src-tauri/tests/app_summary.rs src/types.ts src/App.tsx src/App.test.tsx src/styles.css
git commit -m "test: verify session overflow dropdown"
```

---

## Self-Review

Spec coverage:

- Main list capped at three rows: Tasks 2 and 3.
- Hidden count footer: Task 3.
- Full footer-row hover target: Tasks 4 and 7.
- Right-side native submenu panel: Tasks 4 and 7.
- No panel title: Task 4 panel markup has no title.
- Only remaining sessions in dropdown: Task 4.
- Preserve row activation: Task 5.
- Sort by latest activity with waiting prominence: Tasks 1 and 2.
- Scroll after more than 10 overflow sessions: Tasks 6 and 7.
- Avoid popover resize/flicker: Task 7 uses absolute overlay; Task 8 verifies no resize-related regression.

Placeholder scan:

- No `TBD`, `TODO`, or incomplete implementation steps remain.

Type consistency:

- Backend serialized field is `latest_event_at`, exposed as `latestEventAt`.
- Frontend type and sort helper use `latestEventAt`.
- Test fixtures include `latestEventAt`.
