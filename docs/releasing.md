# 发布检查 · Release Checklist

[项目首页](../README.md) · [开发与测试](development.md) · [贡献指南](../CONTRIBUTING.md)

发布新版本或打 Tag 前，在干净的 macOS 图形登录环境中按以下顺序核对。

## 1. 版本与文档

- [ ] 更新 [packaging/Info.plist](../packaging/Info.plist) 中的 `CFBundleShortVersionString` 与 `CFBundleVersion`。
- [ ] 更新 [CHANGELOG.md](../CHANGELOG.md)，将 `Unreleased` 下的改动整理到对应版本号与日期。
- [ ] 核对 [README.md](../README.md)、[README.zh-CN.md](../README.zh-CN.md)、[docs/agents.md](agents.md)、[PRIVACY.md](../PRIVACY.md) 中的功能说明、支持列表与命令一致。
- [ ] 如界面有变化，使用合成数据重新生成公开截图（禁止使用真实账号数据）：
  ```sh
  env -u HARNESS_TEST_LOCALE HARNESS_LIVE=0 HARNESS_UI=1 HARNESS_SHOTS=1 swift test --filter PanelTests.testPanel
  ```
- [ ] 确认 `git status` 中不含真实日志、凭据、OAuth 文件或 `release/` 下的临时产物。

## 2. 自动化检查与打包

```sh
make format
HARNESS_UI=1 make check test package
git diff --check
```

- [ ] `make check` 通过（`swift-format`、`-warnings-as-errors` 构建、Shell 语法、`Info.plist` 校验）。
- [ ] `make test` 与 `HARNESS_UI=1 make test` 全部通过。
- [ ] `make package` 生成 `release/HarnessBar-<arch>.dmg` 和 `release/HarnessBar-<arch>.dmg.sha256`，且 `packaging/verify.sh` 校验通过。

## 3. 真实菜单栏手工冒烟

- [ ] 挂载 DMG，确认卷标、背景、应用图标、`Applications` 快捷方式和拖拽布局正常。
- [ ] 拖入「应用程序」后启动，确认无 Dock 图标，菜单栏图标正常显示。
- [ ] 左键打开面板、展开订阅详情（重置时间与 7 日柱图）、展开 Token 列表、按 `⌘R` 刷新、点击外部关闭面板。
- [ ] 右键（或 Control + 单击）图标，测试切换刷新间隔、切换优先 Gemini CLI 与退出应用。
- [ ] 分别在浅色/深色外观以及中文/英文系统语言下确认无截断或错位。

## 4. 发布与校验说明

- 推送与 `CFBundleShortVersionString` 一致的标签（例如 `git tag v1.0.0 && git push origin v1.0.0`）会触发 [release.yml](../.github/workflows/release.yml)，自动校验版本一致性、运行 `HARNESS_UI=1 make check test package`，并将 `.dmg` 与 `.dmg.sha256` 附带到 GitHub Release。
- 当前默认构建为本地临时签名（ad hoc），未经过 Apple Developer ID 签名与公证；在 Release 说明中明确提示这一点及校验命令：
  ```sh
  shasum -a 256 -c "HarnessBar-$(uname -m).dmg.sha256"
  ```
- 如需手动上传产物，请同时提供 `.dmg` 与对应的 `.dmg.sha256` 文件，并注明适用的处理器架构（`arm64` / `x86_64`）与最低系统要求（macOS 14+）。
