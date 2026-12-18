# 原生 watcher 16 项 tray 压力与增量更新实测（issue #3）

环境同 [native-watcher.md](native-watcher.md)：旧预览 Live VM、QEMU TCG；离线编译的 `mote-shell --panel` 与参数化测试 helper `fake_tray_item`（15 个 `org.mote.FakeTray00..14`，每个在 12 秒后发 `NewTitle`、再 12 秒后发 `NewIcon`，先于 15 秒采样窗口开始，因此窗口内包含 15 次 `NewTitle` 更新）。

- 运行期间（`tray-stress-during.txt`）：`RegisteredStatusNotifierItems` 恰为 16 项（原有 `:1.60/StatusNotifierItem` + 15 个 fake，达到面板显示上限）；helper 日志示例：`registered` / `new-title` / `new-icon`。
- 全部 fake 退出 2 秒后（`tray-stress-after.txt`）：列表自动回落到 `as 1 ":1.60/StatusNotifierItem"`，无残留。
- 15 秒采样（`tray-stress-summary.txt` / `tray-stress-memory.tsv`）：
  - `mote-shell` PSS **13463 KiB（约 13.15 MiB）**；用户全部进程 PSS 总和 160.85 MiB；目标组件 84.56 MiB；5 个进程 PSS 不可读未计入；无重复进程。
  - 窗口内包含 15 次 `NewTitle` 更新：`mote-shell` 自愿切换 +26、非自愿 +11、CPU 63 ticks（约 630 ms，占单核 4.2%）；labwc 3 ticks（30 ms）。静止无更新时的 20 秒采样为 2/1 次切换、1 tick。
  - 代码已改为：item 信号通过 header 的 `sender + path` 和 `GetNameOwner` 映射定位单个 address，只重读并替换该项；仅 watcher 注册/注销信号触发全量列表读取。
- `mote-shell` 日志为空。

限制：压力数据来自 QEMU TCG，CPU ticks 不能当真实设备性能；未用真实 tray 应用做右键/DBusMenu 或图标视觉截图验证。

## 事件合并与最终状态校准复测（2026-12-18）

在同样 15 项同时变化场景下，加入 50ms 事件合并窗口、300ms 静默后全量对账（仅变化项增量更新，最终状态校准一次）后复测：

- watcher 列表仍达到 16 项，退出后回落到 1 项；mote-shell 日志为空。
- 15 秒窗口（包含 15 个 helper 的 `NewTitle` 同时触发）：mote-shell PSS **13161 KiB（约 12.85 MiB）**；CPU **29 ticks（约 290ms，占单核 1.933%）**，自愿/非自愿切换 **5 / 2**；对比未合并时为 63 ticks（630ms，4.2%）、26 / 11，CPU 时间约降低 54%，上下文切换明显减少。
- 原始输出：[tray-stress-coalesced-summary.txt](tray-stress-coalesced-summary.txt)、[tray-stress-coalesced-during.txt](tray-stress-coalesced-during.txt)、[tray-stress-coalesced-after.txt](tray-stress-coalesced-after.txt)。

说明：该窗口在 QEMU TCG 下，包含 15 项 `NewTitle` 更新；合并窗口内的重复信号被 dedup，静默后一次全量 `load_items` 用于校准最终状态，避免漏更新与状态漂移。
