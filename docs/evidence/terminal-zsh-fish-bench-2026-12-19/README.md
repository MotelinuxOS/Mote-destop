# Zsh / Fish 提示符 PTY 性能对照（ADR 0012 P1 · T07 局部）

性质：**一次性 Arch 构建机上的局部行为/性能基线**，不是整机、Wayland/Foot 或 J1900 参考机成绩。对象为 `terminal/zsh/mote-zsh-prompt.zsh` 与 `terminal/fish/mote-fish-prompt.fish`。

## 方法与环境

- 基准脚本：`terminal/tests/bash-terminal-bench --shell {bash,zsh,fish}`（默认 Bash；原 Bash 证据仍见 [terminal-bash-baseline-2026-12-19](../terminal-bash-baseline-2026-12-19/README.md)）。
- 主机：一次性 Arch 构建机，GNU Bash 5.3.20、**zsh 5.9.2**、**fish 4.9.3**；PTY 80x24；临时 HOME/XDG_CONFIG_HOME/ZDOTDIR/XDG_DATA_HOME/HISTFILE，不读取个人历史。
- 预热每个配置/目录 3 次；交替顺序（baseline-first / mote-first）每目录 30 对、每组 180 次样本；失败即记录。
- 基线 vs Mote：同一 Shell 启动到首个 `> ` 提示符；`MOTE_TERMINAL_FORCE=1` 仅确保原型路径被测量；`NO_COLOR=1` 禁用颜色。
  - Zsh 使用临时 `ZDOTDIR/.zshrc`（基线 `PROMPT='> '` / 候选 `source` 原型），`zsh -d -i`。
  - Fish 使用临时 `XDG_CONFIG_HOME/fish/config.fish`；注意：裸 PTY 无终端模拟器应答 Fish 启动时的终端能力查询，因此 Fish 两组统一设 `TERM=dumb`（基线/候选同条件；`NO_COLOR` 已关闭颜色）避免能力查询阻塞。
- 目录条件：`empty`、`small-git`、`large-dir`（200 个文件）；首批提示符不扫描 Git/语言/目录内容。
- 产出：`term-bench-zsh/{samples.tsv,summary.json}` 与 `term-bench-fish/{samples.tsv,summary.json}`。

## 结果（n=30/组，所有条件 0 失败）

| Shell | 目录 | baseline 中位 / p95 (ms) | Mote 中位 / p95 (ms) | 配对差中位 / p95 (ms) |
| --- | --- | ---: | ---: | ---: |
| Zsh | empty | 22.804 / 24.728 | 27.707 / 29.867 | 4.822 / 6.950 |
| Zsh | small-git | 22.918 / 23.714 | 27.989 / 29.500 | 5.416 / 6.644 |
| Zsh | large-dir | 23.008 / 27.374 | 27.800 / 29.502 | 4.621 / 6.642 |
| Fish (`TERM=dumb`) | empty | 111.027 / 121.313 | 119.984 / 124.008 | 8.393 / 15.538 |
| Fish (`TERM=dumb`) | small-git | 110.893 / 126.256 | 119.013 / 130.758 | 7.998 / 18.854 |
| Fish (`TERM=dumb`) | large-dir | 110.382 / 123.738 | 119.056 / 125.690 | 8.463 / 15.169 |

- Zsh 配对中位差约 4.6–5.4 ms，Fish（dumb 终端基线）约 8.0–8.5 ms；本地测量中位数均低于 `terminal.md` 初期挑战目标 ≤20 ms，但这是 Arch 构建机且 Fish 终端能力降级条件下的局部基线。
- 无用户真实配置写入；临时目录运行后删除；额外进程数未做进程树监控。

## 限制与 NOT_RUN

- J1900 / 4 GB / 1080p 参考机、Arch/Wayland/Foot、真机冷启动、长期资源与 Starship 模板性能、`T06` 登录 Shell、`T08` Foot 迁移均 **NOT_RUN**。
- 本记录不替代整机/发布验收；仅证明原型的行为与局部启动开销。
