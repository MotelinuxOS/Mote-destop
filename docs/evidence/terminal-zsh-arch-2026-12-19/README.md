# Zsh 原生提示符原型 Arch 隔离验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的原型行为验证，不是 Zsh 包生命周期或整机性能/发布验收。

## 条件与命令

- 环境：一次性 Arch 构建机；为用户测试安装 `zsh 5.9.2 (x86_64-pc-linux-gnu)`；仅复制仓库 `terminal/` 原型与隔离测试到临时目录运行，不改用户真实 zsh 配置或系统默认 Shell。
- 命令：
  ```sh
  # 在临时复制的 terminal/ 根目录
  bash terminal/tests/zsh-terminal
  ```
- 结果：`OK: Zsh native prompt prototype checks (opt-in, isolated, no home writes)`（退出码 0）。

## 覆盖范围

- 非交互 `source` 输出/状态/管道不变；
- 交互 `source` 两次只保留一个 `precmd_functions` hook；既有 `precmd_functions` 保留；远程 SSH 默认退让、显式 `MOTE_TERMINAL_ALLOW_REMOTE=1` 可启用；Starship 框架退让；
- `.zshrc`、`ZDOTDIR/.zshrc`、`STARSHIP_CONFIG` 指向文件摘要不变；
- 目录名含 `$()`、反引号、控制字符时无命令执行且提示符净化；stub `git` 不被调用；`TERM=dumb` 无 ANCII 颜色转义（输出实测无 ESC）；
- 测试后临时目录自动清理，无用户 home 写入。

## 未测 / NOT_RUN

- Zsh 可选包配方/构包/pacman 升级卸载重装（T05）、`mote-terminal-preview` 的 Zsh 片段、Fish/Starship/补全、T06 登录 Shell 变更、T07 J1900/Arch/Wayland 实机性能、T08 Foot 迁移均 **NOT_RUN**。
- 同批复制只含 `terminal/`，Bash 的 `terminal/tests/bash-terminal` 停在可选包文件检查，符合该复制范围；Bash 包在 Arch 的构建/安装/升级/卸载证据见 [terminal-package-arch-2026-12-19](../terminal-package-arch-2026-12-19/README.md)。
