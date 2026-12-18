# 原生 mote-shell 自带 StatusNotifierWatcher 实测（issue #3）

环境同 [native-panel.md](native-panel.md)：旧预览 ISO、QEMU TCG 3072 MiB / 2 vCPU、`mote` 用户图形 Live；本地离线交叉编译的 `mote-shell` release 二进制。

- 停止 Ironbar 后运行 `mote-shell --panel`；`busctl --user status org.kde.StatusNotifierWatcher` 显示拥有者正是 `mote-shell --panel`（PID 1186，Unit=session-1.scope），日志无报错。
- 标准属性读取：`ProtocolVersion` = `i 0`；`IsStatusNotifierHostRegistered` = `b true`；`RegisteredStatusNotifierItems` = `as 1 ":1.35/StatusNotifierItem"`（Live 会话中已有 tray item 成功注册到原生 watcher）。
- 20 秒采样（5 秒间隔）：`mote-shell` PSS **12456 KiB（约 12.17 MiB）**，RSS 18332 KiB；用户全部进程 PSS 总和 149.51 MiB；目标组件 84.22 MiB；mote-shell 自身唤醒 0 voluntary / 0 nonvoluntary / 1 CPU tick；无重复进程；5 个进程 PSS 不可读未计入。
- 原始输出：[native-watcher-check.txt](native-watcher-check.txt)、[native-watcher-summary.txt](native-watcher-summary.txt)、[native-watcher-memory.tsv](native-watcher-memory.tsv)。

后续回归（同一环境，加了 item 信号流与 NameOwnerChanged 清理代码后）：`StatusNotifierWatcher` 仍由 `mote-shell --panel` 持有，`ProtocolVersion=0`、`IsStatusNotifierHostRegistered=true`、item `:1.38/StatusNotifierItem` 注册；20 秒采样 PSS 12835 KiB（约 12.5 MiB）、自身 2 voluntary / 1 nonvoluntary / 1 CPU tick，日志无错误。

## CPU tick 说明

Linux `/proc/<pid>/stat` 的 CPU 时间以 `USER_HZ`（x86_64 通常 100）为单位，**1 tick = 10 ms CPU 时间**：20 秒窗口内 1 tick 相当于 0.05% 单核，60 秒窗口内约 0.017%。原始逐 5 秒采样显示：watcher 回归中 `mote-shell` 的 tick 在 0→5 秒增加 1（同时有 +2 voluntary / +1 nonvoluntary，属于启动/注册/tray 首轮刷新），5–20 秒三组 tick/切换完全不变；前一次运行则在 15–20 秒增加 1 tick（无对应切换变化，幅度仅 10 ms，符合整分钟时钟重绘或调度累积的四舍五入）。未观察到每 5 秒重复的周期唤醒；`scripts/measure-session` 已把差值换算为 `cpu_ms` 与 `cpu_pct_one_core` 输出，便于后续确认。

限制：尚未用真实 tray item 验证 `NewIcon/NewTitle` 更新与退出后的清理、DBusMenu/右键、以及带 16 个 item 的 PSS/唤醒上限；watcher 在已有 Ironbar 等 watcher 时会退让。
