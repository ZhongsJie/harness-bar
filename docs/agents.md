# 多 Agent 统计

点击首页底部的 Token 栏查看各客户端的今日和近七日用量，点击一行查看每日趋势，悬停数值查看完整计数。再次点击底栏返回订阅页。应用按本机时区统计当日及前六个自然日，每次刷新重新检查数据位置。

“近 7 天未发现用量记录”表示找到了目录，但窗口内没有可识别的正数用量。目录可能在卸载后残留。未读到的数据不会被估算。只有原始用量能参与合计，各服务的百分比独立展示。

| 客户端 | 本地来源 | 计数规则 |
| --- | --- | --- |
| Codex | `~/.codex/{sessions,archived_sessions}` | 按 token_count 的本次总量计入，连续相同累计值跳过 |
| Gemini CLI | `~/.gemini/tmp/*/chats` | 使用消息总量，缺失时累加输入、输出、思考与工具字段 |
| Antigravity | `~/.gemini/antigravity-cli/brain` | 仅用 transcript.jsonl，Gemini 模型归入 Gemini，Claude/GPT 模型单列。按会话和步骤去重 |
| Claude Code | `~/.claude/projects` | 排除标注为第三方或 SDK 的入口。助手消息的输入、输出、缓存创建及缓存读取。相同消息 ID 取最大的计数 |
| WorkBuddy、WorkBuddy AI | `~/.workbuddy/projects`、`~/.workbuddy-ai/projects` | 按工具调用或助手消息读取总量，按 messageId 去重。只显示未过期的最近模型额度快照 |
| CodeBuddy | `~/.codebuddy/projects` | 仅识别与 WorkBuddy 兼容的消息结构，空会话不会生成数据 |
| Pi | `~/.pi/agent/sessions` | 助手与压缩记录的 totalTokens，缺失时累加输入、输出和缓存 |
| AtomCode | `~/.atomcode/sessions` | 读取 events 中的 usage 与旧 JSONL，prompt 加 completion，不再叠加 cached |
| DeepSeek Harness | `~/.dsh/sessions` | 同目录优先 v4，只取 assistant/message 的 inputTokens 与 outputTokens。需安装 Homebrew zstd，单个会话解压上限 128 MiB |
| OpenCode | `~/.local/share/opencode/opencode.db` 与 storage/message | 读取新旧助手消息，累计输入、输出、推理和缓存，按消息 ID 去重 |
| Hermes | `~/.hermes/state.db` | 读取 sessions 的输入、输出和缓存。没有逐条用量时，整个会话按开始日期归属，跨日会有偏差 |

只读取 Agent 自身的记录，不扫描第三方聚合工具的安装目录和用量缓存。缺少入口字段的原生日志仍计入。仅凭日志无法判断所有底层网络代理。不同客户端的统计口径可能不同，跨客户端转发、复制、分叉和历史清理都会影响数字，合计不代表账单或唯一请求数。

新来源只读取约定路径，不修改客户端配置。SQLite 以只读方式打开。解压 DeepSeek 记录时通过本机 zstd 管道传递数据。缓存位于内存，包含文件元信息、去重标识、时间、用量和可能的额度快照。不会保存对话正文。
