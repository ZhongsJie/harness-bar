# Harness Bar

在 macOS 菜单栏查看 Codex 和 Gemini 的订阅额度、下次重置时间与多 Agent 的本机 Token 用量。使用 SwiftUI、Foundation 和系统菜单栏组件，无第三方 Swift 包。支持 macOS 14 及以上。

<img src="docs/overview.png" width="380" alt="浅色用量总览示例"> <img src="docs/details.png" width="380" alt="深色七日用量示例">

上图使用示例数据。任一额度达到 90% 时，菜单栏 H 标记的右侧会变为感叹号。开启系统的“减少动态效果”可关闭过渡动效。服务图标来自官方客户端和官网，来源与授权范围见 [NOTICE](NOTICE)。

左键点击菜单栏图标打开用量面板。右键点击图标或按住 Control 点击，可在「设置」子菜单选择订阅来源和刷新间隔，或选择「退出 Harness Bar」。

界面随 macOS 语言选择简体中文或英文。其他语言使用英文。日期、时间和数值采用系统地区格式。

## 菜单栏实现

与 [CodexBar](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBar/StatusItem/StatusItemController.swift) 和 [MonitorControl](https://github.com/MonitorControl/MonitorControl/blob/main/MonitorControl/Support/AppDelegate.swift) 一样，使用 AppKit 的 `NSStatusItem` 和 `NSMenu`。图标设置固定的 autosaveName，方便系统记住用户调整的位置。

左键用 [NSPopover](https://developer.apple.com/documentation/appkit/nspopover) 展示可交互的 SwiftUI 内容。通过 `NSHostingController.preferredContentSize` 跟随内容尺寸变化，定位、背景、阴影和点按外部关闭由 AppKit 处理。刷新和 Token 按钮在 macOS 26 及以上使用系统玻璃样式，旧版使用标准按钮样式。额度条使用 `ProgressView`，七日图表保留自定义绘制。

## 安装

从 GitHub Actions 的 macOS 构建下载 HarnessBar-macOS 产物并解压，或在装有 Xcode 的 Mac 上运行 `make package`。打开与处理器架构匹配的 DMG，将 Harness Bar 拖入 Applications 后启动。镜像旁的 SHA-256 文件可用 `shasum -a 256 -c HarnessBar-arm64.dmg.sha256` 校验。

当前构建使用本地临时签名，未经 Apple 公证。下载后系统可能阻止启动。推荐自行从可信源码构建。退出后将应用移入废纸篓即可卸载，CLI 的账号和本地记录会保留。

## 连接账号

| 服务 | 准备工作 | 自动读取 |
| --- | --- | --- |
| Codex | 安装 Codex CLI，运行 `codex login` 并使用 ChatGPT 登录 | 通过 app-server 查询套餐和限额窗口 |
| Gemini · Antigravity | 安装支持 `agy usage --json` 的 Antigravity CLI 并运行 `agy login` | 获取 Gemini 模型组的 5 小时和每周额度。接口未提供套餐名时显示 Antigravity |
| Gemini CLI | 运行 `gemini` 并用 Google 账号登录 | 当 agy 不可用或设置中优先选择 Gemini CLI 时，读取 Code Assist 套餐和各模型额度。优先使用 Gemini CLI 但未取得额度时，回退到 agy 并显示其套餐。重新运行 gemini 可恢复登录 |

不同客户端可能登录不同账号，Google 两种来源的额度单独展示。通用网页订阅、API Key 账单和其他设备的 Token 不在统计范围内。请确认 CLI 位于 Homebrew、/usr/local/bin、~/.local/bin、~/.npm-global/bin 或 ~/.bun/bin 中。

点击菜单栏 H 图标打开总览。百分比表示已使用额度，旁边的倒计时取最近的重置时间。点击服务行查看各窗口详情和七日图表，悬停柱形查看具体数字。⌘R 立即刷新，右上角设置可选手动、5、15、30 或 60 分钟，默认 15 分钟。在设置中点击退出或按 ⌘Q。

## 全部 Agent

点击底部 Token 栏查看按客户端汇总的今日与七日统计。支持 Claude Code、WorkBuddy、Pi、AtomCode、DeepSeek Harness、OpenCode 和 Hermes 等本地记录。详见[数据源与统计口径](docs/agents.md)。

## 数据与隐私

- Codex 和 agy 由本机 CLI 自行处理登录和联网。Gemini CLI 路径只使用 ~/.gemini/oauth_creds.json 中有效的访问令牌，向 cloudcode-pa.googleapis.com 请求 loadCodeAssist 和 retrieveUserQuota，不刷新或改写凭据。该接口随客户端版本可能变化。
- 统计本地时区今天及前六天。Codex 汇总 ~/.codex/sessions 与 archived_sessions 下的 last_token_usage，跳过连续重复累计值。Gemini 汇总 ~/.gemini/tmp 的聊天记录以及 ~/.gemini/antigravity-cli/brain 的 Gemini 步骤输入、输出，不额外累加缓存读取。统计跨本机账号，可能受日志清理、复制、分叉或格式变化影响。
- 解析日志时会在本机读取包含对话的文件，只在内存缓存计数和去重所需的元数据。应用不上传对话、不开本地端口、不安装 Hook，不需要辅助功能权限。偏好保存在 macOS 用户默认设置中。

## 开发

使用带 swift-format 的 Xcode 及 Swift 6 工具链。运行 `make icon` 从 SwiftUI 源码生成应用图标，`make run` 开发，`make format` 格式化，`make check test package` 复现 CI。首次打包需安装 Python 3，并联网下载 dmgbuild 及其依赖到项目内的独立虚拟环境。产物写入 release/。图形登录环境下可运行 `HARNESS_UI=1 make test` 验证面板点击。加上 HARNESS_SHOTS=1 会更新 docs 中的示例截图。同时启用 HARNESS_LIVE=1 时，真实用量截图仅保存到 Git 忽略的 release/screenshots 下。真实账号测试默认关闭，已登录两个服务的开发者可运行 `HARNESS_LIVE=1 make test`，输出含用量数字，请勿公开原始日志。

参见 [贡献指南](CONTRIBUTING.md) 与 [Apache-2.0 许可证](LICENSE)。

## 本机性能复测

在项目根目录运行以下命令。它只读取本机 Agent 日志和用量数据库，不调用订阅 API，也不打印用量或账号信息。

```sh
mkdir -p .build
swiftc -parse-as-library -O src/Core/*.swift scripts/Benchmark.swift -o .build/usage-benchmark
/usr/bin/time -l .build/usage-benchmark
```

首次扫描使用空的应用缓存，后两次复用进程内缓存。为便于分项计时，两类读取器按顺序运行。实际应用会并发读取，系统文件缓存、日志写入和硬件都会影响结果。该命令的峰值内存只代表测试进程。要测量常驻开销，请另在活动监视器中查看 HarnessBar 及刷新时启动的 CLI 子进程。
