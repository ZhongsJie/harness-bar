# 变更记录 · Changelog

All notable changes to Harness Bar will be documented in this file.

## [Unreleased]

### Added

- Open-source documentation (`README.md`, `README.en.md`, `PRIVACY.md`, `SECURITY.md`, `CONTRIBUTING.md`, `docs/development.md`, `docs/releasing.md`) and GitHub issue/PR templates.
- Synthetic multi-agent capability screenshots in `docs/` (`overview.png`, `details.png`, `agents.png`).

## [1.0.0] - 2026-12-20

### Added

- Native macOS 14+ menu bar app built with SwiftUI, AppKit (`NSPopover`, `NSStatusItem`), and system SQLite with zero third-party Swift packages.
- Subscription quota monitoring for **Codex** (`codex app-server`) and **Gemini** (Antigravity `agy usage --json` and Gemini CLI Code Assist).
- Expandable provider detail cards with reset countdowns, exact reset times, and 7-day local token trend charts.
- Local multi-agent token breakdown supporting Codex, Gemini CLI, Antigravity (Claude/GPT), Claude Code, WorkBuddy, WorkBuddy AI, CodeBuddy, Pi, AtomCode, DeepSeek Harness, OpenCode, and Hermes.
- Automatic system language support (English and Simplified Chinese), light/dark appearance, high-usage menu bar warning indicator (≥ 90%), and configurable refresh intervals (manual, 5, 15, 30, 60 minutes).
- Local DMG packaging (`make package`) with SHA-256 checksums and automated verification (`packaging/verify.sh`), plus GitHub Actions macOS CI.
