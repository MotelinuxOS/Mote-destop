# Mote 原生顶栏技术数据报告（issue #3）

> 日期：2026-12-18/19（UTC）。性质：**阶段性数据报告**；现有数据来自 macOS arm64 上的 QEMU TCG + 旧预览 Live ISO，不是 HP t628 真机或已安装桌面的正式性能成绩。方法/定义见 [performance-budget.md](performance-budget.md)，设计/攻击面见 [mote-shell-security-and-events.md](mote-shell-security-and-events.md) 与 [mote-shell-native-bar-research.md](mote-shell-native-bar-research.md)。

## 1. 测试环境与口径

- 宿主：macOS arm64，QEMU 11.1.4，x86_64 TCG，OVMF UEFI，3072 MiB RAM / 2 vCPU，VNC 仅 127.0.0.1。
- Guest：旧预览 ISO `mote-2026.12.18-x86_64.iso`（SHA-256 `e77b3dd31337a938d6cdb884bdb00b8dfd4062a9daedef4d3c8a2976d64c4794`）；内核 `7.3.9-arch1-1`，`mote` 用户（uid 1000），图形 Live 会话（含安装程序窗口）。
- 采样：`scripts/measure-session`（只读 `/proc`，PSS=`/proc/<pid>/smaps_rollup` `Pss`，CPU=`utime+stime`，`USER_HZ=100` ⇒ 1 tick = 10 ms，上下文切换取 `voluntary/nonvoluntary_ctxt_switches` 差值）；每轮在稳定后按 5 秒间隔采样 15–60 秒。
- 每轮有 **5 个进程 PSS 不可读**（非特权用户读取 smaps 的 `Permission denied`，包括 labwc、部分会话进程）；因此目标/用户 PSS 总和**未包含**这些进程（至少缺 labwc）。
- 对照：同一 Live 会话里 Ironbar 0.19.1-2 与本地离线交叉编译的 `mote-shell` release 二进制（`x86_64-unknown-linux-gnu`，17 MB）。

## 2. 组件基线（旧预览 Live，Ironbar 当前配置）

60 秒采样，目标组件（除不可读进程）：

| 组件 | comm | PSS (KiB) | 约 MiB |
| --- | --- | ---: | ---: |
| 面板 | ironbar | 194818 | 190.25 |
| 桌面 Shell/安装器 | mote-installer | 24083 | 23.52 |
| 输入法 | fcitx5 | 21415 | 20.91 |
| 权限代理 | polkit-gnome-au | 11252 | 10.99 |
| 音频会话 | wireplumber | 9020 | 8.81 |
| 音频 | pipewire | 4020 | 3.93 |
| 音频 | pipewire-pulse | 2027 | 1.98 |
| 合成器/会话启动 | labwc / mote-session-st | 不可读 | — |

- 目标组件 PSS 总和 260.39 MiB；用户进程 PSS 总和 319.71 MiB（29 进程）；最低 `MemAvailable` 2285.81 MiB（总 MemTotal ≈ 2892 MiB）。
- 60 秒空闲增量：Ironbar 376 voluntary / 51 nonvoluntary / 95 CPU ticks；labwc 124 / 25 / 12；polkit-gnome 2 / 0 / 0；其余 0。无重复 comm、PID/starttime 稳定。
- 未观察到常驻 `xdg-desktop-portal*` 进程（是否按需 D-Bus 激活待验证）。

## 3. Ironbar 配置 A/B（同一 Live VM，20 秒采样）

| 配置（start / center / end） | Ironbar PSS (MiB) | 目标组件总 PSS (MiB) | 用户总 PSS (MiB) | Ironbar 增量（vol / nonvol / ticks） |
| --- | ---: | ---: | ---: | ---: |
| current：menu+workspaces / clock / battery+volume+tray | 208.35 | 279.12 | 339.56 | 41 / 23 / 28 |
| no_tray：去掉 tray，其余相同 | 147.69 | 218.45 | 279.76 | 31 / 1 / 12 |
| minimal：仅 menu / clock | 142.80 | 213.59 | 273.98 | 28 / 2 / 15 |

结论：`tray` 模块单独约占 **60.7 MiB PSS** 和多数空闲唤醒；即使最小配置，Ironbar 本体仍约 **142.8 MiB PSS**。详见 [ab-ironbar-configs.md](evidence/session-metrics-preview-live/ab-ironbar-configs.md)。

