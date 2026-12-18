# Mote 自有原生顶栏研究（issue #3 / 路线 3）

> 状态：研究记录，2026-12-18（数据汇总见 [技术数据报告](mote-shell-data-report.md)）。目标是评估 `components/mote-shell --panel` 作为 **Mote 自有、可独立替换** 的顶栏，不 fork、不打补丁 Ironbar；2026-12-19 根据验证结果已将默认 provider 切为 `mote-shell`，保留 Ironbar 自动回退与显式选择。Ironbar 配置 A/B 见 [证据](evidence/session-metrics-preview-live/ab-ironbar-configs.md)：旧预览 Live 中 Ironbar 本体最小配置约 142.8 MiB PSS，开启 tray 约 208.35 MiB PSS，tray 单独约 60.7 MiB。

> 初测更新（2026-12-18）：在同一旧预览 Live VM 中，`mote-shell --panel`（未含 tray 项）自身 PSS 约 **11.58 MiB**，整组用户 PSS 约 149.22 MiB，空闲 60 秒约 2 次自愿唤醒；对照 Ironbar minimal 142.80 MiB / 用户 273.98 MiB、Ironbar 含 tray 208.35 MiB / 用户 339.56 MiB。详见 [原生顶栏初测](evidence/session-metrics-preview-live/native-panel.md)。

## 1. 现有实现事实（代码读取）

### 1.1 渲染与事件循环（`main.rs`、`layer.rs`、`panel.rs`）

- 顶栏基于 CPUI + SCTK Layer Shell：一个顶部锚定的 layer surface，高 40 逻辑像素，`exclusive_zone=40`，键盘交互 `None`；图形由 CPUI `Offscreen` 渲染后拷入 SHM buffer。
- 面板进程只在以下情况重绘：Wayland configure / pointer / keyboard、托盘通知、用户操作、下一次整分钟边界（`until_next_minute`，无秒级定时器、无周期轮询）。
- `Action::Control` 在同一进程内启动线程调用 `run(false, false)` 打开独立 Wayland 连接的控制中心弹层；关闭弹层后线程与独立连接、`Offscreen` 资源释放；顶栏进程保留。
- 单实例靠抽象 Unix socket 实现；无 PID 文件/信号；重复启动 `--panel` 会报错；没有后台常驻守护进程。
- 当前顶栏只显示：Mote/menu 启动器按钮、工作区（`ext-workspace-v1`）、时钟（分钟跳变）、托盘（最多 16 项按宽度截断）、Control Center 按钮；**还没有电池、音量、亮度等状态项**。

### 1.2 托盘读取（`src/layer/tray.rs`）

当前实现通过阻塞 zbus 线程访问已有的 `org.kde.StatusNotifierWatcher`：

- 请求 `org.kde.StatusNotifierHost-<pid>` 名字并调用 `RegisterStatusNotifierHost`；
- 监听 watcher 的 `receive_all_signals()`；
- **每次收到 watcher 任意信号**都重新读取 `RegisteredStatusNotifierItems`，并对最多 16 项逐项读取 `Status`、`Title`、`IconPixmap`，然后通过 mpsc 把整个 `Vec<Item>` 发给 UI 线程并唤醒重绘；
- `IconPixmap` 只接受 1..=256 像素、长度等于 `w*h*4` 的图像，选取最接近 32px 的一项后逐像素旋转字节并 `Bitmap::from_rgba`；
- 只读 watcher 的信号，**不订阅每个 item 自己的 `NewIcon` / `NewTitle` / `NewStatus` 信号**；
- 没有 watcher 时线程打印错误退出，不会重连，也不会自己提供 watcher。

### 1.3 系统状态读取（`src/system.rs`、`src/devices.rs`）

- 控制中心打开/刷新时在后台线程中**顺序**执行 5 个外部工具：`wpctl`、`brightnessctl`、`nmcli`、`bluetoothctl`、`powerprofilesctl`。
- 每次调用都经过 `/usr/bin/timeout -k 1 3`（连接操作 11 秒）包装，即每次读取产生 `timeout` + 工具两个进程；最坏情况单次刷新可串行等待约 15 秒。
- `perform()` 执行动作后又完整调用一次 `read()` 回读验证，设备页又顺序调用 `nmcli`/`bluetoothctl`。
- `nmcli`/NetworkManager 与 Mote 既定的 `systemd-networkd + iwd` 网络栈冲突；文档已要求纯 iwd 下不可用，但代码仍会尝试 `nmcli`。
- 读取结果只在用户打开/刷新控制中心或操作时更新；面板本身不读这些状态。

## 2. 可落地的突破点

### 2.1 托盘：从“全量重载”改为事件驱动增量更新（最高优先级）

