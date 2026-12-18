# Ironbar 配置 A/B（同一旧预览 Live VM，issue #3 初步排查）

环境同 [README.md](README.md)：旧预览 ISO 的图形 Live 会话，QEMU TCG 3072 MiB / 2 vCPU，Ironbar 0.19.1-2，`mote` 用户，每个配置稳定后采样 20 秒（`scripts/measure-session --duration 20 --interval 5`）；同一 CSS（`packages/mote-session/ironbar-style.css`），仅更换 config.json。

| 配置（start / center / end） | Ironbar PSS (KiB / MiB) | 目标组件 PSS 总和 (MiB) | 用户 PSS 总和 (MiB) | 20s 内 Ironbar 唤醒（vol / nonvol / CPU ticks） |
| --- | ---: | ---: | ---: | ---: |
| current：menu+workspaces / clock / battery+volume+tray | 213354 / 208.35 | 279.12 | 339.56 | 41 / 23 / 28 |
| no_tray：去掉 tray，其余相同 | 151238 / 147.69 | 218.45 | 279.76 | 31 / 1 / 12 |
| minimal：仅 menu / clock | 146224 / 142.80 | 213.59 | 273.98 | 28 / 2 / 15 |

结论（仅限本轮环境，不是正式成绩）：

- 去掉 `tray` 使 Ironbar PSS 下降约 **60.7 MiB**、非自愿切换从 23 降到 1、CPU ticks 从 28 降到 12；其余模块（workspaces/battery/volume）合计只再占约 4.9 MiB。
- 即使最小配置，Ironbar 本体仍有约 **142.8 MiB PSS**；5 个进程（含 labwc）PSS 不可读，未计入上述总和。
- `tray` 是最值得优先处理的对象：配置层可把 tray 放进可选 profile（不改 Ironbar），根因优化更适合向上游提交 issue/PR；自研替代需评估能否显著低于 ~143 MiB 基线并覆盖托盘/workspaces/音频/时钟，成本较高。
