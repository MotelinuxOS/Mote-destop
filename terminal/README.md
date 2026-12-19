# Mote Terminal（P1 同仓试点）

状态：**P1 原型 + 可选包配方，未上线/未发布**。按 [ADR 0012](../docs/decisions/0012-repository-boundaries.md) 与 [终端设计](../docs/system/terminal.md) 先在现有 `mote-desktop` 仓库验证 Bash 原生主题与只读预览；`packages/mote-terminal`、`mote-bash-config`、`mote-zsh-config`、`mote-fish-config`、`mote-starship-config` 仅作为可选组件试验，**不在默认 meta/target/ISO 闭包、不自动预装**。不新建 `mote-terminal` 仓，不改变任何用户的登录 Shell，不写用户 home。

## 目录

- `common/colors.sh`：Grid 深色基线调色板与 `MOTE_TERMINAL_COLOR` / `NO_COLOR` / `TERM=dumb` 颜色能力规则。
- `bash/mote-bash-prompt.bash`：可显式 `source` 的 Bash 原生提示符原型；仅交互 Bash 生效；不覆盖既有 `PROMPT_COMMAND`，检测到 Starship / oh-my-bash / bash-it / ble 等框架默认退让；不运行外部命令，不扫描 Git/语言/网络。
- `zsh/mote-zsh-prompt.zsh`：Zsh 原生提示符原型（在 Bash T01–T05/生命周期后进入）；同样可显式 `source`、仅交互生效、默认在 root/远程/救援/Starship 等框架下退让，保留既有 `precmd_functions`，不写用户文件、不调用外部命令。
- `fish/mote-fish-prompt.fish` 与 `common/colors.fish`：Fish 原生提示符原型；仅替换默认嵌入式 `fish_prompt`，检测到用户自定义 `fish_prompt` 时退让；不写 universal variables/host 配置、不调用外部命令；默认 root/远程/救援/Starship 退让。
- `mote-terminal-preview`：**只读**预览与 `--shell bash|zsh|fish` 片段输出；不修改 `~/.bashrc`/`~/.zshrc`/config.fish、不写用户文件。
- `completions/{bash,zsh,fish}/`：`mote-terminal-config` 与 `mote-terminal-preview` 的静态补全文件；仅由 `mote-terminal` 安装、无文件系统扫描/网络/动态命令；`tests/completions` 做 Bash 补全推算与 Zsh/Fish 语法检查（未安装 Shell 时 SKIP）；Arch 五包验证见 [terminal-completions-arch-2026-12-19](../docs/evidence/terminal-completions-arch-2026-12-19/README.md)。
- `mote-terminal-config`：非特权用户事务 CLI（`status/preview/enable/disable --shell bash|zsh|fish`）；默认仅显示 diff，`--confirm` 后才在用户 rc 追加/移除非特权受管块；写入前快照/备份（不覆盖既有 `.mote-bak*`）、保留模式、同目录原子替换、写后校验与语法/隔离启动验证；失败仅在文件仍是本次写入时恢复；块被用户修改或重复标记时拒绝写入。
- `tests/bash-terminal`：隔离 HOME 的 Bash 原型回归（T01–T05 子集 + 只读/控制字符检查 + 可选包 staging/移除检查）。
- `tests/zsh-terminal`：Zsh 隔离回归（无 zsh 时给出 SKIP）；覆盖非交互静默、重复 source 幂等、既有 `precmd_functions` 保留、远程/Starship 退让、控制字符净化、stub git 不调用、用户配置不变；本机 zsh 5.9.2 与一次性 Arch 构建机 zsh 5.9.2 均通过（[Arch 证据](../docs/evidence/terminal-zsh-arch-2026-12-19/README.md)）。
- `terminal/starship/{minimal,default,developer}.toml` 与 `packages/mote-starship-config`：仅显式 `STARSHIP_CONFIG` 使用的三套模板；minimal/default 不扫描 Git/语言/耗时，developer 才按需启用 `git_branch`/`git_status`/语言/`cmd_duration`/`status`；不自动初始化、不写用户 `starship.toml`。`tests/starship-terminal` 校验 TOML/调色板/配置边界，安装 `starship` 时实际 `starship prompt` 渲染检查；本机无 starship 时 SKIP render。
- `tests/fish-terminal`：Fish 隔离回归（无 fish 时 SKIP）；覆盖调色板同步、非交互静默、自定义 `fish_prompt` 退让、远程/Starship 退让、控制字符净化、stub git 不调用、config/fish_variables 不变；一次性 Arch 构建机 Fish 4.9.3 通过（[Arch 证据](../docs/evidence/terminal-fish-arch-2026-12-19/README.md)），Fish 可选包生命周期与 preview Fish 片段 **NOT_RUN**。
- 可选包配方：`packages/mote-bash-config/PKGBUILD`，安装 `/usr/share/mote/terminal/{common,bash}`、只读 `/usr/bin/mote-terminal-preview` 与许可文件；`scripts/build-packages.sh` 在构包时复制仓库 `terminal/` 源；依赖仅 `bash`。

## 使用（只读）

```sh
terminal/mote-terminal-preview --plain
terminal/mote-terminal-preview --snippet
# 人工审阅后自行在交互 Bash 中试用：
# source /path/to/mote-desktop/terminal/bash/mote-bash-prompt.bash
```

## 验收记录

- 运行：`terminal/tests/bash-terminal`。
- 覆盖：非交互 source 静默且不改 PATH/PS1/PROMPT_COMMAND/管道输出；远程 SSH 默认退让、`MOTE_TERMINAL_ALLOW_REMOTE=1` 可显式启用；root 条件检查；用户 `.bashrc`、`ZDOTDIR/.zshrc`、Fish 配置与 `STARSHIP_CONFIG` 文件摘要不变；伪 git/缺失 Starship 下提示符不调用外部命令；交互 source 两次只保留一个 hook；`PROMPT_COMMAND` 字符串/数组既有 hook 保留；Starship 框架退让；失败状态 `[exit N]`；目录名含 `$()`、反引号、控制字符时无命令执行且提示符净化；`TERM=dumb` 无颜色转义；预览只读且不改写用户文件。
- 性能基线：`terminal/tests/bash-terminal-bench` 支持 `--shell bash|zsh|fish`，隔离伪终端配对 30 次；Bash 原始样本见 [terminal-bash-baseline-2026-12-19](../docs/evidence/terminal-bash-baseline-2026-12-19/README.md)（本机配对中位差约 1.49–1.75 ms），Zsh/Fish Arch 构建机样本见 [terminal-zsh-fish-bench-2026-12-19](../docs/evidence/terminal-zsh-fish-bench-2026-12-19/README.md)（Zsh 约 4.6–5.4 ms、Fish dumb 终端条件约 8.0–8.5 ms；挑战线 ≤20 ms，均仅为局部基线，不是整机或 J1900 成绩）。
- 可选包生命周期：本地 staging/安装文件/移除检查通过（T05 模拟）；真实 Arch 包构建、`pacman -S`/`-R` 升级/卸载/重装（T05）、Zsh/Fish/Starship/补全、登录 Shell 变更（T06）、J1900/Arch/Wayland 实机性能（T07 参考机）、额外进程逐项监控、Foot 模板迁移（T08，需单独评审）仍 **NOT_RUN**；不宣称整机收益或已上线。
- 打包与接入：后续按终端设计作为可选配置包接入 `/usr/share/mote/terminal/`，先完成 Bash T01–T05 完整验收再进下一步；不得把原型路径写成正式 `/usr/share` 文件归属。
