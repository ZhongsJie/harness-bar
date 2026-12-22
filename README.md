<div align="center">

# Harness Bar

**A lightweight native macOS menu bar app for monitoring AI subscription quotas, reset countdowns, and local token usage across your coding agents.**

[![macOS 14+](https://img.shields.io/badge/macOS-14%2B-000000?style=flat-square&logo=apple&logoColor=white)](packaging/Info.plist)
[![Swift 5.9+](https://img.shields.io/badge/Swift-5.9%2B-F05138?style=flat-square&logo=swift&logoColor=white)](Package.swift)
[![Zero Dependencies](https://img.shields.io/badge/Dependencies-0-2ea44f?style=flat-square)](Package.swift)
[![CI](https://img.shields.io/github/actions/workflow/status/ZhongsJie/harness-bar/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square)](LICENSE)

English · [简体中文](README.zh-CN.md)

[Features](#features) · [Screenshots](#screenshots) · [Supported Sources](#supported-providers--clients) · [Install](#installation--quick-start) · [Architecture & Privacy](#architecture--privacy) · [Development](#development--testing) · [FAQ](#faq)

</div>

---

**Harness Bar** is a native macOS menu bar utility built with SwiftUI, AppKit, and system SQLite with **zero third-party Swift dependencies**. It gives you instant visibility into **Codex and Antigravity subscription quotas and reset times**, alongside aggregated today and 7-day local token consumption across **10+ coding agents** on your Mac.

## Screenshots

| Quota Overview (Light) | Reset Times & 7-Day Trend (Dark) | Multi-Agent Token Breakdown (Dark) |
| :---: | :---: | :---: |
| <img src="docs/overview.png" width="265" alt="Light overview showing Codex and Antigravity 5h/Weekly quotas, reset countdowns, and combined local token totals"> | <img src="docs/details.png" width="265" alt="Dark details showing exact reset timestamps and a 7-day token bar chart for Codex"> | <img src="docs/agents.png" width="265" alt="Dark breakdown showing per-agent local token counts for Codex, Antigravity, Claude Code, OpenCode, and Pi"> |
| Track used percentages, reset countdowns, and combined local tokens at a glance; menu bar icon alerts at **≥ 90%** | Click any subscription row to inspect exact reset timestamps, active source, and a 7-day chart with daily average line | Expand **Tokens** in place for per-agent today & 7-day totals; click any row to inspect its daily trend |

> All screenshots are generated from synthetic test data and contain no real account information.

## Features

- **Subscription Quotas & High-Usage Alert**: Displays used percentages and live reset countdowns across 5-hour and weekly windows. When any window reaches **90%**, the menu bar icon switches to a warning mark.
- **In-Panel Sign-In & Auto-Refresh**: When a CLI is signed out or expired, click **Sign in** directly in the popover to launch the official login command in Terminal while Harness Bar polls in the background and refreshes automatically once ready.
- **Multi-Agent Local Token Rollup**: Automatically discovers and aggregates today and 7-day local token totals across your coding agents, complete with interactive per-day hover inspection, daily averages, and peak indicators.
- **Native macOS Craft**: Runs as a menu bar accessory (`LSUIElement`, no Dock icon), adopts macOS 26 Liquid Glass with automatic fallback to system materials on macOS 14–15, and adapts to light/dark mode, English/Simplified Chinese, and Reduce Motion.
- **Zero Dependencies & Local-First**: No external Swift packages, no background listener ports, and zero telemetry.

## Quota vs. Local Tokens

Harness Bar deliberately separates two distinct kinds of numbers:

| Metric | Where to look | Source & meaning |
| :--- | :--- | :--- |
| **Subscription quota (%)** | Top provider rows (`5h`, `Weekly`, etc.) | Reported by the provider's quota endpoint or official CLI; higher percentages mean **more quota used** |
| **Local token counts** | Bottom **Tokens** bar and expanded breakdown | Parsed locally from session logs and read-only SQLite databases across today and the previous 6 calendar days in your local time zone |

> Their time windows and account scopes can differ. Harness Bar **never** estimates remaining quota or billing from local token counts. Local token tracking works even without connecting any subscription account.

## Supported Providers & Clients

### Subscription Quota Providers

| Provider | Data path | Sign-in command | Notes |
| :--- | :--- | :--- | :--- |
| **Codex** | Direct HTTP fetch using `~/.codex/auth.json`, with automatic fallback to `codex app-server` | `codex login` | Shows plan tier (Plus, Pro, etc.) and active rate-limit windows |
| **Antigravity** | Local `agy usage --json` CLI for Gemini model group quotas | `agy login` | Shows plan tier, used percentages, and reset timestamps |

> Note: Read-only Gemini CLI integration (`~/.gemini/oauth_creds.json`) remains implemented in `Core`, while the current UI surfaces Codex and Antigravity by default.

### Local Token Clients

Harness Bar scans only the directories that exist on your Mac and never modifies client configurations:

| Client | Local Path | Format |
| :--- | :--- | :--- |
| **Codex** | `~/.codex/{sessions,archived_sessions}` | JSONL |
| **Antigravity** | `~/.gemini/antigravity-cli/brain` | JSONL (splits Gemini vs. Claude/GPT models) |
| **Claude Code** | `~/.claude/projects` | JSONL (filters third-party launchers, deduplicates by message ID) |
| **WorkBuddy / WorkBuddy AI** | `~/.workbuddy/projects`, `~/.workbuddy-ai/projects` | JSONL (plus unexpired local quota snapshots) |
| **CodeBuddy** | `~/.codebuddy/projects` | JSONL |
| **Pi** | `~/.pi/agent/sessions` | JSONL |
| **AtomCode** | `~/.atomcode/sessions` | `.events` / JSONL |
| **DeepSeek Harness** | `~/.dsh/sessions` | `.jsonl.zstd` (requires Homebrew `zstd`) |
| **OpenCode** | `~/.local/share/opencode` | Read-only SQLite (`opencode.db`) + JSON |
| **Hermes** | `~/.hermes/state.db` | Read-only SQLite (grouped by session start) |

> See [docs/agents.md](docs/agents.md) for full field extraction rules, deduplication semantics, and known limitations.

## Installation & Quick Start

### Requirements

- **Runtime**: macOS 14.0 (Sonoma) or newer (Apple Silicon / Intel)
- **Building from source**: Swift 5.9+ (Xcode 26 or newer recommended)
- **Optional**: Homebrew `zstd` (`brew install zstd`) if you want to include compressed DeepSeek Harness logs

### Option 1: Install from a Build Artifact (Recommended)

1. Download the `HarnessBar-macOS` artifact from the latest passing **macOS** GitHub Actions workflow run.
2. Extract the archive and verify its SHA-256 checksum:

```sh
shasum -a 256 -c "HarnessBar-$(uname -m).dmg.sha256"
```

3. After seeing `OK`, quit any running copy, open the DMG, and drag **Harness Bar** into Applications.

> Prebuilt artifacts are ad hoc signed without Apple notarization, so macOS Gatekeeper may block first launch. Use only trusted builds or build locally from source. To uninstall, quit the app and move it to the Trash—all agent logins and logs remain untouched.

### Option 2: Run or Package from Source

```sh
git clone https://github.com/ZhongsJie/harness-bar.git
cd harness-bar

# Build and launch in the menu bar (no Dock icon)
make run
```

To create a drag-to-install DMG in `release/` (first run uses Python 3, `venv`, `pip`, and network access to set up `.build/dmg-env`):

```sh
make package
```

### Connect Your Accounts

Configure only the tools you actually use:

- **In-app sign-in**: Click **Sign in** on an unauthenticated provider row to run `codex login` or `agy login` in Terminal; Harness Bar detects completion and refreshes automatically.
- **Manual sign-in**: Run `codex login` (sign in with ChatGPT) or `agy login` in your terminal, then press `⌘R`.

## Usage & Shortcuts

| Action | Behavior |
| :--- | :--- |
| **Left-click menu bar icon** | Toggle the floating usage panel |
| **Right-click / `Control`-click icon** | Open Settings (Auto-refresh: Manual / 5 / 15 / 30 / 60 min) and Quit |
| **Click a provider row** | Expand exact reset timestamps, CLI source, and 7-day trend chart |
| **Click the bottom Tokens bar** | Expand or collapse per-agent local token totals |
| **Hover a chart bar** | Inspect exact daily token count and 7-day share |
| **`⌘R`** | Refresh immediately (when the panel is active) |
| **`Esc` or click outside** | Dismiss the panel |

> Auto-refresh defaults to every **15 minutes**. Selecting **Manual** disables the timer while still performing one initial fetch on launch.

## Architecture & Privacy

### Project Layout

```text
src/
├── Core/                 # Pure domain & data-collection layer (no UI dependencies)
│   ├── Providers.swift   # Codex HTTP + CLI JSON-RPC, Antigravity CLI, bounded pipes & reaping
│   ├── Gemini.swift      # Read-only Gemini CLI OAuth quota client & account cache
│   ├── LogScan.swift     # Blocking I/O offload, line scanning & shared Antigravity scanner
│   ├── Tokens.swift      # Primary agent ledger with timezone-aware file cache
│   └── LocalUsage.swift  # Multi-client log parser, zstd decompression & SQLite WAL cache
└── App/                  # Native macOS menu bar UI (SwiftUI + AppKit)
    ├── HarnessBar.swift  # App entry point, Dashboard store & main Panel views
    ├── UsagePopover.swift# Borderless glass NSPanel, dynamic height clamping & dismiss handling
    ├── StatusMenu.swift  # NSStatusItem, ≥90% warning indicator & context menu
    ├── Breakdown.swift   # Expandable per-agent local token breakdown
    ├── Motion.swift      # 7-day bar chart, quota bars & shimmer placeholders
    └── ProviderLogo.swift# Brand marks & trimmed macOS app icons
```

### Performance & Security Posture

- **Incremental, low-overhead scanning**: Caches parsed counts by file mtime, size, and active time zone; fingerprints SQLite databases alongside their `-wal` files before and after queries; shares a single pass over Antigravity transcripts across ledgers.
- **Bounded subprocesses**: All external commands (`codex`, `agy`, `zstd`) enforce 25-second timeouts, strict memory caps (8 MiB CLI / 128 MiB `zstd`), `SIGPIPE` protection, and deterministic process termination/reaping.
- **Local-first privacy**: SQLite databases open with `SQLITE_OPEN_READONLY` and `PRAGMA trusted_schema=OFF`. No transcripts are persisted or uploaded, no ports are opened, and no telemetry is collected. See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md).

## Development & Testing

```sh
make hooks    # Install local pre-commit, commit-msg, and pre-push git hooks
make check    # Run strict swift-format lint, warning-free build, shell/plist/doc link checks
make test     # Run unit tests with -warnings-as-errors
make format   # Format all Swift sources with swift-format
```

For UI tests, opt-in live smoke tests (`HARNESS_LIVE=1`), benchmarks (`scripts/Benchmark.swift`), and release steps, see:

- [Development Guide](docs/development.md)
- [Contributing](CONTRIBUTING.md)
- [Release Checklist](docs/releasing.md)
- [Changelog](CHANGELOG.md)

## FAQ

<details>
<summary><strong>The CLI works in my terminal, but Harness Bar says it cannot find it?</strong></summary>

macOS GUI apps do not load shell aliases or `~/.zshrc`. Harness Bar searches `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin`, `~/.npm-global/bin`, `~/.bun/bin`, `/Applications/Codex.app/Contents/Resources`, `/usr/bin`, and `/bin` in order (see [src/Core/Providers.swift](src/Core/Providers.swift)). Run `command -v codex` or `command -v agy` to verify where the binary lives.

</details>

<details>
<summary><strong>I see local token usage, but no subscription quota?</strong></summary>

Expand the provider row to check the status message and verify your CLI login and network connectivity. API-key-only setups (for example, Codex without a ChatGPT login) do not expose subscription quota windows. Never attach credential files or raw CLI output to public issues.

</details>

<details>
<summary><strong>Why do local token totals differ from another tool or billing page?</strong></summary>

Multi-device usage, differences in how clients report cached tokens, log pruning, or third-party proxies can all affect local counts. For DeepSeek Harness, make sure Homebrew `zstd` is installed. See [docs/agents.md](docs/agents.md) for exact counting rules.

</details>

## License & Notice

- Source code is licensed under the [Apache License 2.0](LICENSE).
- Third-party provider marks and attributions are documented in [NOTICE](NOTICE).
- Harness Bar is an independent open-source project and is not affiliated with OpenAI, Google, Anthropic, or any other provider.
