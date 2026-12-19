# Bash 终端提示符 PTY 性能基线（ADR 0012 P1 · T07 局部）

性质：**局部开发主机行为/性能基线**，不是整机、Arch/Wayland 或 J1900 参考机成绩。对象为 `terminal/bash/mote-bash-prompt.bash`。

## 方法与环境

- 脚本：`terminal/tests/bash-terminal-bench`；原始样本：[samples.tsv](samples.tsv)；摘要：[summary.json](summary.json)。
- 主机：macOS arm64 开发机，GNU Bash 5.3.20（`PATH` 中的 `bash`），无 GUI/Wayland，不读取个人历史。
- 隔离：临时 `HOME`、`XDG_CONFIG_HOME`、`ZDOTDIR`、`HISTFILE=/dev/null`；子进程为全新 PTY（80x24），通过 `bash --noprofile --rcfile ... -i` 启动；基准进程显式设置 `MOTE_TERMINAL_FORCE=1` 以在 root CI 环境中仍能测到提示符路径。
- 基线：`PS1='> '`；候选：`source terminal/bash/mote-bash-prompt.bash` + `NO_COLOR=1`；两者均等待 PTY 输出首个 `> ` 提示符，从创建伪终端计到检测提示符。
- 预热：每个目录/配置 3 次；正式：交替顺序（baseline-first / mote-first）每目录 30 对、共 180 次样本；失败即时记录。
- 目录条件：`empty`、`small-git`（含 `.git` 与 README）、`large-dir`（200 个文件）。当前首批 Bash 提示符不扫描 Git/语言/目录内容，因此 large-dir 不代表查询延迟。
- 复现：

```sh
terminal/tests/bash-terminal-bench --runs 30 --warmup 3 \
  --out docs/evidence/terminal-bash-baseline-2026-12-19
```

## 结果（n=30/组，0 失败；加入 root/SSH/救援默认退让保护后复测）

| 目录 | baseline 中位 / p95 (ms) | Mote 中位 / p95 (ms) | 配对差中位 / p95 (ms) |
| --- | ---: | ---: | ---: |
| empty | 10.421 / 22.472 | 12.212 / 23.779 | 1.750 / 4.051 |
| small-git | 10.556 / 22.060 | 12.264 / 21.020 | 1.490 / 3.115 |
| large-dir | 10.418 / 20.429 | 12.008 / 26.258 | 1.621 / 9.882 |

- 配对差中位数约 1.49–1.75 ms，p95 约 3.12–9.88 ms（开发机单次噪声抬高了尾部；0 失败）；中位数低于 `terminal.md` 初期挑战目标 ≤20 ms（只覆盖本机本负载）。
- 配方不调用外部命令；额外进程数未做逐项进程树监控，不能把“无外部调用”写成实测 0 进程。
- 未读取个人历史/未写真实 HOME；基准产生的所有临时目录在运行后删除。

## 限制与 NOT_RUN

- J1900 / 4 GB / 1080p 参考机、Arch/Linux、Wayland Foot、冷启动、多轮统计 p50/p95 的正式 T07 验收：**NOT_RUN**。
- 不把本记录作为整机或长期资源占用收益；真实用户配置、其他 Shell（Zsh/Fish/Starship）与登录 Shell 迁移（T06）不在本切片。
- 当前仅为只读预览原型；T05 打包/升级/卸载生命周期与 T08 Foot 模板迁移仍待后续批次。
