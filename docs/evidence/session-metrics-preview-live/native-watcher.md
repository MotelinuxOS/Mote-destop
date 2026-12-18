# 原生 mote-shell 自带 StatusNotifierWatcher 实测（issue #3）

环境同 [native-panel.md](native-panel.md)：旧预览 ISO、QEMU TCG 3072 MiB / 2 vCPU、`mote` 用户图形 Live；本地离线交叉编译的 `mote-shell` release 二进制。

- 停止 Ironbar 后运行 `mote-shell --panel`；`busctl --user status org.kde.StatusNotifierWatcher` 显示拥有者正是 `mote-shell --panel`（PID 1186，Unit=session-1.scope），日志无报错。
- 标准属性读取：`ProtocolVersion` = `i 0`；`IsStatusNotifierHostRegistered` = `b true`；`RegisteredStatusNotifierItems` = `as 1 ":1.35/StatusNotifierItem"`（Live 会话中已有 tray item 成功注册到原生 watcher）。
- 20 秒采样（5 秒间隔）：`mote-shell` PSS **12456 KiB（约 12.17 MiB）**，RSS 18332 KiB；用户全部进程 PSS 总和 149.51 MiB；目标组件 84.22 MiB；mote-shell 自身唤醒 0 voluntary / 0 nonvoluntary / 1 CPU tick；无重复进程；5 个进程 PSS 不可读未计入。
- 原始输出：[native-watcher-check.txt](native-watcher-check.txt)、[native-watcher-summary.txt](native-watcher-summary.txt)、[native-watcher-memory.tsv](native-watcher-memory.tsv)。

后续回归（同一环境，加了 item 信号流与 NameOwnerChanged 清理代码后）：`StatusNotifierWatcher` 仍由 `mote-shell --panel` 持有，`ProtocolVersion=0`、`IsStatusNotifierHostRegistered=true`、item `:1.38/StatusNotifierItem` 注册；20 秒采样 PSS 12835 KiB（约 12.5 MiB）、自身 2 voluntary / 1 nonvoluntary / 1 CPU tick，日志无错误。

限制：尚未用真实 tray item 验证 `NewIcon/NewTitle` 更新与退出后的清理、DBusMenu/右键、以及带 16 个 item 的 PSS/唤醒上限；watcher 在已有 Ironbar 等 watcher 时会退让。
