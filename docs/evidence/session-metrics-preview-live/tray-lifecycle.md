# 原生 watcher tray item 生命周期实测（issue #3）

环境同 [native-watcher.md](native-watcher.md)：旧预览 Live VM、QEMU TCG、离线交叉编译的 `mote-shell --panel` 与测试 helper `components/mote-shell/examples/fake_tray_item.rs`（作为 `org.mote.FakeTray` 注册 SNI，2 秒后改标题并发出 `NewTitle`，再过 2 秒发出 `NewIcon`，6 秒后退出）。

- 运行期间（`tray-during.txt`）：`RegisteredStatusNotifierItems` = `as 2 ":1.38/StatusNotifierItem" "org.mote.FakeTray/StatusNotifierItem"`。
- 测试 helper 日志（`tray-lifecycle-fake.log`）：`registered` / `new-title` / `new-icon`。
- helper 退出 2 秒后（`tray-after.txt`）：`as 1 ":1.38/StatusNotifierItem"` —— 通过 `NameOwnerChanged` 清理成功，原有 item 保留。
- `mote-shell` 日志为空（无错误）；`busctl` 仍显示 watcher 由 `mote-shell --panel` 持有。

限制：本轮未截图验证标题/图标视觉变化（仅验证信号触发、无错误、生命周期清理）；DBusMenu/右键菜单与多 item 压力仍待补。
