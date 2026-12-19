# 桌面组件复用审计：现成项目 vs 自研

状态：提案 · 2026-12-18。依据 [ADR 0001](decisions/0001-arch-baseline.md)、[ADR 0002](decisions/0002-desktop-installer.md) 与 [整机路线](system/README.md) 的约束：Arch 官方仓库优先、Wayland 原生、轻量、事件驱动、无 Electron/常驻 WebView、包可替换；**能力可由受维护上游提供，不要求每件工具都用 Rust 重写**。

文中包版本、依赖数量来自 2026-12-18 查询 Arch 官方仓库 API；**不是性能实测**。最低标准硬件见 [performance-budget §1.1](performance-budget.md#11-维护者指定的最低标准参考机2026-12-18-ssh-只读探测)（HP t628：Celeron J1900 / 4GB / 1080p 核显）。

## 决策阶梯

1. 直接用 Arch 官方仓库中的上游项目；
2. 配置 / 主题化（labwc 配置、Ironbar 模块、GTK 主题等）；
3. 薄封装或插件（菜单项、CLI 包装、聚合启动器），不复制其逻辑；
4. 最小 fork 并持续同步上游（如 Flea）；
5. 仅当无可用候选且在同一硬件上实测有明确收益，才自研并记录原因。

每个候选先核对：官方仓库与依赖成本、许可兼容、Wayland/layer-shell/portal/XDG、无守护进程与轮询、实测空闲 PSS/CPU 与首开延迟、可替换/独立打包、中文输入与基本无障碍。

## 现状与替代对照

> **2026-12-19 更新**：根据 `mote-shell` 面板验证结果，默认 `bar.provider` 已从 Ironbar 切为 `mote-shell`（缺失/崩溃自动回退 Ironbar，仍可用 `mote-config bar.provider=ironbar` 手动切换）；下文筛选表保留 2026-12-18 的审计记录。

| 领域 | 当前选择 / 自研 | Arch 官方 `extra` 候选（已核对） | 审计结论与下一步 |
| --- | --- | --- | --- |
| 合成器 / 会话 | Labwc（上游） | labwc 0.20.3-2、sway 1.12-4、wayfire 0.11.0-1、river 0.5.2-1、hyprland 0.57.2-5 | 保持 Labwc，自研会话包装只负责启动顺序与环境；不写合成器 |
| 顶栏 / 面板 | `mote-shell` CPUI 顶栏（默认 provider）；Ironbar（回退/替代） | Ironbar 0.19.1-2（15 depends，Rust/GTK4）、Waybar 0.16.0-3（41 depends）、nwg-panel 0.12.4-1（16 depends，GTK3） | 2026-12-19 按验证结果切为默认 `mote-shell`，保留 Ironbar 自动回退与 `mote-config bar.provider` 切换；继续在 HP t628 复测 idle PSS/CPU/首帧与真实托盘菜单 |
| 启动器 | fuzzel（默认依赖）；`mote-launcher` 自研 | fuzzel 1.15.0-5（9 depends）、wofi 1.5.3-1、rofi 2.1.2-1 | 默认继续 fuzzel（layer-shell、轻量）。`mote-launcher` 目前缺 layer-shell 能力，只有中文检索/别名带来实测收益时才保留为可选；不双默认 |
| 通知 | mako（默认依赖） | mako 1.11.0-1（7 depends）、swaync 0.12.7-1、dunst 1.13.2-3 | 保持 mako；不自研通知服务 |
| 锁屏 / 空闲 / 显示输出 | 尚未定稿 | swaylock 1.8.6-1（5 depends）、gtklock 5.0.1-1（4 depends）、swayidle 1.9.1-1、kanshi 1.9.0-1、wdisplays 1.3.0-1、wlr-randr 0.5.0-1 | 直接复用上游组合；登录/认证不自研，避免假认证界面 |
| 设置中心 | `mote-settings` CPUI 自研 | labwc-tweaks 0.2.0-1（7 depends，labwc GUI 设置）、nwg-look 1.2.1-1（12 depends）、nwg-displays 0.5.0-1、pavucontrol 6.2-2、blueman 2.4.6-2、nm-connection-editor 1.36.0-2、lxqt-config 2.5.1-1 | `mote-settings` 收缩到外观、默认应用、关于等跨域薄壳；显示/音频/蓝牙/网络等页面优先调用上游工具或独立上游程序。**先定网络栈**：当前会话配置走 `systemd-networkd`+`iwd`，而 `mote-shell` 调 `nmcli`，纯 iwd 下本来就不可用；选一个栈前不加深自研网络界面 |
| 软件中心 / 更新检查 | `mote-software` CPUI 薄前端 + 原生 pacman | pacman-contrib 1.13.1-1（含 `checkupdates` 等脚本）、arch-audit 0.2.0-5（5 depends）、reflector 2023-5；gnome-software 51.1-1（20 depends）、discover 6.8.4-1（32 depends） | 保留薄 UI，不重写依赖解析；更新/安全只读检查复用 `checkupdates`、`arch-audit`，安装卸载继续 pacman。`gnome-software`/`discover` 可用但偏重/偏 DE；`pamac`/`bauh` 不在官方仓库，不进基线。对标 [Shelly](#软件中心对标shelly-与-mote-catalog) 时承认功能广度差距，按下方清单补元数据/事务预览/CLI，不引入 AUR/Flatpak 默认后端 |
| 文件管理器 | Flea fork（上游 Rust+GPUI，MIT） | Thunar 4.20.11-1（9 depends）、PCManFM 1.4.0-2、Nemo 6.8.6-1、Nautilus 51.2-1、Dolphin 26.12.0-1、yazi 26.9.1-2 | 按 ADR 0002：Flea 通过 CPUI 对照与实测前不默认；目录已推荐 Thunar。不要再新写第三个文件管理器；Flea 只做小范围适配并跟踪上游 |
| 截图 / 共享 | grim/slurp/wl-clipboard + 薄脚本（已在用） | grim、slurp、wl-clipboard、xdg-desktop-portal-wlr / -gtk | 保持薄脚本；不自研截图后端或 portal |
| 登录 / 安装器 | greetd + tuigreet；薄安装器按 ADR 0002/0003 | greetd 0.10.3-2、greetd-tuigreet 0.11.2-1、sddm 0.21.0-7；`archinstall` 不预装（Live 精简，在线模式走 `pacstrap`） | 维持既定决策；不自研登录认证、分区/引导底层（复用 arch-install-scripts、systemd-boot、官方工具） |
| UI 工具包 / 绘制 | CPUI（Rust）；Flea 用 GPUI；依赖 GTK3/GTK4/gtk4-layer-shell | GTK4 + gtk4-layer-shell 1.3.0-1、GPUI（Flea 上游）、现有 CPUI | 不再自研新的 toolkit 基础设施；每组件按实测 PSS/首帧、输入法、无障碍选择；不为统一外观把全部上游程序重写一遍 |

当前不在 Arch 官方仓库、不能直接进基线的候选（2026-12-18 查询）：`sfwbar`、`walker`、`pwvucontrol`、`pamac`、`bauh`；若将来需要，必须单独建 PKGBUILD/上游跟踪与许可核对，不默认启用。

## 在 HP t628 上按同一 Labwc 会话补测

已在 HP t628 上采集上游最小栈（labwc/foot/fuzzel/mako）的隔离 headless 空载 PSS/CPU/切换首轮基线，记录在 [performance-budget §1.2](performance-budget.md#12-最低标准参考机隔离-labwc-首轮空载基线2026-12-18非-arch仅外围参考)；以下自研 vs 上游对照与首帧/延迟仍待测。方法与 [performance-budget](performance-budget.md) 一致（同一 Labwc 会话、冷/暖缓存分开、保留失败样本、p50/p95）：

1. `mote-shell` 顶栏 vs Ironbar：稳定 60 秒 idle PSS、CPU 时间、上下文切换；首帧与按钮响应延迟；确认托盘 watcher 依赖计入两端。
2. `mote-launcher` vs fuzzel：空查询/中文查询 `wjglq`/零结果的窗口登记、首帧、首次选择延迟；内存占用与 layer-shell 行为。
3. `mote-settings` 与上游工具：只保留真正需要品牌一致性的页面；逐项列出上游可替代能力与缺口。
4. `mote-software` + pacman-contrib：只读更新检查耗时与失败/离线表现，不得触发 `-Sy` 部分升级。
5. 文件管理：Thunar vs Flea（CPUI）同目录同 100,000 文件 fixture；Flea 未通过前维持 Thunar 推荐。

当前参考机是 Linux Mint 27（非 Arch），这些只作外围体验/最低硬件门槛判断，正式成绩仍需在一次性 Arch/Mote 环境复测。

## 筛选结论（2026-12-18）

筛选门槛：HP t628 级别可运行、优先 Arch 官方 `extra`、轻量/事件驱动、无 WebView 与常驻轮询、认证与包管理不自研、可替换；自研组件若不能在 HP t628 上证明比同职责上游更轻/更快，就不进默认主线。**没有实测数据的组件只给结构筛选结论，不宣称性能达标。**

### 定为主线（上游现成）

| 领域 | 选定 | 依据 |
| --- | --- | --- |
| 合成器 | Labwc | 已在 `mote-desktop`；HP t628 隔离 headless 空载 20.07 MiB PSS / 60 s，0 tick CPU |
| 面板 / 顶栏 | Ironbar | `extra` 0.19.1-2，Rust/GTK4/layer-shell，15 depends；已在 `mote-desktop` 默认依赖；不自研面板 |
| 启动器 | fuzzel | `extra` 1.15.0-5，9 depends；HP t628 隔离空载 8.34 MiB PSS / 30 s，0 CPU；支持 layer-shell |
| 通知 | mako | `extra` 1.11.0-1，7 depends；HP t628 隔离空载 1.76 MiB / 30 s；不自研通知服务 |
| 终端 | foot | `extra` 1.28.0-2，8 depends；HP t628 单窗口 10.39 MiB / 30 s；2026-12-18 Arch VM headless 初步实测 12.11 MiB / 30 s、Sixel 支持、Kitty graphics 不支持（见 [foot-terminal](evidence/foot-terminal/README.md)，非正式成绩） |
| 登录 | greetd + greetd-tuigreet | 已在 `mote-desktop`/`mote-session`；不自研认证界面 |
| 锁屏 / 空闲 | swaylock + swayidle | `extra`，依赖 5 / 2 个（wayland/pam/cairo；systemd/wayland）；wlroots/Labwc 原生组合，不引入新协议栈 |
| 网络栈 | systemd-networkd + iwd；Wi-Fi 管理用 `impala`（TUI） | `impala` 0.9.0-1 在 `extra` 且依赖 `iwd`；保持无 NetworkManager，不采用 `mote-shell` 现有 `nmcli`/Wi-Fi 保存配置路径 |
| 音量 / 亮度 / 电源 | `wpctl`、`brightnessctl`、`power-profiles-daemon`（`powerprofilesctl`） | 均在官方 `extra`；`mote-shell` 已调用其 CLI，不重写音频/亮度/电源后端；`pavucontrol` 作为可选高级音频 GUI |
| 蓝牙 | `bluetoothctl` 基础连接；`blueman` 作为可选配对 GUI | `blueman` 2.4.6-2 在 `extra`（HP 已装）；不自研配对向导 |
| 显示输出 | `wdisplays`（设置页已打开）；`wlr-randr`/`kanshi` 可选 | 均在官方 `extra`；不自研输出配置 |
| 只读更新/安全检查 | `pacman-contrib`（`checkupdates`/`paccache`）+ `arch-audit` | 官方 `extra`；安装卸载仍由 `pacman` 执行，不自研依赖解析/更新器 |
| 截图 / 共享 | grim + slurp + wl-clipboard + 薄脚本（已有） | 已在默认依赖；不自研截图后端 |
| 文件管理器 | Thunar（默认推荐） | 官方 `extra` 4.20.11-1，9 depends；`catalog.toml` 已推荐。Flea fork 在 CPUI 对照与实测通过前不默认 |

### 自研保留但收缩 / 降级

| 组件 | 筛选结论 |
| --- | --- |
| `mote-shell` | 2026-12-19 按验证结果切为默认顶栏 provider，保留 Ironbar 自动回退/显式替代；控制中心只做薄聚合，删除/不扩展 NetworkManager Wi-Fi 配置页，设备页改调已定上游或显示不可用；继续在 HP t628/Arch 复测 |
| `mote-launcher` | 移出主线默认：没有 layer-shell 覆盖能力且与 fuzzel 重叠；仅作为可选实验/中文别名检索候选，需先在 Arch 会话实测且不替代 fuzzel |
| `mote-settings` | 只保留外观、默认应用、关于/系统信息、快捷键只读等跨域薄壳；显示/音频/蓝牙/网络/电源配置改为启动上游工具或交控制中心；网络页按 iwd + `impala` 重做，不再依赖 `nmcli` |
| `mote-software` | 保留为 `pacman` 的薄 UI；更新/安全只读检查调用 `checkupdates`/`arch-audit`，不自研更新引擎或 AUR helper；继续由 `mote-catalog` 仓库构建 |
| `mote-style` | 保留共享外观合同，仅服务 Mote 薄组件；不扩展为替换全部 GTK/Qt 主题的全局主题层 |
| Flea fork | 不默认；仅跟踪上游做最小适配，CPUI 对照与 HP t628/Arch 基准通过后再评估是否替代 Thunar |
| `mote-installer` | 按 ADR 0002/0003 保持 live-only 薄安装器；不进入目标桌面依赖 |
| CPUI | 只为上述自研薄壳提供 UI；不再扩展成新 toolkit 重写上游面板/启动器/设置/文件管理器 |

### 软件中心对标：Shelly 与 mote-catalog

2026-12-18 查阅 [Shelly-ALPM](https://github.com/Seafoam-Labs/Shelly-ALPM)、[Seafoam Labs 页面](https://www.seafoam-labs.org/shelly-alpm) 与 [AUR: shelly](https://aur.archlinux.org/packages/shelly)。**结论：Shelly 是本领域成熟且优秀的项目，mote-catalog 在功能广度和成熟度上明显不如它；两者定位不同，不应宣传为竞品或宣称超越。**

| 维度 | Shelly（1.3k stars，GPL-3.0，Zig + Vala + GTK4） | mote-catalog（Mote 自研许可，Rust + CPUI） |
| --- | --- | --- |
| 目标 | 面向所有 Arch 用户的通用包管理器，替代 pacman 的日常交互 | Mote 发行版的受控软件目录，安装器/软件中心/自建包仓库的单一数据源 |
| 包操作 | 原生 libalpm/RLPM 后端，搜索/筛选/安装/更新/卸载，仓库同步，事务与降级 | 只做目录白名单 + 调用原生 `pacman -S/-R`；不 `-Sy`、不改 `pacman.conf` |
| 软件来源 | 官方仓库 + AUR（PKGBUILD 审阅/隔离构建/依赖与 checksum 工具）+ 可选 Flatpak/AppImage/fwupd | 仅官方 `core`/`extra` 与 Mote 签名 `[mote]` 仓库；`pending` 条目强制禁止安装 |
| 维护体验 | 更新预览、批量升级、缓存清理/purify、多包降级、`--json`/自动化 CLI、通知托盘 | 只读更新检查计划复用 `checkupdates`/`arch-audit`；无 AUR/Flatpak 默认后端、无常驻服务 |
| 与安装器/离线 | 独立桌面工具，不负责安装介质 | 同一 `catalog.toml` 驱动离线安装器选装与软件中心，选择进入不可变安装方案 |
| 进入 Mote 基线 | 否：GPL-3.0 许可与依赖体量（GTK4/Zig/Vala、37 个运行时依赖）及 AUR/Flatpak 默认模型不符合 ADR 0001/0004 的轻量与基线边界；是否允许作为可选上游包需单独许可/依赖审查 | 默认随 `mote-desktop` 提供 |

需要向 Shelly 学习、按优先级补齐的能力：

1. **包详情元数据**：版本、仓库、大小、依赖、许可、来源、已装/可装/更新状态（当前只有静态描述与示意预览图）；
2. **事务计划预览**：将安装/升级/移除什么、下载体积、空间与冲突，确认后再授权；
3. **更新检查与安全提示**：继续复用 `checkupdates`/`arch-audit` 的只读结果，不自研更新引擎；
4. **CLI 与 JSON 自动化**：扩展 `motectl`，与软件中心/安装器共用目录与计划校验，不维护第二套包数据库；
5. **可选扩展架构**：Flatpak/AUR/AppImage/fwupd 如若考虑，只能作为默认不装的可选后端，先经 ADR 评审，不能破坏 ADR 0001/0004 的所有权与来源白名单；
6. **维护体验**：降级、缓存清理、离线更新等按 D2/D4 验收决定，不在本轮直接引入。

一句话定位：

> Shelly 是面向 Arch 用户的优秀通用包管理器，成熟度和功能广度都比我们强；`mote-catalog` 不竞争通用包管理，而是 Mote 发行版的受控软件目录和安装器/软件中心/签名仓库的单一数据源。功能少是安全边界与资源取舍，但元数据、事务预览和 CLI 体验要向 Shelly 学习。

### 明确不纳入主线

- Waybar / nwg-panel / sfwbar（面板已有 Ironbar；sfwbar 不在官方仓库）。
- wofi / rofi / walker（启动器已有 fuzzel；walker 不在官方仓库）。
- swaync / dunst（通知已有 mako）。
- gtklock（保留备选，但默认组合选 swaylock）。
- `gnome-software` / `discover`（官方仓库存在但偏重/绑定 DE）；`pamac` / `bauh` 不在官方仓库。
- NetworkManager / `nm-connection-editor`（与已选 systemd-networkd + iwd 冲突）；决定保持 `nmcli` 的 `mote-shell` 功能必须移除或改写，不能两套网络栈并存。
- `pavucontrol`/`blueman` 不强塞进必装（按需安装/可选上游 GUI）；`lxqt-config`、`nwg-look`、`nwg-displays` 不集成主线；`labwc-tweaks` 作为可选进阶工具（Qt6-base 依赖较重，不进默认）。
- Nautilus / Nemo / Dolphin / PCManFM 不替代 Thunar；`yazi` 可作可选终端文件管理器，不默认。

### HP t628 剩余测试状态

- 已完成：上游最小栈 `labwc` / `foot` / `fuzzel` / `mako` 隔离 headless 空载基线（见 [performance-budget §1.2](performance-budget.md#12-最低标准参考机隔离-labwc-首轮空载基线2026-12-18非-arch仅外围参考)）。
- 尚不能在该机直接测：Ironbar、Thunar、`mote-shell`/`mote-launcher`/`mote-settings`/`mote-software`/Flea 未安装或未构建；Mint 缺少 `pkg-config` 的 glib/gtk4 开发库且无 `pacman`，本机 Rust 1.93 不足以在无开发包环境直接编译 CPUI 组件。后续需在经授权的测试安装或一次性 Arch 环境补测自研 vs 上游、首帧/首次操作延迟；不得把上述结构筛选当成性能结论。