1. **按项订阅信号**：为每个已注册 item 建立订阅（`NewIcon`/`NewTitle`/`NewStatus`），只更新对应项；watcher 信号只处理注册/注销，避免任何 tray 信号触发全部属性读取与全量图标拷贝。
2. **图标缓存与尺寸上限**：按 `address + 原始像素 hash` 缓存已转换的 `Bitmap`，只在图标 hash 变化时重建；选中显示尺寸（按 scale 目标约 16–24px，最大 64px）后再转换，避免反复分配 256×256 RGBA 与无故保留大图；移除 item 时释放缓存。
3. **合并突发通知**：短窗口内合并多次刷新，单次 UI 重绘；空列表/无变化不唤醒渲染。
4. **watcher 所有权**：要真正替换 Ironbar，必须解决“谁来提供 `org.kde.StatusNotifierWatcher`”。建议在 `mote-shell --panel` 进程内实现标准 watcher（注册/注销 item、`RegisteredStatusNotifierItems`、`StatusNotifierHostRegistered` 等标准成员），事件驱动、无常驻守护进程；若已有其他 watcher 则退让不争抢。此项需要用真实 tray 应用（含同步注册、延迟启动、退出、图标更新）验证，属于标准 D-Bus 接口，不是私有协议。
5. **生命周期**：watcher 晚出现、item 服务消失、重名/重复注册、最多 16 项截断时都要可恢复，不留下僵尸线程/缓存；`--panel` 退出时释放 D-Bus 名字。

### 2.2 系统状态读取：直接内核/标准接口，减少 fork 与串行阻塞

1. **亮度读取直接 sysfs**：读取 `/sys/class/backlight/*/brightness` 与 `max_brightness`（只读无 fork）；写入优先评估 `systemd-logind` 的标准 D-Bus 亮度接口（权限由 logind 检查），否则保留 `brightnessctl` 仅用于写入。需在 Arch 实测权限与设备名。
2. **电池直接 sysfs 或 UPower 标准信号**：读取 `/sys/class/power_supply/BAT*/capacity`、`status`、`energy_now/full` 或 `charge_now/full`；事件更新优先用 UPower D-Bus `PropertiesChanged`（若目标镜像包含 UPower），无 UPower 时可在顶栏已有整分钟时钟唤醒时顺带刷新，不额外增加定时唤醒。
3. **D-Bus 标准服务替代 CLI 读取**（复用现有 zbus 依赖）：BlueZ `org.bluez`（Powered/Adapter1）、power-profiles-daemon `net.hadess.PowerProfiles`（ActiveProfile + PropertiesChanged）可按需读属性并订阅变更；避免 `bluetoothctl`/`powerprofilesctl` 与 `/usr/bin/timeout` 进程。
4. **移除 `nmcli`/NetworkManager 路径**：Mote 默认网络栈是 `systemd-networkd + iwd`，控制中心不应尝试 `nmcli`；Wi-Fi 入口按既有决定交给 `impala`/上游工具，面板不维护网络配置页。
5. **音量**：PipeWire 无统一 D-Bus 属性接口，保留 `wpctl` 按需读写（控制中心打开/操作时调用即可）；不在顶栏做周期查询；如需顶栏音量指示，再评估事件流（`pactl subscribe` 子进程或 libpulse，不属于无依赖方案）。
6. **取消串行超时堆积**：若仍保留外部 CLI，读取应并行且不包 `/usr/bin/timeout`（用受控子进程 + 超时回收）；更推荐上述直接读取/D-Bus 路径，控制中心刷新时间从“最多 15 秒串行”降到事件/毫秒级。

### 2.3 顶栏功能补齐与资源控制

- 电池/音量/亮度如要进入顶栏，按“事件驱动 + 最小缓存 + 仅变化时重绘”实现；不要为每一项启动独立轮询线程。
- 保持单进程单顶栏；Control Center 仍按需创建/释放独立 Wayland 连接与 `Offscreen`；面板空闲时只保留整分钟 wake。
- 顶栏 SHM/Offscreen 尺寸跟随当前输出宽度；`SlotPool` 当前按控制中心 `408×414×4` 初始化，后续可移到按需创建，减少面板进程的固定分配。
- 需要新增 `mote-shell` 的 Arch 打包与 `mote-bar` provider 选择（现默认 `mote-shell`，保留 Ironbar 回退与 `mote-config bar.provider` 切换）；不修改 Ironbar 包。

## 2.4 已落地代码（2026-12-18）

