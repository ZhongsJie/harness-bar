# Harness Bar

[![macOS 14+](https://img.shields.io/badge/macOS-14%2B-000000?logo=apple&logoColor=white)](packaging/Info.plist)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](Package.swift)
[![CI](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml/badge.svg)](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

[English](README.en.md) · 简体中文

轻量原生 macOS 菜单栏工具：随时查看 **Codex 与 Gemini 的订阅额度与重置时间**，以及这台 Mac 上多个本地 Coding Agent 今日和最近 7 天的 Token 用量。

- **零第三方 Swift 依赖**：基于 SwiftUI、AppKit 与系统 SQLite 构建，无常驻后台端口、无遥测上报。
- **开箱即用**：支持 macOS 14 及以上版本，自动跟随系统浅色/深色外观与语言（简体中文 / 英文）。

[功能截图](#功能一览) · [安装与配置](#安装与配置) · [统计口径](docs/agents.md) · [隐私说明](PRIVACY.md) · [开发与测试](docs/development.md) · [贡献指南](CONTRIBUTING.md)

## 功能一览

| 订阅额度总览（浅色） | 窗口详情与 7 日趋势（深色） | 多 Agent 本地 Token 明细（深色） |
| :---: | :---: | :---: |
| <img src="docs/overview.png" width="260" alt="浅色总览：Codex 与 Gemini 的 5 小时/每周额度、重置倒计时和本机 Token 合计"> | <img src="docs/details.png" width="260" alt="深色详情：展开订阅行查看各窗口精确重置时间与 7 日柱状图"> | <img src="docs/agents.png" width="260" alt="深色多 Agent 明细：展开 Token 栏查看 Codex、Gemini、Claude Code、OpenCode、Pi 等客户端的今日和 7 日用量"> |
| 一眼查看各窗口已用百分比、重置倒计时与本机 Token 合计；任一窗口达 90% 时菜单栏图标提示 | 点击任意订阅行展开各窗口精确重置时间、来源标识与近 7 日每日柱状图 | 点击底部 Token 栏原位展开各本地客户端的今日与 7 日用量，点击单行查看对应趋势 |

> 以上截图均由测试合成数据生成，不含真实账号信息。

## 先分清两类数字

| 想了解什么 | 看哪里 | 数据来自哪里 |
| --- | --- | --- |
| 账号用了多少订阅额度 | Codex、Gemini 行的百分比 | 当前客户端账号返回的限额窗口，百分比越高表示用得越多 |
| 哪个 Agent 消耗了多少 Token | 展开底部 Token 栏 | 本机日志和用量数据库，按本地时区统计今天及前六个自然日 |

两者的时间窗口和账号范围可能不同。应用不会从 Token 总量推算剩余额度或费用。只想看本机用量时，无需为了本应用额外登录；启动和刷新仍会尝试读取已配置的订阅来源。

## 安装与配置

### 从源码运行

在含有 `Package.swift` 的原生 Swift 版本仓库根目录运行。推荐使用 Xcode 26 或更新版本，目标系统可低至 macOS 14。

```sh
make run
```

图标出现在菜单栏，应用没有 Dock 图标。要制作可拖拽安装的 DMG，运行 `make package`。首次打包需要 Python 3、venv、pip 和网络，构建依赖安装在项目的 `.build/dmg-env` 中。

### 从构建产物安装

在 GitHub Actions 的 **macOS** 工作流中选择对应 Swift 版本的成功构建，下载并解压 `HarnessBar-macOS`。在解压目录校验与本机架构匹配的文件。自行打包时，先进入 `release/`。

```sh
shasum -a 256 -c "HarnessBar-$(uname -m).dmg.sha256"
```

看到 `OK` 后打开 DMG，将 Harness Bar 拖入「应用程序」。更新时先退出已有版本。当前产物为本地临时签名，未经 Apple 公证，macOS 可能阻止启动。请使用可信来源，或自行构建。卸载时退出应用并将其移入废纸篓，Agent 自身的登录和日志会保留。

### 连接订阅

只配置你实际使用的客户端。登录操作在相应的官方 CLI 中完成。

| 来源 | 准备工作 | 说明 |
| --- | --- | --- |
| Codex | 运行 `codex login`，选择 ChatGPT 登录 | 通过 Codex app-server 读取套餐及额度 |
| Antigravity | 运行 `agy login`，确认支持 `agy usage --json` | 默认的 Gemini 额度来源，读取 Gemini 模型组 |
| Gemini CLI | 运行 `gemini` 并使用 Google 账号登录 | 读取 Code Assist 套餐及模型额度，登录过期时需重新登录 |

右键点击图标，在「设置」中可优先选择 Gemini CLI。若首选来源没有可用额度，程序会尝试另一来源。两者可能登录不同账号，请看面板上的套餐名和详情中的来源。两个来源的百分比不会相加。

## 日常操作

- **左键**打开用量面板。任一订阅窗口用量达到 90% 时，菜单栏标记右侧变为感叹号。
- **点击订阅行**查看各窗口的重置时间与七日趋势。悬停柱形查看当天数字。
- **点击 Token 栏**在原位展开或收起客户端列表。点击有记录的客户端查看趋势。支持 Codex、Gemini CLI、Antigravity、Claude Code、WorkBuddy、CodeBuddy、Pi、AtomCode、DeepSeek Harness、OpenCode、Hermes 等，详见[完整来源表](docs/agents.md)。
- **刷新按钮或 ⌘R**立即刷新。默认每 15 分钟刷新，也可选手动、5、30 或 60 分钟。手动模式仍在启动时读取一次。
- **右键或 Control 单击图标**打开设置和退出菜单。点击面板外部可关闭面板。

## 常见问题

**终端能运行 CLI，菜单栏却找不到？** 应用不加载 Shell 别名。它按顺序搜索 `/opt/homebrew/bin`、`/usr/local/bin`、`~/.local/bin`、`~/.npm-global/bin`、`~/.bun/bin`、`/Applications/Codex.app/Contents/Resources`、`/usr/bin` 和 `/bin`。用 `command -v codex` 或 `command -v agy` 核对路径。

**有本机用量却没有套餐？** 展开订阅行查看提示，确认相应 CLI 的账号、网络和登录状态。只有 API Key 时可能没有订阅额度。不要将账号文件或命令原始输出贴到 Issue。

**总量与其他工具不一致？** 跨设备使用、缓存字段、日志清理和会话复制都会影响结果。DeepSeek Harness 的压缩记录需要本机有 `zstd`。详见[统计口径与限制](docs/agents.md)。

## 项目与社区

基于 SwiftUI、AppKit 和系统 SQLite，无第三方 Swift 包。[开发指南](docs/development.md)包含架构、测试、性能复测和构建流程。

[贡献指南](CONTRIBUTING.md) · [隐私说明](PRIVACY.md) · [安全报告](SECURITY.md) · [发布检查](docs/releasing.md) · [变更记录](CHANGELOG.md)

项目代码采用 [Apache-2.0](LICENSE) 开源许可。第三方服务标识的来源和归属见 [NOTICE](NOTICE)。Harness Bar 是独立项目。
