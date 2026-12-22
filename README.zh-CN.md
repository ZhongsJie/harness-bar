<div align="center">

# Harness Bar

**轻量级原生 macOS 菜单栏工具 —— 实时掌握 AI 订阅额度、重置倒计时与多 Coding Agent 本地 Token 消耗**

[![macOS 14+](https://img.shields.io/badge/macOS-14%2B-000000?style=flat-square&logo=apple&logoColor=white)](packaging/Info.plist)
[![Swift 5.9+](https://img.shields.io/badge/Swift-5.9%2B-F05138?style=flat-square&logo=swift&logoColor=white)](Package.swift)
[![Zero Dependencies](https://img.shields.io/badge/Dependencies-0-2ea44f?style=flat-square)](Package.swift)
[![CI](https://img.shields.io/github/actions/workflow/status/ZhongsJie/harness-bar/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/ZhongsJie/harness-bar/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square)](LICENSE)

[English](README.md) · 简体中文

[核心特性](#核心特性) · [界面预览](#界面预览) · [支持列表](#支持的订阅与客户端) · [安装与快速开始](#安装与快速开始) · [架构与隐私](#架构与隐私) · [开发指南](#开发与测试) · [常见问题](#常见问题)

</div>

---

**Harness Bar** 是一款专为 macOS 打造的原生菜单栏应用，基于 SwiftUI、AppKit 与系统 SQLite 构建，**零第三方 Swift 依赖**。它让你无需反复切换终端或网页，即可随时查看 **Codex 与 Antigravity 的订阅限额与重置时间**，并聚合统计本机 **10+ 主流 Coding Agent** 今日及近 7 天的本地 Token 消耗趋势。

## 界面预览

| 订阅用量总览（浅色） | Codex 用量详情（深色） | 各客户端本机 Token 用量（深色） |
| :---: | :---: | :---: |
| <img src="docs/zh-CN/overview.png" width="265" alt="浅色总览：Codex 与 Antigravity 的 5 小时/每周额度、重置倒计时和本机 Token 合计"> | <img src="docs/zh-CN/details.png" width="265" alt="深色详情：展开订阅行查看各窗口精确重置时间与 7 日柱状图"> | <img src="docs/zh-CN/agents.png" width="265" alt="深色多 Agent 明细：展开 Token 栏查看 Codex、Antigravity、Claude Code、OpenCode、Pi 等客户端的今日和 7 日用量"> |
| 查看 5 小时和每周额度的已用比例、下次重置倒计时，以及今日和近 7 天的本机 Token 合计。 | 点击 Codex 查看两个窗口的重置时间和每日 Token 用量。虚线标出近 7 天的日均用量。 | 展开 **Token** 对比各客户端今日和近 7 天的用量。点击任一行查看该客户端的每日趋势。 |

> 截图使用测试合成数据生成，不含任何真实账号或隐私信息。

## 核心特性

- **实时订阅额度与高水位提醒**：直观展示 5 小时 / 每周等限额窗口的已用百分比与重置倒计时；当任一窗口用量达到 **90%** 时，菜单栏图标自动切换为告警样式。
- **面板内一键登录与自动同步**：检测到 CLI 未登录或凭证过期时，可直接点击面板中的 **去登录** 按钮，自动拉起终端执行官方登录命令，并在后台轮询直至认证生效后自动刷新展开。
- **多 Coding Agent 本地用量聚合**：自动发现并统计本机多个 AI 编程工具的今日与近 7 日 Token 消耗，支持按天交互悬停查看占比、日均值与峰值标记。
- **原生 macOS 质感与低开销**：无 Dock 图标（`LSUIElement`），在 macOS 26 上采用原生 Liquid Glass 材质，在 macOS 14–15 上自动回退为系统毛玻璃材质；原生适配浅色/深色外观、简体中文/英文与「减弱动态效果」。
- **零依赖、纯本地解析、零遥测**：不引入任何第三方 Swift 包，不监听本地端口，不上报任何遥测或对话内容。

## 理解两类统计数据

为了避免混淆，Harness Bar 严格区分两类独立的数据来源：

| 维度 | 展示位置 | 数据来源与语义 |
| :--- | :--- | :--- |
| **订阅额度百分比** | 面板顶部各订阅行（5h / Weekly 等） | 来自官方账号接口或官方 CLI 返回的限额窗口；百分比表示**已用比例**，越高说明剩余额度越少 |
| **本地 Token 统计** | 底部 **Token** 汇总栏与展开明细 | 从本机日志与只读 SQLite 数据库解析，按**本地时区**统计今日及前 6 个自然日（共 7 天）的原始 Token 总量 |

> 两类数据的时间窗口与账号范围可能不同。应用**不会**用本地 Token 总量去推算订阅剩余额度或账单费用；即使不连接任何订阅账号，本机已有日志的客户端依然会正常参与 Token 统计。

## 支持的订阅与客户端

### 订阅额度来源

| 服务 | 数据获取方式 | 登录命令 | 说明 |
| :--- | :--- | :--- | :--- |
| **Codex** | 优先通过 `~/.codex/auth.json` 直连额度接口，缺失或异常时自动回退至 `codex app-server` | `codex login` | 展示套餐等级（Plus / Pro 等）及 5h、Weekly 等限额窗口 |
| **Antigravity** | 调用本机 `agy usage --json` 读取 Gemini 模型组限额 | `agy login` | 展示套餐等级及各窗口已用比例与重置时间 |

> 注：底层仍保留了 Gemini CLI（`~/.gemini/oauth_creds.json`）的只读集成逻辑，当前版本 UI 默认仅展示 Codex 与 Antigravity。

### 本地 Token 统计客户端

应用会在刷新时自动探测以下本机客户端目录（仅读取存在的数据源，不修改任何配置）：

| 客户端 | 读取位置 | 存储格式 |
| :--- | :--- | :--- |
| **Codex** | `~/.codex/{sessions,archived_sessions}` | JSONL |
| **Antigravity** | `~/.gemini/antigravity-cli/brain` | JSONL（自动区分 Gemini 与 Claude/GPT 模型） |
| **Claude Code** | `~/.claude/projects` | JSONL（自动过滤第三方代理入口，按消息 ID 去重） |
| **WorkBuddy / WorkBuddy AI** | `~/.workbuddy/projects`、`~/.workbuddy-ai/projects` | JSONL（附带未过期局部额度快照） |
| **CodeBuddy** | `~/.codebuddy/projects` | JSONL |
| **Pi** | `~/.pi/agent/sessions` | JSONL |
| **AtomCode** | `~/.atomcode/sessions` | `.events` / JSONL |
| **DeepSeek Harness** | `~/.dsh/sessions` | `.jsonl.zstd`（需本机安装 Homebrew `zstd`） |
| **OpenCode** | `~/.local/share/opencode` | 只读 SQLite（`opencode.db`）+ JSON |
| **Hermes** | `~/.hermes/state.db` | 只读 SQLite（按会话开始日期归属） |

> 完整的字段提取规则、去重策略与统计边界详见 [docs/agents.md](docs/agents.md)。

## 安装与快速开始

### 系统要求

- **运行环境**：macOS 14.0 (Sonoma) 及以上（Apple Silicon / Intel）
- **源码构建**：Swift 5.9+（推荐使用 Xcode 26 或更新版本）
- **可选依赖**：如需统计 DeepSeek Harness 的 `.zstd` 压缩会话日志，请通过 Homebrew 安装 `zstd`（`brew install zstd`）

### 方式一：下载预构建 DMG（推荐）

1. 前往 GitHub Actions 的 **macOS** 工作流，选择最新成功的构建并下载 `HarnessBar-macOS` 产物包。
2. 解压后校验 SHA-256 校验和：

```sh
shasum -a 256 -c "HarnessBar-$(uname -m).dmg.sha256"
```

3. 确认输出 `OK` 后，先退出旧版应用，双击打开 DMG 并将 **Harness Bar** 拖入「应用程序」。

> 当前构建产物使用本地 ad-hoc 签名，尚未经过 Apple 公证，首次打开时 macOS Gatekeeper 可能会拦截。请仅从可信构建获取，或在本地自行编译。卸载时退出应用并移入废纸篓即可，不会影响任何 Agent 的账号与日志。

### 方式二：从源码运行或打包

```sh
git clone https://github.com/ZhongsJie/harness-bar.git
cd harness-bar

# 直接编译并运行（启动后图标位于菜单栏，无 Dock 图标）
make run
```

如需在本地打包可拖拽安装的 DMG（输出至 `release/`，首次打包需 Python 3、`venv`、`pip` 与网络以创建 `.build/dmg-env`）：

```sh
make package
```

### 连接订阅账号

只需配置你实际使用的工具：

- **面板内一键登录**：点击未登录行右侧的 **去登录** 按钮，终端会自动执行 `codex login` 或 `agy login`，登录完成后应用会自动识别并刷新。
- **手动登录**：在终端运行 `codex login`（选择 ChatGPT 登录）或 `agy login`，随后按 `⌘R` 刷新即可。

## 日常操作与快捷键

| 操作 | 行为 |
| :--- | :--- |
| **左键点击菜单栏图标** | 打开 / 收起悬浮用量面板 |
| **右键 / `Control` + 左键点击图标** | 打开设置（自动刷新频率：手动 / 5 / 15 / 30 / 60 分钟）与退出菜单 |
| **点击订阅行** | 原位展开各窗口精确重置时间、CLI 来源与 7 日趋势图 |
| **点击底部 Token 栏** | 原位展开 / 收起所有本地客户端的今日与 7 日用量明细 |
| **悬停柱状图单日柱体** | 查看当日精确 Token 数量与 7 日占比 |
| **`⌘R`** | 立即手动刷新（面板激活时） |
| **`Esc` 或点击面板外部** | 关闭面板 |

> 默认每 **15 分钟**自动刷新一次；选择「手动」可关闭定时器，但应用启动时仍会执行一次初始读取。

## 架构与隐私

### 模块划分

```text
src/
├── Core/                 # 纯业务逻辑与数据采集层（无 UI 依赖）
│   ├── Providers.swift   # Codex 直连 + CLI JSON-RPC、Antigravity CLI、有界缓冲与进程回收
│   ├── Gemini.swift      # Gemini CLI 只读 OAuth 额度查询与项目缓存
│   ├── LogScan.swift     # 阻塞 I/O 卸载、行边界扫描与 Antigravity 单遍共享缓存
│   ├── Tokens.swift      # Codex / Gemini / Antigravity 主账本与时区感知缓存
│   └── LocalUsage.swift  # 多客户端本地日志、zstd 解压与只读 SQLite WAL 指纹缓存
└── App/                  # 原生 macOS 菜单栏界面层（SwiftUI + AppKit）
    ├── HarnessBar.swift  # 应用入口、Dashboard 状态管理与主面板视图
    ├── UsagePopover.swift# 无边框悬浮玻璃面板、自适应高度与焦点关闭管理
    ├── StatusMenu.swift  # 菜单栏图标、90% 告警状态与右键设置菜单
    ├── Breakdown.swift   # 多 Agent 本地用量明细列表
    ├── Motion.swift      # 7 日柱状图、额度进度条与骨架屏微光动效
    └── ProviderLogo.swift# 品牌图标与 macOS 应用图标裁剪
```

### 性能与安全设计

- **低开销增量缓存**：按文件修改时间、体积与当前时区缓存解析结果；SQLite 数据库结合主库与 `-wal` 文件指纹（读写前后一致性校验）避免重复查询；Antigravity 目录由主账本与本地账本共享单遍扫描。
- **严格的进程与内存边界**：所有外部子进程（`codex`、`agy`、`zstd`）均施加 25 秒超时保护、输出字节上限（CLI 8 MiB / `zstd` 128 MiB）、`SIGPIPE` 防护与退出回收。
- **本地优先、隐私透明**：SQLite 以 `SQLITE_OPEN_READONLY` + `PRAGMA trusted_schema=OFF` 打开；应用不保存对话正文、不修改第三方客户端配置、不监听任何端口、无任何遥测。详见 [PRIVACY.md](PRIVACY.md) 与 [SECURITY.md](SECURITY.md)。

## 开发与测试

```sh
make hooks    # 启用仓库内置 pre-commit / commit-msg / pre-push 钩子
make check    # 运行 swift-format 严格检查、警告即错误编译、Shell/Plist/文档链接校验
make test     # 运行单元测试（-warnings-as-errors）
make format   # 自动格式化全部 Swift 代码
```

更多关于 UI 测试、真实环境冒烟测试（`HARNESS_LIVE=1`）、性能基准（`scripts/Benchmark.swift`）与发版流程的说明，请参考：

- [开发指南](docs/development.md)
- [贡献指南](CONTRIBUTING.md)
- [发布检查清单](docs/releasing.md)
- [变更日志](CHANGELOG.md)

## 常见问题

<details>
<summary><strong>终端里可以运行 <code>codex</code> / <code>agy</code>，为什么菜单栏提示找不到？</strong></summary>

GUI 应用不会加载交互式 Shell 的别名（alias）或 `~/.zshrc`。Harness Bar 会按固定顺序搜索：`/opt/homebrew/bin`、`/usr/local/bin`、`~/.local/bin`、`~/.npm-global/bin`、`~/.bun/bin`、`/Applications/Codex.app/Contents/Resources`、`/usr/bin` 与 `/bin`（详见 [src/Core/Providers.swift](src/Core/Providers.swift)）。请在终端执行 `command -v codex` 或 `command -v agy` 确认可执行文件位于上述目录之一。

</details>

<details>
<summary><strong>能看到本地 Token 用量，但订阅行没有显示额度？</strong></summary>

展开订阅行查看具体状态提示，确认对应 CLI 已登录且网络正常。如果仅使用 API Key 而非订阅账号（例如 Codex 未通过 ChatGPT 登录），官方接口不会返回订阅额度窗口。提交 Issue 时请**切勿**粘贴账号凭证文件或完整命令原始输出。

</details>

<details>
<summary><strong>统计的 Token 总量与其他工具或账单不一致？</strong></summary>

跨设备使用、不同客户端对缓存 Token 的计入方式、会话清理或代理转发都会导致差异。如果使用 DeepSeek Harness，请确认已安装 Homebrew `zstd`。完整口径说明见 [docs/agents.md](docs/agents.md)。

</details>

## 许可证与声明

- 项目源代码基于 [Apache License 2.0](LICENSE) 开源。
- 第三方服务品牌标识的来源与归属声明见 [NOTICE](NOTICE)。
- Harness Bar 为独立开源项目，与 OpenAI、Google、Anthropic 等服务提供商无官方关联。
