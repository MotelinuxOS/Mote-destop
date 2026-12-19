> **后续更新**：`mote-terminal` 已升至 0.1.0-4 并加入 Bash/Zsh/Fish 静态补全；补全与包验证见 [terminal-completions-arch-2026-12-19](../terminal-completions-arch-2026-12-19/README.md)。

# `mote-terminal-config` 事务与 Arch 五包验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上、**非 root 用户 builder** 的可选包与用户级事务验证（未签名本地开发包，未发布）；不改真实用户 rc。

## 实现要点

- `mote-terminal-config`（随 `mote-terminal` 安装，非特权 CLI）：
  - `status/preview/enable/disable --shell bash|zsh|fish`；`enable/disable` 默认只输出精确 `diff -u`，需 `--confirm` 才写入；`--dry-run`/`preview` 只读。
  - 路径：Bash `$HOME/.bashrc`；Zsh `${ZDOTDIR:-$HOME}/.zshrc`；Fish `${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish`。
  - 仅写/删精确 `# >>> Mote Terminal (managed v1)` 到 `# <<< Mote Terminal` 块；用户修改块、重复/不配对标记、符号链接配置或符号链接父目录均拒绝，不自动修复。
  - 写入前快照并发检查、非覆盖 `.mote-bak*` 备份并校验、保留模式、同目录临时文件原子 `mv`、写后 `cmp` 校验；然后执行对应 Shell `-n` 语法检查与隔离临时 HOME 启动检查。
  - 验证失败仅在文件仍是本次写入内容时恢复原配置并保留备份；若并发修改则不回滚并给出人工恢复路径。
  - 拒绝 root 执行事务（用户 rc 只能由普通用户处理）。
- `mote-terminal` 升至 `0.1.0-3` 并安装 `/usr/bin/mote-terminal-config`；其余四个可选包不变；五包仍不在默认 meta/target/ISO 闭包。

## 本地与 Arch 测试

- 本地（macOS，无 Fish）：`terminal/tests/config-transaction`、`terminal/tests/bash-terminal` 通过；Fish 分支条件跳过。
- Arch 构建机（`builder` 非 root，`bash 5.3.20-1`、`zsh 5.9.2`、`fish 4.9.3`，`starship` 已安装）：
  - `bash terminal/tests/config-transaction`、`fish-terminal`、`zsh-terminal`、`starship-terminal` 全部通过；
  - 用 `scripts/build-packages.sh` 同时构建五包（`MOTE_ONLY_PACKAGES`），记录 SHA-256：
    - `mote-terminal-0.1.0-3-any` `b530cf5d5b549d1cd23cba4e07167f0d98f3e9d5c23e0582ae2af3fa54fcdfba`
    - `mote-bash-config-0.1.0-2-any` `8e4b55d14eb0e235a1fb632f0c700a6e143d952df9c073be3142ceeed97bc7fa`
    - `mote-zsh-config-0.1.0-1-any` `d97fb74f60810776187efc02ec5c7e85175d82d129a9a08473918a5491a3ead4`
    - `mote-fish-config-0.1.0-1-any` `4dfe7f281cad101ae42cf49e2342a6f1b052b111e2859c8138af32403adc3e54`
    - `mote-starship-config-0.1.0-1-any` `c2c6d47c587781506ea4700528568e0597c63bd83221ae4c45a3c311ecf1282a`
  - `pacman -U` 安装五包；在独立临时 HOME/XDG/ZDOTDIR 下对 Bash/Zsh/Fish 分别执行已安装 `mote-terminal-config enable --confirm` → `status` 为 `state=enabled` → `disable --confirm` → `state=absent`，全部通过；
  - `pacman -R` 后 `/usr/bin/mote-terminal-config`、`/usr/bin/mote-terminal-preview`、`/usr/share/mote/terminal` 清理干净；测试包已移除。

## 未测 / NOT_RUN

- 未签名、未进入 `[mote]` 仓库、未发布、未接入 ISO/默认 meta；没有真实登录会话中的启用/退出 UI；补全、Bash/Zsh/Fish 提示符性能对比（T07 参考机）、Starship 自动初始化/性能超时降级、T06 登录 Shell 变更、T08 Foot 迁移均 **NOT_RUN**。
- 本记录不替代仓库发布验收；管理块只影响显式确认的普通用户 rc。