## 4. 原生 `mote-shell` 顶栏数据

### 4.1 空载基线（60 秒，停 Ironbar 后）

| 指标 | mote-shell --panel | Ironbar minimal | Ironbar current |
| --- | ---: | ---: | ---: |
| 顶栏进程 PSS | **11.58 MiB**（RSS 17.7 MiB） | 142.80 MiB | 208.35 MiB |
| 目标组件 PSS 总和 | 83.02 MiB | 213.59 MiB | 279.12 MiB |
| 用户全部进程 PSS 总和 | 149.22 MiB | 273.98 MiB | 339.56 MiB |
| 空闲 60 秒增量（vol/nonvol/ticks） | 2 / 1 / 7 | 20s: 28 / 2 / 15 | 20s: 41 / 23 / 28 |

限制：`mote-shell` 初测时 Ironbar 已停止，故无 `StatusNotifierWatcher`、**不含 tray 项**；5 个进程 PSS 不可读未计入。详见 [native-panel.md](evidence/session-metrics-preview-live/native-panel.md)。

### 4.2 自带标准 Watcher 与 tray 生命周期

- `mote-shell --panel` 在无其他 watcher 时接管 `org.kde.StatusNotifierWatcher`（`DoNotQueue`，已有 watcher 时退让）；`busctl` 确认拥有者 PID 为 mote-shell、`ProtocolVersion=0`、`IsStatusNotifierHostRegistered=true`。
- 20 秒采样：PSS 12456–12835 KiB（约 12.17–12.53 MiB），log 无错误；单 item 注册与退出清理通过（fake item 退出后 `RegisteredStatusNotifierItems` 从 2 项回到原有 1 项）。
- 16 项压力（原有 1 + 15 fake）：PSS 约 13.15 MiB，列表达到 16 项后退出清理回 1 项；无重复进程。
- 详见 [native-watcher.md](evidence/session-metrics-preview-live/native-watcher.md)、[tray-lifecycle.md](evidence/session-metrics-preview-live/tray-lifecycle.md)、[tray-stress.md](evidence/session-metrics-preview-live/tray-stress.md)。

### 4.3 16 项 `NewTitle` 风暴：合并与最终状态对账

15 秒采样窗口与 15 个 fake item 同时发 `NewTitle` 重叠：

| 版本 | mote-shell PSS | 用户总 PSS | mote-shell CPU | 上下文切换（vol/nonvol） |
| --- | ---: | ---: | ---: | ---: |
| 每个信号都刷新，无合并 | 13.15 MiB | 160.85 MiB | 63 ticks（630ms，4.20% 单核，TCG） | 26 / 11 |
| 50ms 合并 + 300ms/2s 对账 | **12.85 MiB** | 161.53 MiB | **29 ticks（290ms，1.93%）** | **5 / 2** |

说明：含 15 次 `NewTitle` 更新；合并减少约 54% CPU、明显减少上下文切换，PSS 基本持平；最终状态对账保证漏信号修正。

### 4.4 3000 次极端风暴：限流前后

3 个 fake item 各 1000 次 `NewTitle`（共 3000 次），15 秒采样重叠：

| 版本 | mote-shell PSS | CPU（TCG） | 上下文切换 | 日志/结果 |
| --- | ---: | ---: | ---: | --- |
| 有界队列 + 合并，未限流 | 12.85 MiB | 104 ticks（1040ms，6.93%） | 10 / 7 | 无错误；结束列表回 1 项 |
| 加 200/s 信号限流 | **12.74 MiB** | **33 ticks（330ms，2.20%）** | 8 / 10 | `200 allowed/s, 2800 dropped/s`；结束回 1 项 |

限流在解析 header 前只做 O(1) 计数，超出 200/s 的事件不进入 pending/属性读取/UI 重绘；攻击速度通过 stderr/systemd journal 每窗口最多记录一条。详见 [tray-burst.md](evidence/session-metrics-preview-live/tray-burst.md)、[tray-rate-limit.md](evidence/session-metrics-preview-live/tray-rate-limit.md)。

### 4.5 已安装桌面实测（2026-12-19，旧目标根 payload 替换验证）

