# 开发与测试

[项目首页](../README.md) · [贡献指南](../CONTRIBUTING.md) · [发布检查](releasing.md)

## 环境与构建

使用 macOS、完整的 Xcode 26 或更新版本和配套 Swift 工具链。最低运行目标为 macOS 14。构建时需要支持 `glassEffect` 的 SDK。SwiftPM 没有外部包依赖，SQLite 使用系统库。首次创建 DMG 还需要 Python 3、venv、pip 和网络。

```sh
xcodebuild -version
swift --version
xcrun swift-format --version
make check test
make run
```

`make run` 启动实际应用，会读取本机数据和查询订阅。应用启动后在菜单栏寻找 H 图标，右键退出。测试无需先启动应用。

| 命令 | 用途 |
| --- | --- |
| `make format` | 格式化 Swift 包、应用、测试及图标和安装页绘制代码 |
| `make check` | Swift 格式检查、警告视为错误的构建、Shell 与 Hook 语法、`Info.plist` / 多语言资源校验及文档链接检查 |
| `make test` | 执行 XCTest，默认跳过需要图形会话和真实账号的测试 |
| `make hooks` | 启用仓库自带的 `.githooks/`（提交前格式/隐私/链接校验、提交信息校验与推送前 `make check test`）；也提供 [.pre-commit-config.yaml](../.pre-commit-config.yaml) 供 `pre-commit` 用户使用 |
| `HARNESS_UI=1 make check test package` | 在图形登录会话中复现 [CI](../.github/workflows/ci.yml) 的验证流程 |
| `make icon` | 重新生成并覆盖受版本控制的 `packaging/AppIcon.icns` |
| `make package` | 编译 Release、创建 DMG 和 SHA-256 文件，并挂载校验 |

打包脚本在 `.build/dmg-env` 创建独立环境，使用 [build.sh](../packaging/build.sh) 固定的 dmgbuild、ds_store 和 mac_alias 版本。调整版本后请用新的构建环境验证。[ci.yml](../.github/workflows/ci.yml) 负责每次推送与 PR 的文档、脚本、编译、测试和 DMG 产物验证；推送 `v*` 标签时由 [release.yml](../.github/workflows/release.yml) 校验版本号并自动发布 GitHub Release。

## 代码导航

- [StatusMenu](../src/App/StatusMenu.swift) 管理 `NSStatusItem` 与右键 `NSMenu`。状态栏实现参考 [CodexBar](https://github.com/steipete/CodexBar/blob/main/Sources/CodexBar/StatusItem/StatusItemController.swift) 和 [MonitorControl](https://github.com/MonitorControl/MonitorControl/blob/main/MonitorControl/Support/AppDelegate.swift)。
- [UsagePopover](../src/App/UsagePopover.swift) 使用 `NSPopover` 和 `NSHostingController` 自动跟随内容高度。系统负责定位、外观和外部点击关闭。[Motion](../src/App/Motion.swift) 在 macOS 26 起使用原生玻璃背景，旧系统保留标准按钮。
- [Dashboard](../src/App/HarnessBar.swift) 在主线程发布状态，防止刷新重叠。刷新并发读取两类本机统计及服务报告。[Breakdown](../src/App/Breakdown.swift) 负责多 Agent 列表。
- [Providers](../src/Core/Providers.swift) 和 [Gemini](../src/Core/Gemini.swift) 处理 CLI 与 Google 额度。CLI 子进程设有 25 秒终止计时，Gemini 输出和 Codex 未分帧缓冲分别限制为 8 MiB。
- [Ledger](../src/Core/Tokens.swift) 和 [LocalLedger](../src/Core/LocalUsage.swift) 按文件大小、修改时间复用内存缓存。变更文件会重新解析。新增字段时同步更新[统计口径](agents.md)和[隐私说明](../PRIVACY.md)。

## 截图与真实账号测试

在图形登录会话中用合成数据生成中英文 README 截图。英文图放在 `docs/`，中文图放在 `docs/zh-CN/`。截图使用测试宿主的背景，实际系统弹窗外观随 macOS 变化。

```sh
for locale in en-CN zh-Hans-CN; do
  HARNESS_TEST_LOCALE="$locale" HARNESS_LIVE=0 HARNESS_UI=1 HARNESS_SHOTS=1 swift test --filter PanelTests.testPanel || break
  dest=docs
  if [ "$locale" = zh-Hans-CN ]; then dest=docs/zh-CN; fi
  cp release/screenshots/"$locale"/{overview,details,agents}.png "$dest/"
done
```

- 设置 `HARNESS_TEST_LOCALE=zh-Hans-CN` 或 `en-CN` 且开启截图时，产物写入 `release/screenshots/<语言>/`。可用 `HARNESS_PREFER_GEMINI=1` 临时设置测试来源。
- `HARNESS_LIVE=1 make test` 会访问真实本机记录和账号，要求两类服务能返回额度。测试输出包含用量，禁止在公开 CI 中启用。
- 同时设置 `HARNESS_UI=1 HARNESS_SHOTS=1 HARNESS_LIVE=1` 会生成真实截图，仅保存在被忽略的 `release/screenshots/`。不要复制到公开文档。
- 测试进程若拿到零高度菜单图标，会使用临时窗口锚点测试原生弹窗。发布前仍需在真实菜单栏验证交互。

## 性能复测

```sh
mkdir -p .build
swiftc -parse-as-library -O src/Core/*.swift scripts/Benchmark.swift -o .build/usage-benchmark
/usr/bin/time -l .build/usage-benchmark
```

脚本仅访问本机日志与用量数据库，必要时调用 zstd，不请求订阅或打印账号用量。首次读取使用空的应用缓存，后两次复用缓存。脚本串行计时，真实应用并行读取。比较时固定输入、机器与编译参数，交替执行多轮，记录中位数和系统文件缓存状态。基准进程的峰值内存与常驻应用的内存分开报告。
