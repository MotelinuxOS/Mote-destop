> **后续更新**：`mote-welcome` 已升至 0.1.0-2，随包安装 `docs/user` 五篇离线用户指南到 `/usr/share/doc/mote/user/` 并由欢迎 CLI 指向该路径；`mote-welcome-0.1.0-2` SHA-256 `f1254df5b9ac93fe82ddb580246c326e3016934348e6bbc7169076ea0cf050ae`，Arch 重装验证文档落盘、CLI 输出路径与卸载清理通过。

# `mote-welcome` 可选原型 Arch 验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的 P1 可选包原型验证（未签名本地开发包，未发布）；不阻塞登录、无 autostart/daemon、不写用户 home（显式 `--complete` 除外）。

## 交付

- 新增 `packages/mote-welcome`（可选，不在默认 meta/target/ISO）：
  - `/usr/bin/mote-welcome`：只读默认面板显示版本、可选终端/设置/软件中心入口、离线升级/救援提示；`--status`/`--json` 查询；`--complete` 显式保存 `$XDG_CONFIG_HOME/mote/welcome/state`（0600）；`--reset` 清除；默认不写文件、不访问网络；拒绝符号链接/非普通状态路径。
  - `/usr/share/applications/mote-welcome.desktop`：手动打开入口，无 autostart/login hook。
  - `tests/packages/welcome-cli`：隔离 HOME/XDG 测试只读、完成/重置、JSON、符号链接拒绝与 package staging。

## Arch 验证

- 一次性 Arch 构建机构建 `mote-welcome-0.1.0-1-any`（SHA-256 `06d21276639f17b5a7ea08f53a1e0030f675d17b503a2837b8ebd02402cc9dbd`），`pacman -U` 安装；
- 独立临时 HOME/XDG 下执行已安装 `mote-welcome --status`（incomplete）→ `--complete` → `--status`（complete）→ 状态文件存在 → `--reset` → `--status`（incomplete），全部通过；
- `pacman -R` 后 `/usr/bin/mote-welcome` 清理；测试包已移除。

## 未测 / NOT_RUN

- 未签名/未发布/未进 ISO/默认 meta；GUI 欢迎页、安装器后首次启动联动、用户选择跳过/再次打开的真实桌面流程、离线帮助全文安装与无障碍/国际化、T06/T07/T08 等仍 **NOT_RUN**。
- 仅证明可选 CLI 原型与包生命周期，不复制安装器、不代替设置/软件中心。
