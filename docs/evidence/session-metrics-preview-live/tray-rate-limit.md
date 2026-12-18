# 托盘信号限流实测（3000 次 `NewTitle` 风暴，issue #3）

环境同 [native-watcher.md](native-watcher.md)：旧预览 Live VM、QEMU TCG；`mote-shell --panel` + 3 个 `fake_tray_item` 各发射 1000 次 `NewTitle`（`hold=1`，随后 `NewIcon` 并退出），采样 15 秒与风暴重叠。

- 限流日志（`tray-rate-limit-log.txt`）：
  - `mote-shell: tray signal rate limit reached (200/s); dropping excess events`
  - `mote-shell: tray signal storm recorded: 200 allowed/s, 2800 dropped/s`
- 指标（`tray-rate-limit-summary.txt` / `tray-rate-limit-memory.tsv`）：
  - `mote-shell` PSS **13051 KiB（约 12.74 MiB）**，从 5s 起平稳；用户总 PSS 151.31 MiB；目标组件 84.18 MiB；5 个进程 PSS 不可读未计入；无重复进程。
  - `mote-shell` CPU **33 ticks（约 330ms，占单核 2.20%，TCG）**、自愿/非自愿切换 **8 / 10**；对比未限流（104 ticks / 1040ms / 10 / 7），CPU 时间约降低 68%。
- 事件结束后（`tray-rate-limit-after.txt`）：列表回到 `as 1 ":1.38/StatusNotifierItem"`，无残留。

说明：限流在解析信号 header 之前只做 O(1) 计数判断；超过 200/s 的事件不进入 pending 队列、不触发属性读取/UI 重绘；300ms 静默或最长 2s 全量对账保证最终状态。QEMU TCG 下 CPU 数值不能外推真机。