- `src/layer/tray.rs`：图标选择上限从 256 降到 64px、显示目标 24px；新增 `IconCache`（按 address + 像素 hash 复用 `Bitmap::clone`，item 消失时回收）；仅当 item 列表（address/title/icon）实际变化时才发送 `Notice::Tray` 并唤醒 UI，避免 watcher 无关信号触发全量重绘。尚未实现 item 级信号订阅与自带 watcher（见 2.1 第 1/4 项）。
- `src/system.rs`：亮度读取优先直接读 `/sys/class/backlight/*/brightness` 与 `max_brightness`（无 fork、四舍五入百分比），无设备/非法值时回退原有 `brightnessctl`；新增临时目录单元测试覆盖 75%、1/3 四舍五入、max=0、缺目录。另新增 `/sys/class/power_supply` 电池直接读取（`type=Battery`、`capacity`、`status`，无 fork），面板在整分钟时钟唤醒时顺带刷新电池显示（仅 `percent`/charging 图标，点击打开 Control Center），不新增定时器；支持 15% 以下低电量图标。
- 托盘读取优化（2026-12-18）：`load_item` 优先 `Properties.GetAll` 一次取回 Status/Title/IconPixmap，失败/类型不符回退逐属性；减少每项 D-Bus 往返。
- 系统读取继续优化（2026-12-18）：`run()` 先检查工具是否存在于 PATH，缺失工具（如纯 iwd 环境的 `nmcli`）不再 fork `timeout`+工具；蓝牙读取优先 `org.bluez` `/org/bluez/hci0` `org.bluez.Adapter1.Powered`（系统总线，2 秒超时），失败回退 `bluetoothctl show`；电源配置优先 `net.hadess.PowerProfiles` `ActiveProfile`（系统总线），失败回退 `powerprofilesctl get`；对应解析函数有单测。`zbus` 改为跨平台直接依赖以便单测在 macOS 运行。
- 测试更新：`cargo test --locked --offline` 13 passed / 2 ignored；Linux release 离线交叉编译与 `cargo check --tests --target x86_64-unknown-linux-gnu` 通过。
- 验证：`cargo test --locked --offline` 12 passed / 2 ignored；`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc cargo build --locked --release --offline --target x86_64-unknown-linux-gnu` 成功（17MB 二进制）；未联网下载。

## 2.5 自带 StatusNotifierWatcher（2026-12-18 已落地并实测）

- 新增 `src/layer/watcher.rs`：`mote-shell --panel` 启动托盘线程时先尝试用 `DoNotQueue` 请求标准 `org.kde.StatusNotifierWatcher` 名字（已有 watcher 时立即退让）；成功后提供 `RegisteredStatusNotifierItems`、`IsStatusNotifierHostRegistered`、`ProtocolVersion`、`RegisterStatusNotifierItem`、`RegisterStatusNotifierHost` 及注册信号，地址规范化拒绝控制字符/空白。
- 在旧预览 Live VM 实测：停止 Ironbar 后 `mote-shell --panel` 成为 `StatusNotifierWatcher` 拥有者，host 注册为 true，Live 中已有 tray item `:1.35/StatusNotifierItem` 成功注册；20 秒采样 mote-shell PSS 约 **12.17 MiB**（比无 watcher 初测多约 0.6 MiB），自身 0 voluntary/nonvoluntary 唤醒、1 CPU tick；日志无错误。细节见 [native-watcher.md](evidence/session-metrics-preview-live/native-watcher.md)。
- 已补（2026-12-18）：独立 `MessageIterator` 监听 `org.kde.StatusNotifierItem` 信号触发刷新（图标缓存与 diff 保证无变化不重绘）；watcher 侧监听 `NameOwnerChanged` 清理消失的 item 并发出 `StatusNotifierItemUnregistered`；Live VM 回归 watcher 仍由 mote-shell 持有、host=true、tray item `:1.38/StatusNotifierItem` 注册，20 秒采样 PSS 12835 KiB（约 12.5 MiB）、自身 2/1 次切换、1 tick。
- 已做 Live VM 生命周期实测（2026-12-18）：测试 item `org.mote.FakeTray` 注册、发出 `NewTitle/NewIcon` 后退出，watcher 列表从 2 项自动清理回原有 1 项（`NameOwnerChanged` 生效），mote-shell 日志无错误；见 [tray-lifecycle.md](evidence/session-metrics-preview-live/tray-lifecycle.md)。
- 增量更新与压力实测（2026-12-18）：item 信号改为解析 `sender+path` 并用 `GetNameOwner` 映射到单个 address，只重读对应 item（不再触发全量读取）；watcher 信号仍做注册/注销全量刷新。Live VM 启 15 个 fake item 达到 16 项上限，退出后自动清理回原有 1 项；15 秒含 15 次 `NewTitle` 更新窗口内 mote-shell PSS 约 13.15 MiB，CPU 630 ms（4.2% 单核，TCG 下含更新风暴），静止仅 1 tick；见 [tray-stress.md](evidence/session-metrics-preview-live/tray-stress.md)。
- 事件合并与最终状态校准（2026-12-18）：50ms 合并窗口 + 300ms 静默后一次全量对账；同一 15 项 `NewTitle` 压力窗口从 630ms CPU / 26+11 次切换降到 290ms CPU / 5+2 次切换（PSS ~12.85 MiB），见 [tray-stress.md](evidence/session-metrics-preview-live/tray-stress.md)。
- 极端风暴验证（2026-12-18）：3 个 item 各 1000 次 `NewTitle`（共 3000 次）15 秒窗口内 PSS 稳定约 12.85 MiB，CPU 约 1040ms（6.93% 单核，TCG）、切换 10/7，结束后清理回 1 项且日志为空；有界队列满时丢弃可合并事件并靠最终对账修正；见 [tray-burst.md](evidence/session-metrics-preview-live/tray-burst.md)。
- 限流实测（2026-12-18）：同一 3000 次风暴下 200/s 限制生效，日志记录 `200 allowed/s, 2800 dropped/s`，mote-shell CPU 由约 1040ms 降到 330ms（TCG）、PSS 约 12.74 MiB，最终列表清理回 1 项；见 [tray-rate-limit.md](evidence/session-metrics-preview-live/tray-rate-limit.md)。
- watcher 重连（2026-12-18）：托盘线程改为失败/流结束后 500ms→5s 指数退避重试，并重新尝试持有标准 watcher；UI 关闭才停止，空闲无轮询。
- 右键/DBusMenu（2026-12-18）：SCTK `button 0x111` 转 CPUI secondary click；右键读取 SNI `Menu` 路径，`AboutToShow` + `GetLayout` 解析有界菜单树（64 节点/深度 3/标签 80 字符）并用 CPUI context menu 渲染，点击发 `com.canonical.dbusmenu.Event(clicked)`，失败回退 `ContextMenu(0,0)`。
- 极端输入硬上限（2026-12-18）：事件队列 64、item 信号每秒最多放行 200 条并记录攻击速率、50ms 合并、每批最多 4 项、300ms/2s 对账；详见 [安全与事件文档](mote-shell-security-and-events.md) §5.1。
- 待补：截图验证标题/图标视觉更新、完整 DBusMenu/右键菜单、真实 tray 应用验证。