- 同台一次性 QEMU TCG VM 的已安装桌面（2048 MiB / 2 vCPU、2048 旧离线根、终端 foot 打开），通过只读 payload CD 换入当前源码交叉编译的 `mote-shell` 并停止 Ironbar，验证自研顶栏在真实已安装桌面的运行与美化；详见 [自研顶栏实测与美化](evidence/native-bar-beautify-2026-12-19/README.md)。
- 进程占用：`mote-shell --panel` PSS **15.81 MiB** / RSS 26.56 MiB；同盘旧 Ironbar PSS 217.18 MiB / RSS 219.2 MiB。UID 1000 可读进程 PSS 总和由 403.8 MiB 降到 **212.6 MiB**；`MemAvailable` 由 1,431.96 MiB 升到 **1,539.36 MiB**（+107.4 MiB）。
- 60 秒空闲 `vmstat 5 13`：`us 0 / sy 0–1 / id 99–100`（多数 100），无 swap/块 IO，上下文切换约 44–68/s（Ironbar 旧基线约 54–70/s），中断约 122–145/s。
- 视觉/布局：42px 高、表面色+1px 底部分隔线、品牌/工作区边框组、时钟徽标、托盘/电池/控制中心描边小控件、<800px 紧凑布局；默认首次登录 seed 深色鸢尾紫外观（可切回浅色）。快照见 `components/mote-shell/tests/snapshots/macos/panel*.png`。
- 限制：旧离线根 + payload 验证，尚未用最新目标包重建离线源/ISO 复测默认 provider 自动启动；单次 QEMU TCG 样本，非真机/正式预算；QEMU 无电池（电池样式仅预览快照覆盖）。

## 5. 已落地改进与资源边界

- 托盘读取：`Properties.GetAll` 一次取 Status/Title/IconPixmap（失败回退逐属性）；64px 图标上限/24px 目标与按 address+hash 缓存；标题去控制字符并限 120 字符；watcher 上限 64 item / 8 host；`NameOwnerChanged` 清理；item 信号按 sender+path+GetNameOwner 映射到单个 address 仅增量更新；50ms 合并、300ms 静默 + 2s 强制对账；200/s 信号限流 + 有界队列(64) + 每 flush 最多 4 项；watcher 失败 500ms→5s 退避重连。
- 右键/DBusMenu：右键走 CPUI secondary click，读取 SNI `Menu` 执行 `AboutToShow`/`GetLayout`，解析 ≤64 节点/深度 3/标签 80 字符菜单树并以 CPUI context menu 渲染，点击发 `Event(clicked)`；失败回退 `ContextMenu(0,0)`（尚未做真实第三方菜单/图标验证）。
- 系统读取：亮度/电池直读 sysfs；蓝牙优先 BlueZ 系统总线 `Powered`，fallback `bluetoothctl`；PowerProfiles 优先 D-Bus `ActiveProfile`，fallback CLI；工具缺失不 fork；控制中心仅在打开/操作时读取，无常驻轮询。
- 默认 provider：`packages/mote-shell/PKGBUILD`；`mote-bar` 读取 `$XDG_CONFIG_HOME/mote/bar` `provider=ironbar|mote-shell`（默认 `mote-shell`），原生缺失/崩溃回退 Ironbar；`mote-config bar.provider` 提供受控切换。
- 完整资源上界表见 [mote-shell-security-and-events.md §5.1](mote-shell-security-and-events.md#51-极端输入下的资源硬上限)。

## 6. 未验证项 / 下一阶段

1. 在**已安装 Mote 桌面**（非 Live 安装器）和 **HP t628 真机** 上复测 idle PSS/唤醒/首帧延迟/功耗；已安装桌面 QEMU TCG 单样本已补（§4.5），真机/正式多轮仍待；当前 TCG 数据不能外推。
2. 真实 tray 应用（Fcitx5/网络/音量/聊天类）的图标/标题/状态更新、Passive 切换、右键 DBusMenu 实际互操作与图标渲染截图。
3. 长时间会话（锁屏/重登/切换用户/注销）下的进程/缓存/线程生命周期与无泄漏检查。
4. 恶意/慢 item 超时隔离与 watcher 替换恢复的端到端测试。
5. 2026-12-19 已按验证结果将 `mote-shell` 设为默认 provider，并将 `mote-shell` 加入 `mote-session`/`mote-desktop` 依赖、`target-packages.x86_64` 与 ISO 工作流构建列表；Ironbar 保留为自动回退与显式替代。
6. 最终发布验收时补齐本报告数据并复核 300–400 MiB 产品目标（当前仅 Live 初步证据，5 个进程 PSS 不可读，不能判定达标）。
