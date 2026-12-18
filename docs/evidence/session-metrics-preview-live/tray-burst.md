# 原生 watcher 3000 次信号风暴实测（极端场景）

环境同 [native-watcher.md](native-watcher.md)：旧预览 Live VM、QEMU TCG；`mote-shell --panel` + 3 个 `fake_tray_item` 各发射 1000 次 `NewTitle`（总计 3000 次，`hold=1`，随后发 `NewIcon` 并退出）。

- 运行期间（`tray-burst-during.txt`）：watcher 列表为 4 项（原有 `:1.49/StatusNotifierItem` + 3 个 Burst item）。
- 15 秒采样窗口与信号风暴重叠（`tray-burst-summary.txt` / `tray-burst-memory.tsv`）：
  - `mote-shell` PSS **13163 KiB（约 12.85 MiB）**，内存曲线从 5s 起平稳；用户总 PSS 153.91 MiB；目标组件 84.18 MiB；5 个进程 PSS 不可读未计入；无重复进程。
  - `mote-shell` CPU **104 ticks（约 1040ms，占单核 6.93%，TCG 环境）**、自愿/非自愿切换 **10 / 7**；无崩溃、日志为空。
  - 处理策略：有界事件队列（容量 64，item 事件满时丢弃，靠最终状态对账兜底）+ 50ms 合并窗口 + 300ms 静默/最长 2s 强制全量对账；同一 address 的重复信号只在 pending 集合保留一份。
- 事件结束后（`tray-burst-after.txt`）：列表回到 `as 1 ":1.49/StatusNotifierItem"`，无残留。

限制：QEMU TCG 下 CPU 数值不能外推真机；这是 3 个 item 各 1000 次（单连接顺序发送）的突发场景，不是分布式持续压测。真实应用多连接、DBusMenu/图标高频变化仍需后续验证。