## 3. 验证计划与判定门槛（未测前不宣称取代 Ironbar）

1. **功能对等**：菜单/启动器、工作区增删与激活、时钟、托盘注册/退出/图标变化、控制中心打开/关闭、重复启动保护、无 watcher/晚启动 watcher；验证关闭控制中心后内存/连接释放。
2. **资源对比**（同一 Labwc 会话、相同字体/CSS、是否包含 tray 分别统计）：`mote-shell --panel` 与 Ironbar 的 60 秒 idle PSS、用户进程组 PSS、CPU ticks、voluntary/nonvoluntary 唤醒；托盘应用进程两边同样计入。
3. **读取路径**：控制中心打开/刷新最长响应、fork 次数、无 D-Bus/缺服务/权限拒绝时的降级；无周期轮询（60 秒内除分钟跳变外无额外唤醒）。
4. **生命周期**：重复启动、面板异常退出、控制中心弹层关闭、tray item 异常退出、会话注销后无残留进程/名字/临时文件。
5. 2026-12-19 已按验证结果将 `mote-shell` 切为默认 provider，并保留 Ironbar 缺失/崩溃自动回退与 `mote-config bar.provider=ironbar` 手动切换；仍需在 HP t628 真机持续复测资源与第三方托盘互操作。

## 4. 一次只验证一个点的实验清单

- [ ] 在本地已有 Live ISO/Arch VM 上运行 `mote-shell --panel`（不拉新镜像），先测空配置 idle PSS/唤醒；
- [x] 图标缓存/尺寸上限/无变化不唤醒（已落地单测）；
- [ ] 实现 item 级信号订阅 + 自带 watcher，比较 tray 静止与高频更新下唤醒/PSS；
- [ ] 验证面板内标准 `StatusNotifierWatcher` 与真实 tray 应用互操作；
- [x] 亮度改直读 sysfs（已落地单测，fallback 保留）；
- [ ] 电池/蓝牙/电源配置改 sysfs/D-Bus 读取，比较控制中心耗时与进程数；
- [ ] 去掉 `nmcli` 路径后的纯 iwd 提示与降级；
- [x] `mote-shell` PKGBUILD、`mote-bar` 默认 provider 与 Ironbar 回退；`mote-config bar.provider` 提供固定配置接口与校验；已加入 `target-packages.x86_64` 和 ISO 工作流构建列表
- [ ] 同一 Labwc 会话做更完整的 Ironbar vs mote-shell 对照并记录原始 TSV/截图。
