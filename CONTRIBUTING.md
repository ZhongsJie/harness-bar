# 贡献指南 · Contributing

Issues and pull requests are welcome in English or Chinese. Use synthetic data, describe the behavior change and include the checks you ran. See [development](docs/development.md) for build commands and [security](SECURITY.md) for private reports.

## 开始之前

1. 在含有 `Package.swift` 的原生 Swift 分支上创建主题分支。先搜索已有 Issue 和 PR，避免重复工作。
2. 阅读[开发指南](docs/development.md)与[数据口径](docs/agents.md)。如计划新增账号来源、权限、联网请求或依赖，建议先说明用途及替代方案。
3. 每个 PR 聚焦一个可独立验证的改动。描述用户看得到的变化和已知限制。

## 按改动类型验证

| 改动 | 建议附带的验证 |
| --- | --- |
| 新增 Agent | 列出原生路径、时间字段、用量单位、去重键、缓存口径和缺失数据行为。只用虚构记录，覆盖重复、过期、截断、来源排除和空目录 |
| 订阅读取 | 覆盖未登录、CLI 不存在、响应缺字段、异常额度、超时和来源回退。不要请求与额度无关的数据 |
| 界面 | 同步中英文资源，检查深浅色、长数字、空状态、键盘操作、展开收起及减少动态效果。用模拟数据截图 |
| 性能 | 描述数据规模与测试方法，分别报告首次读取、缓存刷新和进程内存，比较相同输入的计数 |
| 打包 | 执行 `make package`，核对挂载后的应用、签名、资源、拖拽目标和校验文件 |

## 提交前

首次克隆仓库建议启用本地 Git Hooks（二选一）：

- **零依赖原生 Hook**（包含 `pre-commit`、`commit-msg` 和 `pre-push`）：
  ```sh
  make hooks
  ```
- **使用 [pre-commit](https://pre-commit.com/) 框架**（配置见 [.pre-commit-config.yaml](.pre-commit-config.yaml)，若此前运行过 `make hooks` 需先执行 `git config --unset-all core.hooksPath`）：
  ```sh
  pre-commit install
  ```

提交前也可手动执行：

```sh
make format
make check test
git diff --check
```

界面改动在图形登录环境中运行 `HARNESS_UI=1 make test`。完整 CI 命令见[开发指南](docs/development.md)。未运行的检查请在 PR 中说明。文档改动请逐个核对命令、路径、截图和链接。

请勿提交真实会话、数据库、访问令牌、个人路径、构建产物或未经脱敏的截图。新标识需记录来源和适用条款，参见 [NOTICE](NOTICE)。项目代码采用 [Apache-2.0](LICENSE)。
