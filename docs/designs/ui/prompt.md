Design a refined light-theme macOS menu bar popover for a developer productivity tool called **Harness Bar**.

Harness Bar monitors Codex-like coding agents, including usage quotas, token activity, active sessions, recent events, and plan/model information.

Show only the narrow floating popover UI, not a full desktop, device frame, landing page, or dashboard.

## Overall form

* Narrow vertical macOS utility panel
* Approx. **400 px wide**, **840 px high**
* Anchored below the macOS menu bar
* Light translucent frosted background
* Subtle blur, fine border, soft layered shadow
* Outer corner radius around **16 px**
* Compact spacing and medium-high information density
* Use horizontal dividers between major modules
* Avoid large cards, hero sections, heavy gradients, oversized typography, or decorative illustrations

The panel should feel calm, precise, trustworthy, technical, and easy to scan in 2–3 seconds.

---

## Top agent switcher

Create a compact selected agent tab:

* Codex icon
* Codex name
* small status dot
* subtle selected background and border

Visually hint that more agents may be supported later using soft left/right arrows or edge fade hints.

Add a divider below.

---

## Usage

Section title: **Usage**

Show two compact quota blocks:

### 5-hour limit

* quota label
* horizontal progress bar showing remaining capacity
* `80%`
* `Resets in 2h 18m  ⓘ`

### Weekly limit

* quota label
* horizontal progress bar showing remaining capacity
* `30%`
* `Resets in 3d 2h  ⓘ`

Use strong numeric hierarchy. Percentages should be easy to scan. Reset text should be smaller and lighter.

Healthy quota can use blue or green. Use amber only when remaining quota is below 10%. Do not use red.

Add a divider below.

---

## Weekly token activity

Section title: **Weekly token activity**

Create a compact GitHub-style token heatmap.

* x-axis: time of day
* y-axis: days of the week
* each square represents total tokens used by all sessions during that time period
* darker cells mean higher token usage
* use a restrained monochromatic blue, blue-violet, blue-green, or ink-green scale
* empty cells use a very light neutral tone
* do not use warning colors

Suggested labels:

* x-axis: `00`, `04`, `08`, `12`, `16`, `20`
* y-axis: `Mon`, `Wed`, `Fri`, `Sun`

Add a compact summary:

* `126.4K tokens this week`
* `8 sessions`

Keep the chart small, dense, and readable. Do not use bars, lines, or large charts.

Add a divider below.

---

## Sessions

Section title: **Sessions**

Show a maximum of 3 compact session rows. Only show Active and Waiting sessions.

Each row contains:

* small project icon
* project name
* short monospace session ID
* token usage
* duration
* status

Example rows:

* `vllm-ascend`

* `a7f3c91d`

* `42.8K tokens`

* `18m`

* `Active`

* `cloud-ide`

* `d193be72`

* `8.4K tokens`

* `6m`

* `Waiting`

Use a compact table-like layout, not large cards.

Status colors:

* Active: blue
* Waiting: amber
* Completed: green
* Idle: gray

At the bottom show:

* `8 sessions`
* `View all`

Add a subtle right-side disclosure hint for a secondary session list flyout.

Add a divider below.

---

## Recent activity

Section title: **Recent activity**

Show the latest 3 activity records from all Codex sessions.

Possible events:

* Permission requested
* Task completed
* Terminal attached
* Approval required
* Tool execution started
* User input requested
* Session resumed
* Retry

Each row contains:

* small event icon
* event title
* project name or session ID
* relative time

Example:

* `Permission requested`

* `vllm-ascend · a7f3c91d`

* `2m ago`

* `Task completed`

* `cloud-ide · d193be72`

* `8m ago`

* `Terminal attached`

* `Harness Bar · f2b8c144`

* `12m ago`

Use subtle state colors:

* started / attached / resumed: blue
* completed: green
* permission / approval / user input: amber
* retry / error: muted warning tone

At the bottom show:

* `389 tasks`
* `View all`

Add a subtle right-side disclosure hint for a scrollable activity history flyout.

Add a divider below.

---

## Plan and model

Create a compact secondary information row:

* left: `Plan: Plus`
* right: `Model: codex-1`

Use small text with lighter labels and slightly stronger values.

Add a divider below.

---

## Application menu

At the bottom, show native macOS-style menu actions:

* About Harness Bar
* Settings…
* Quit Harness Bar `⌘Q`

Use compact rows and subtle hover backgrounds. Do not style these as buttons. Do not make Quit red.

---

## Visual style

Use a professional native macOS utility aesthetic.

Suggested colors:

* panel background: light translucent macOS-like material
* primary text: dark gray
* secondary text: neutral gray
* helper text: light gray
* borders and dividers: low-opacity gray
* active blue: `#0A84FF`
* healthy green: `#34C759`
* waiting amber: `#FF9F0A`
* progress track: `rgba(120, 113, 108, 0.14)`

Use SF Pro, Inter, or system-ui.

Typography:

* section titles: small, 600–700 weight
* body text: compact and readable
* key numbers: slightly larger and bold
* session IDs: monospace
* percentages, tokens, and time values: tabular numerals

Icons should resemble SF Symbols: flat, simple, consistent, and restrained.

Avoid:

* oversized cards
* excessive pills
* strong glassmorphism
* heavy shadows
* large gradients
* decorative illustrations
* generic dashboard styling
* marketing page styling
* full-screen layouts
* device mockups

The final image should show only the Harness Bar macOS menu bar popover, with clear hierarchy and fast developer scanability.
