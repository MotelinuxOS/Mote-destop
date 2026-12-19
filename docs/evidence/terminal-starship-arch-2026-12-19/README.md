> **后续更新**：`mote-terminal` 已升为 0.1.0-3 并增加非特权 `mote-terminal-config` 启用/退出事务，五包复测与事务验证见 [terminal-config-arch-2026-12-19](../terminal-config-arch-2026-12-19/README.md)。

# 终端五包与 Starship 模板 Arch 验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的 P1 可选包验证（未签名本地开发包，未发布）；不改变默认 meta/target/ISO 或用户 home、`starship.toml`、Shell init。

## 交付

- 新增 `terminal/starship/{minimal,default,developer}.toml`：Grid 深色调色板；minimal/default 只显示路径/用户/字符，不扫描 Git/语言/耗时；developer 才按需启用 `git_branch`/`git_status`/语言版本/`cmd_duration`/`status`；`command_timeout = 1000`，`add_newline = false`。
- 新增 `packages/mote-starship-config`（依赖 `mote-terminal`，`starship` 仅 optdepends）：安装只读模板到 `/usr/share/mote/terminal/starship/` 与许可；不安装 Shell init、不写用户 `starship.toml`。
- `mote-terminal-preview` 新增 `--shell fish`（上一轮）与现有 Bash/Zsh 片段；Starship 仅显式 `STARSHIP_CONFIG` 使用，不自动初始化。

## Arch 构建与安装结果

- 环境：一次性 Arch 构建机（`makepkg`/`pacman`、`starship` 已安装），复制 `terminal/` 与五个 `packages/mote-*config` 配方及 `scripts/build-packages.sh`。
- 构建：`MOTE_ONLY_PACKAGES="mote-terminal mote-bash-config mote-zsh-config mote-fish-config mote-starship-config" bash scripts/build-packages.sh`
- 包 SHA-256：
  - `mote-terminal-0.1.0-2-any` `688b7821ddc4ff162aabf2922ec14d4f854354528f963a6208e7fe96aa2ff089`
  - `mote-bash-config-0.1.0-2-any` `a87552aa5ba9b295b2551a6e69bce8c176e7e3cc16b2e16c33383bc88230a35f`
  - `mote-zsh-config-0.1.0-1-any` `71eebb222167bafbc322bdb06993ed262c41ff53ffd6550a782347dffb7b4401`
  - `mote-fish-config-0.1.0-1-any` `01127725ff898a0ad6ff640c4cc2043ca6e1b8443aaabdd46cadbdce8ca7d92d`
  - `mote-starship-config-0.1.0-1-any` `ed9812e3b461fa1fca85abe05927609aeba9037f299e2216c7bc6252d7c15990`
- `pacman -U` 五包同时安装成功，`pacman -Q` 显示对应版本；`/usr/share/mote/terminal/starship/{minimal,default,developer}.toml` 均存在。
- 显式模板渲染：`STARSHIP_CONFIG=/usr/share/mote/terminal/starship/developer.toml starship prompt --terminal-width 80 --status 0` 退出码 0（输出无换行）。
- `pacman -R` 五包后 `/usr/share/mote/terminal` 与 `/usr/bin/mote-terminal-preview` 清理干净；测试包已移除。

## 未测 / NOT_RUN

- 未签名、未进入 `[mote]` 仓库、未发布、未接入 ISO/默认 meta；用户接入事务/启用退出、Starship 自动初始化与退出边界、Starship 实际性能/超时降级基线、补全、T06 登录 Shell、T07 J1900/Arch/Wayland 参考机、T08 Foot 迁移均 **NOT_RUN**。
- 本记录不替代发布候选验收；模板仅只读资源。
