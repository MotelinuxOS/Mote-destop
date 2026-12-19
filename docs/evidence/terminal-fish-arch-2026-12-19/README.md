# Fish 原生提示符原型 Arch 隔离验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的原型行为验证；不是 Fish 包生命周期、Starship/整机性能或发布验收。

## 条件与结果

- 环境：一次性 Arch 构建机，安装 `fish, version 4.9.3`；仅复制仓库 `terminal/` 原型与隔离测试到临时目录运行，不改真实用户 Fish 配置或 universal variables。
- 命令：
  ```sh
  bash terminal/tests/fish-terminal
  ```
- 结果：`OK: Fish native prompt prototype checks (opt-in, isolated, no home writes)`（退出码 0）。
- 同步检查：`colors.fish` 与 `colors.sh` 的 Grid 深色十六进制调色板一致；`fish -n` 语法检查通过。

## 覆盖范围

- 非交互 `source` 输出、PATH 与状态不变；
- 交互 `source` 仅替换默认嵌入式 `fish_prompt`，不覆盖用户自定义 `fish_prompt`；重复 source 不重复 wrapper；
- 远程 SSH 默认退让、显式 `MOTE_TERMINAL_ALLOW_REMOTE=1` 启用；Starship 框架退让；root 条件检查（脚本按 `$USER` 判定，测试在非 root 构建机执行）；
- 失败状态 `[exit N]`、用户名/路径/`~` 提示符输出；目录名含 `$()`、反引号、控制字符时无命令执行且输出净化；stub `git` 不被调用；`TERM=dumb` 无 ESC 颜色转义；
- 临时 HOME 下 `.config/fish/config.fish` 与 `fish_variables` 哨兵文件不变，临时目录清理。

## 未测 / NOT_RUN

- Fish 可选包配方/构包/pacman 安装升级卸载重装、`mote-terminal-preview --shell fish` 片段、Fish universal variables 显式启用入口、Starship/补全、T06 登录 Shell、T07 J1900/Arch/Wayland 参考机性能、T08 Foot 迁移均 **NOT_RUN**。
- 本机开发机未安装 Fish，`terminal/tests/fish-terminal` 会在无 Fish 时输出 SKIP；本记录来自 Arch Fish 4.9.3。
