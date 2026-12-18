# 原生 mote-shell 顶栏初测（issue #3，旧预览 Live VM）

> 性质：初步 VM 证据，不是正式性能成绩。环境同 [README.md](README.md)：旧预览 ISO、QEMU TCG 3072 MiB / 2 vCPU、`mote` 用户、图形 Live 会话；未打开控制中心。使用本地离线交叉编译的 `mote-shell` release 二进制。

## 操作

在 Live 会话内停止 Ironbar，直接运行 `mote-shell --panel`，再以 `scripts/measure-session --duration 60 --interval 5` 采样（实际耗时约 75 秒）。停止 Ironbar 后 `org.kde.StatusNotifierWatcher` 不再存在，日志记录 `Optional tray unavailable: ServiceUnknown`，因此本轮 mote-shell **没有 tray 项**，只覆盖空顶栏 + 工作区协议 + 时钟 + 启动器入口；Control Center 未打开。

## 结果

| 指标 | mote-shell --panel（本轮） | Ironbar minimal（A/B） | Ironbar current 含 tray（A/B） |
| --- | ---: | ---: | ---: |
| 顶栏进程 PSS（MiB） | **11.58** | 142.80 | 208.35 |
| 目标组件 PSS 总和（MiB） | 83.02 | 213.59 | 279.12 |
| 用户全部进程 PSS 总和（MiB） | 149.22 | 273.98 | 339.56 |
| 空闲 60 秒唤醒（vol / nonvol / CPU ticks） | 2 / 1 / 7 | 20s 内 28 / 2 / 15 | 20s 内 41 / 23 / 28 |
| 重复进程 | 无 | 无 | 无 |

- `mote-shell` 进程：RSS 17692 KiB，PSS 11853 KiB（约 11.6 MiB）；`./mote-shell --panel` 单实例。
- 5 个进程（含 labwc）PSS 不可读，未计入 PSS 总和。
- 空闲 60 秒内除整分钟时钟边界外无额外唤醒；mote-shell 自身增量仅 2 voluntary / 1 nonvoluntary / 7 ticks。
- 原始输出：[native-panel-summary.txt](native-panel-summary.txt)、[native-panel-memory.tsv](native-panel-memory.tsv)、[native-panel-ps.txt](native-panel-ps.txt)、[native-panel-log.txt](native-panel-log.txt)。

## 结论与限制

- 在完全相同的旧预览 Live 环境里，原生 CPUI 顶栏进程 PSS 约为 Ironbar minimal 的 1/12、约为 Ironbar 含 tray 的 1/18；其余组件总和由 ~214–279 MiB 降到 ~83 MiB（用户组 ~274–340 → ~149 MiB），空闲唤醒也显著更低。
- 但本轮 **没有 tray 项**，也没有验证电池/音量显示、控制中心交互、托盘 watcher、输入法/焦点、多次登录/注销生命周期；不能据此宣称整体替代 Ironbar 完成。
- 下一步代码优先项：面板内实现标准 `StatusNotifierWatcher` 与 per-item 增量订阅/图标缓存、补齐电池/音量读取（sysfs/D-Bus 直接读取，移除超时 fork 链），再做带真实 tray 应用的对照实测。
