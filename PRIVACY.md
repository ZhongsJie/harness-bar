# 数据与隐私 · Privacy

Harness Bar reads local usage records and checks account quotas. Conversation files are parsed locally. Subscription checks may contact providers through their CLIs or the Google API. Live tests and screenshots may expose usage data. Do not attach raw logs, credentials or private screenshots to public reports.

## 什么时候读取数据

应用启动时、点击刷新时，以及自动刷新定时器触发时读取。默认间隔 15 分钟。选择手动可关闭定时器，启动时的读取仍会执行。应用没有单独的「只读本机」开关。退出应用可停止后续刷新。

## 数据流向

| 功能 | 读取或发送的内容 | 保留方式 |
| --- | --- | --- |
| 本机 Token | 读取[约定目录](docs/agents.md)中的会话文件、只读 SQLite 数据库和压缩记录。会话文件中可能有对话、代码和工具输出 | 解析过程会在内存中接触完整记录。缓存保留文件路径、时间、大小、计数、去重标识和部分额度信息，退出时释放 |
| Codex | 启动本机 `codex app-server`，经标准输入输出请求账号和额度 | 面板使用套餐、用量、时间等字段。网络和登录由 CLI 处理 |
| Antigravity | 调用本机 `agy usage --json` | 读取 Gemini 模型组和限额。网络和登录由 CLI 处理 |
| Gemini CLI | 读取 `~/.gemini/oauth_creds.json` 内有效的访问令牌，向 `cloudcode-pa.googleapis.com` 发送授权头、客户端元数据及额度查询所需的项目标识 | 使用临时 URL 会话，拒绝重定向。应用不交换刷新令牌、不改写登录文件 |
| 偏好设置 | 自动刷新间隔和 Gemini 来源偏好 | 保存在 macOS 用户默认设置中。系统另行管理菜单栏位置 |

应用自身没有遥测上报、对话上传、常驻监听端口或 Hook 安装逻辑。CLI 是独立程序，可能按照其自身配置访问网络、维护缓存或更新登录状态。请确认[搜索路径](src/Core/Providers.swift)内的 CLI 来自可信安装。DeepSeek Harness 解压使用本机 `zstd` 子进程。

本机计数可以包含多个账号。即使没有订阅连接，已有本地记录仍可参与统计。卸载 Harness Bar 不会清理第三方客户端的账号、日志或数据库。

## 测试和分享

默认测试使用合成样例。显式设置 `HARNESS_LIVE=1` 会访问本机数据和服务，并可能在终端打印套餐、额度和用量。真实数据截图写入 Git 忽略的 `release/screenshots/`。分享截图前检查账号、用量、路径和背景窗口。不要将密钥、OAuth 文件、原始命令响应或真实会话作为测试样例。

实现入口为 [Providers.swift](src/Core/Providers.swift)、[Gemini.swift](src/Core/Gemini.swift)、[Tokens.swift](src/Core/Tokens.swift) 和 [LocalUsage.swift](src/Core/LocalUsage.swift)。发现敏感数据泄露请参考[安全报告流程](SECURITY.md)。
