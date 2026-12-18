# 会话内存/唤醒/生命周期初测（issue #3，旧预览 Live ISO）

> 性质：**初步 VM 证据，不是正式性能成绩**。对象是旧预览 ISO 的图形 Live 会话（包含安装程序窗口），不是已安装桌面，也不是最终 CI ISO；QEMU TCG 不代表真机性能。

## 环境与对象

- 日期：2026-12-18/19 UTC
- 宿主：macOS arm64，QEMU 11.1.4，x86_64 TCG，OVMF UEFI，3072 MiB RAM / 2 vCPU，VNC 仅 127.0.0.1
- ISO：`mote-2026.12.18-x86_64.iso`，SHA-256 `e77b3dd31337a938d6cdb884bdb00b8dfd4062a9daedef4d3c8a2976d64c4794`（旧开发预览，非发布制品）
- Guest：`mote-live`，内核 `7.3.9-arch1-1`，桌面用户 `mote`（uid 1000），labwc + Ironbar + Fcitx5 + polkit-gnome + PipeWire/WirePlumber + 安装程序；空闲静置 60 秒后采样
- 命令：`scripts/measure-session --duration 60 --interval 5 --out <dir>`（在 foot 终端内以 `mote` 用户运行；实际耗时约 74 秒）
- 原始输出：[summary.txt](summary.txt)、[memory.tsv](memory.tsv)、[processes.tsv](processes.tsv)

## 结果（PSS 为 `/proc/<pid>/smaps_rollup` 的 `Pss`，MiB 换算 1 KiB=1024 B）

| 指标 | 数值 |
| --- | --- |
| 目标组件 PSS 总和（峰值 / 静置） | 260.39 / 260.39 MiB |
| 当前用户全部进程 PSS 总和（静置） | 319.71 MiB（29 个进程） |
| 空闲 60 秒窗口内最低 `MemAvailable` | 2285.81 MiB（总 MemTotal 2961724 kB ≈ 2892 MiB） |
| 不可读 PSS 进程数 | 5（含 labwc、mote-session-startup；见限制） |

末次采样的目标组件（单实例，无重复 comm）：

| 组件 | comm | PSS (KiB) | 约 MiB |
| --- | --- | ---: | ---: |
| 面板 | ironbar | 194818 | 190.25 |
| 桌面 Shell / 安装器 | mote-installer | 24083 | 23.52 |
| 输入法 | fcitx5 | 21415 | 20.91 |
| 权限代理 | polkit-gnome-au | 11252 | 10.99 |
| 音频会话管理器 | wireplumber | 9020 | 8.81 |
| 音频 | pipewire | 4020 | 3.93 |
| 音频 | pipewire-pulse | 2027 | 1.98 |
| 合成器 | labwc | 不可读（RSS 83628 KiB） | — |
| 会话启动脚本 | mote-session-st | 不可读（RSS 0 KiB） | — |

- **重复进程/生命周期**：60 秒内所有目标组件 PID/starttime 稳定，无重复进程、无退出/重启循环；未观察到常驻的 `xdg-desktop-portal*` 进程（是否按需经 D-Bus 激活需后续验证）。
- **空闲 60 秒增量**：Ironbar `voluntary_ctxt_switches +376`、`nonvoluntary +51`、CPU `+95 ticks`；labwc `+124 / +25 / +12`；polkit-gnome `+2 / 0 / 0`；mote-installer `0 / 0 / +2`；PipeWire/WirePlumber/Fcitx5 增量为 0。

## 限制

1. **不是最终 / 正式成绩**：旧预览 ISO、Live 会话（带安装程序）、QEMU TCG 慢速模拟；需要在新的 CI ISO + 已安装桌面和 HP t628 真机复测。
2. **5 个进程的 PSS 不可读**（脚本以非特权用户读取 `smaps_rollup` 时遇到 `Permission denied`，包括父进程/非 dumpable 进程）：目标 PSS 总和与用户 PSS 总和均**未包含**这些进程，尤其 labwc 的实际 PSS 缺失；因此不能据此判断是否达到 300–400 MiB 目标。
3. PSS 总和只是同口径相对比较，不等于整机物理内存绝对值；整机可用内存看 `MemAvailable`。
4. Ironbar 占目标组件的大头（约 190 MiB PSS），且空闲唤醒最高，是 issue #3 后续优先排查对象；配置 A/B 见 [ab-ironbar-configs.md](ab-ironbar-configs.md)；汇总数据报告见 [../../mote-shell-data-report.md](../../mote-shell-data-report.md)。

原生 `mote-shell --panel` 初测见 [native-panel.md](native-panel.md)（约 11.6 MiB PSS，无 tray 项）；自带标准 watcher 复测见 [native-watcher.md](native-watcher.md)（约 12.2 MiB PSS，成功持有 StatusNotifierWatcher 并注册 1 个 tray item）。本证据不改变任何产品承诺。
