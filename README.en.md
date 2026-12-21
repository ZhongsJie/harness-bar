# Harness Bar

[![macOS 14+](https://img.shields.io/badge/macOS-14%2B-000000?logo=apple&logoColor=white)](packaging/Info.plist)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](Package.swift)
[![CI](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml/badge.svg)](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

English · [简体中文](README.md)

A lightweight native macOS menu bar utility to monitor **Codex and Gemini subscription quotas and reset times**, alongside local token consumption across your coding agents today and over the last seven days.

- **Zero third-party Swift packages**: Built with SwiftUI, AppKit, and system SQLite. No telemetry, no background listener ports.
- **Native macOS experience**: Supports macOS 14+, follows system light/dark appearance, and adapts to English and Simplified Chinese.

[Capabilities](#capabilities) · [Install](#install) · [Sources & Counting Rules](docs/agents.md) · [Privacy](PRIVACY.md) · [Development](docs/development.md) · [Contributing](CONTRIBUTING.md)

## Capabilities

| Quota Overview (Light) | Reset Times & 7-Day Trend (Dark) | Multi-Agent Token Breakdown (Dark) |
| :---: | :---: | :---: |
| <img src="docs/overview.png" width="260" alt="Light overview showing Codex and Gemini 5h/Weekly quotas, reset countdowns, and combined local token totals"> | <img src="docs/details.png" width="260" alt="Dark details showing exact reset timestamps and a 7-day token bar chart for Codex"> | <img src="docs/agents.png" width="260" alt="Dark breakdown showing per-agent local token counts for Codex, Gemini, Claude Code, OpenCode, and Pi"> |
| Track used percentage, reset countdown, and local token totals at a glance; menu bar icon alerts at ≥ 90% | Click any provider row to inspect exact reset times, active source, and a 7-day daily bar chart | Expand **Tokens** in place for per-agent today & 7-day totals; click any row for its daily trend |

> Screenshots use synthetic test data and contain no real account information.

## Install

### Run from source

From the root of the native Swift checkout containing `Package.swift`, run `make run` with Xcode 26 or newer (deployment target is macOS 14+):

```sh
make run
```

Look for the menu bar icon—there is no Dock icon.

To build a DMG locally, run `make package`. The first build creates `.build/dmg-env` using Python 3, `venv`, and `pip`, and writes the output to `release/`.

### Install from a build artifact

Download and extract the `HarnessBar-macOS` artifact from a successful **macOS** GitHub Actions workflow run. From the directory containing the matching DMG and checksum (or `release/` if built locally), verify the archive:

```sh
shasum -a 256 -c "HarnessBar-$(uname -m).dmg.sha256"
```

Check for `OK`, quit any running copy, open the DMG, and drag Harness Bar to Applications. Builds are ad hoc signed without Apple notarization, so macOS may block downloaded builds—build from trusted source if needed. To uninstall, quit and move the app to the Trash; agent logs and sign-ins remain untouched.

## Connect an account

Configure only the clients you use. Sign-in happens in each official CLI.

| Source | Setup | What appears |
| --- | --- | --- |
| Codex | Run `codex login` and sign in with ChatGPT | Plan and quota windows reported by the Codex app-server |
| Antigravity | Run `agy login` with a CLI supporting `agy usage --json` | Gemini group quotas (preferred by default) |
| Gemini CLI | Run `gemini` and sign in with Google | Code Assist plan and model quotas |

Right-click the menu bar icon to prefer Gemini CLI. If the preferred source lacks quotas, the app falls back to the other. Because they may use different accounts, check the plan badge and the source shown in the expanded row. Sign in again with Gemini CLI if its token expires.

## Use the menu bar

- **Left-click** the icon to open the panel. Percentages show quota **used**. The icon signals when any window reaches 90%.
- **Click a provider row** for exact reset times and a seven-day chart. Hover over a bar to inspect a day.
- **Expand Tokens** for a per-agent breakdown (Codex, Gemini CLI, Antigravity, Claude Code, WorkBuddy, CodeBuddy, Pi, AtomCode, DeepSeek Harness, OpenCode, Hermes, and more—see [docs/agents.md](docs/agents.md)). Local counts cover today and the previous six calendar days in your local time zone and may span accounts; quotas, bills, and device-local token totals can differ.
- **Refresh** with the button or `⌘R`. Right-click or Control-click the icon for Settings and Quit. Choose manual refresh or 5, 15 (default), 30, or 60 minutes. Startup still triggers one refresh.
- **CLI not found?** The app does not load shell aliases and searches standard Homebrew and user binary directories. See [src/Core/Providers.swift](src/Core/Providers.swift) for the exact search order.

## Data, privacy, and development

The app reads local logs that may include conversation text, parses them locally, keeps usage data in memory, and never uploads transcripts. Subscription checks use installed CLIs or a direct Google request with an existing Gemini CLI access token. See [Privacy](PRIVACY.md), [Sources & Counting Rules](docs/agents.md), and [Security](SECURITY.md).

Built with SwiftUI, AppKit, and system SQLite. Run `make check test` for local checks.

[Development](docs/development.md) · [Contributing](CONTRIBUTING.md) · [Release Checklist](docs/releasing.md) · [Changelog](CHANGELOG.md)

Independent project. Code is licensed under [Apache-2.0](LICENSE). Provider marks are covered separately in [NOTICE](NOTICE).
