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
