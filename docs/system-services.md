# 系统服务与启动流程

状态：D0 提案 · 2026-12-18。原则：**只保留必要服务；能 D-Bus / socket / 显式启动就不常驻；禁止定时轮询状态**。本文件所有 unit 名称与包内文件均已检查 2026-12-18 的 Arch 官方包；未实测的启动行为标为“待验证”。

## 1. 启动链路总览

```text
UEFI firmware -> systemd-boot -> linux + initramfs (Plymouth Mote splash)
  -> systemd (PID 1)
       -> systemd-udevd / systemd-journald / systemd-logind / dbus  （基础单元）
       -> systemd-networkd (+ systemd-resolved, systemd-timesyncd)   （基线启用）
       -> greetd.service (Alias=display-manager.service)              （基线启用）
            -> tuigreet (greeter 用户)
                 -> 用户登录 / 选择会话
                      -> mote-session（Mote 自建会话包装脚本）
                           -> 设置并导入 XDG_CURRENT_DESKTOP / WAYLAND_DISPLAY 等环境
                           -> labwc
                                -> /etc/xdg/labwc/autostart + ~/.config/labwc/autostart
                                     -> systemctl --user start graphical-session.target
                                     -> labwc-session.target
                                     -> ironbar.service（unit 无 [Install]，必须显式 start）
                                     -> swaybg（可选，Mote Grid 默认壁纸）
                                     -> mako（显式启动并应用 Mote Grid 默认样式）
                                     -> polkit-gnome（无 unit，会话脚本启动）
                                     -> pipewire / pipewire-pulse / wireplumber（用户单元）
```

- Plymouth 只在启动阶段运行（initramfs 到 greetd 前），退出后不常驻；主题使用 Arch 官方 `plymouth` 自带的 `script` 插件和少量 PNG 精灵，没有全屏位图背景。
- D-Bus 激活型（不常驻，有请求才启动）：`xdg-desktop-portal`、`xdg-desktop-portal-wlr`、`xdg-desktop-portal-gtk`、`xdg-document-portal`、`xdg-permission-store`、`polkit.service`、`udisks2.service`。
- 按需启动（用户操作）：`fuzzel`（键绑定/菜单）、`foot`（终端）。

已验证的包内事实：
- `greetd.service` 来自 `greetd` 包：`Alias=display-manager.service`；`Conflicts=getty@tty1.service`；`Restart=always`。
- `labwc` 包提供 `usr/lib/systemd/user/labwc-session.target`（`BindsTo=graphical-session.target`）与 `usr/share/xdg-desktop-portal/labwc-portals.conf`。
- `ironbar.service` 来自 `ironbar` 包：`PartOf/After/Requisite=graphical-session.target`，**无 `[Install]` 段**，不能通过 `systemctl --user enable` 自动启动，需由会话显式 `start`。
- `mako.service` 来自 `mako` 包：`PartOf=graphical-session.target`、`Type=dbus`、`BusName=org.freedesktop.Notifications`；包内另有 `/usr/share/dbus-1/services/fr.emersion.mako.service`。
- `xdg-desktop-portal-wlr.service` 有 `ConditionEnvironment=WAYLAND_DISPLAY`，由 D-Bus 激活。
- `pipewire.service`（`Also=pipewire.socket`、`WantedBy=default.target`）、`pipewire-pulse.service`（`Also=pipewire-pulse.socket`）、`wireplumber.service`（`WantedBy=pipewire.service`，`Alias=pipewire-session-manager.service`）。
- Arch Linux 默认不使用 systemd preset 自动启用大部分服务（Arch Wiki `Systemd`）；因此 Mote 必须通过安装器或软件包明确启用，不能假设装完即生效。

## 2. 系统级服务（system unit）

| Unit | 来源 | 职责 | 启动方式 | 默认启用 | 必要性与成本说明 |
| --- | --- | --- | --- | --- | --- |
| `systemd` 核心单元 | `systemd`（`base`） | PID 1、`systemd-udevd.service`（设备热插拔）、`systemd-journald.service`（日志）、`systemd-logind.service`（会话/电源） | systemd 固定依赖，随启动启动 | 是（无法禁用） | 发行版基石；事件驱动，无常规定时任务 |
| `systemd-networkd.service` | `systemd` | 有线 DHCP/静态地址、链路事件 | systemd 单元；`enable` | 是（首期有线基线） | 用于首期联网；基于 netlink 事件，无轮询。**不启用** `systemd-networkd-wait-online.service`（避免拖慢启动），除非有明确依赖 |
| `systemd-resolved.service` | `systemd` | DNS 解析；`/etc/resolv.conf` stub | systemd 单元；`enable` | 是 | 事件/D-Bus；与 networkd 配套。若确认不需要 DNS stub，D1 可评估改为 networkd 提供的 `/run/systemd/resolve` 配置，减少一个常驻进程 |
| `systemd-timesyncd.service` | `systemd` | NTP 时间同步（TLS 证书校验依赖正确时间） | systemd 单元；`enable` | 是 | 小型内建 NTP 客户端；不额外安装 chrony |
| `greetd.service` | `greetd`（extra） | 登录守护进程，启动 `tuigreet` greeter，拉起用户会话 | `systemctl enable greetd.service`（创建 display-manager alias） | 是 | 必要：唯一登录入口；常驻一个轻量进程 |
| `dbus.service`（系统总线） | `dbus`（core，`systemd` 依赖） | 系统 D-Bus 总线 | `dbus.socket` 激活 / systemd 依赖 | 是（基础） | polkit/udisks2 等依赖；`dbus-broker`（core 37-3）是可选的替代实现，D1 不默认切换 |
| `polkit.service` | `polkit`（extra） | 授权决策 | **D-Bus 激活**（`org.freedesktop.PolicyKit1`） | 否，按需 | 仅授权请求时启动；不要轮询 |
| `udisks2.service` | `udisks2`（extra，Flea 依赖） | 可移动设备挂载/加密盘解锁 | **D-Bus 激活** | 否，按需 | 由 Flea/系统工具触发；如不使用可完全不装 |
| `bluetooth.service` | `bluez`（extra） | 蓝牙栈 | 显式 enable | 否（未安装） | 可选；有需求才装 |
| `NetworkManager.service` | `networkmanager`（extra） | 图形/多连接网络管理 | 显式 enable | 否（首期不装） | 与 `systemd-networkd` 二选一；启用前须禁用 networkd 对同一网卡的管理 |
| `sshd.service` | `openssh`（core） | 远程 SSH | 显式 enable | 否（不安装） | 减少攻击面；调试需求由用户自行安装启用 |
| `cups.service`、`avahi-daemon.service`、`fwupd.service`、`ModemManager.service` | 未列入基线 | — | — | 否 | 默认不安装，仅按用户需求增加 |
| `systemd-oomd.service` | `systemd` | 内存压力响应（PSI） | 可选 enable | 否（D1 评估） | 低内存机器保护；启用前确认其资源开销并纳入测量 |
| `fstrim.timer` | `systemd`/`util-linux` | 周期性 TRIM | 可选 timer | 否 | 非必要；SSD 可按需启用，需评估是否违背“禁止轮询”原则（timer 为周期性事件） |

## 3. 用户级服务（user unit）

| Unit | 来源 | 职责 | 启动方式 | 默认启用/启动 | 说明 |
| --- | --- | --- | --- | --- | --- |
| `pipewire.service` + `pipewire.socket` | `pipewire`（extra） | 音频/视频服务 | 用户会话启用（`systemctl --user enable pipewire.service pipewire-pulse.service wireplumber.service`） | 是 | 需要音频；socket 与 service 由 `Also` 关联；空闲不做取数轮询 |
| `pipewire-pulse.service` + socket | `pipewire-pulse` | PulseAudio 兼容 | 同上 | 是 | 兼容 PulseAudio 客户端 |
| `wireplumber.service` | `wireplumber` | PipeWire 会话策略 | 同上 | 是 | 由 `pipewire.service` 依赖拉起 |
| `graphical-session.target` / `labwc-session.target` | `labwc`（extra） | 会话目标，管理桌面用户服务生命周期 | 会话脚本显式 `systemctl --user start graphical-session.target`；随后启动 `labwc-session.target`（具体顺序 D1 实测确认，Arch Wiki labwc 示例为启动 `labwc-session.target`） | 会话期 | 被动目标，不常驻进程 |
| `ironbar.service` | `ironbar`（extra） | 面板 | **必须显式** `systemctl --user start ironbar.service`（无 `[Install]` 段；要求 `graphical-session.target` 已 active）；`mote-session` 提供 Mote Grid 默认配置/CSS，用户配置优先 | 会话期 | 常驻面板进程；面板默认配置不启用 `sys_info` 轮询模块；资源成本纳入性能基线 |
| `mako.service` | `mako`（extra） | 通知守护进程 | 会话脚本显式以 Mote 配置启动，用户配置优先；无命令时回退 D-Bus/systemd 激活 | 会话/按需 | 单一通知进程；`mote-session` 提供方形 Mote Grid 样式 |
| `xdg-desktop-portal.service` | `xdg-desktop-portal`（extra） | Portal 主服务 | **D-Bus 激活**（`org.freedesktop.portal.Desktop`），`PartOf=graphical-session.target` | 按需 | 不常驻；由 portal 请求触发 |
| `xdg-desktop-portal-wlr.service` | `xdg-desktop-portal-wlr`（extra） | 截图/屏幕共享后端 | D-Bus 激活；`ConditionEnvironment=WAYLAND_DISPLAY` | 按需 | 需要会话环境包含 `WAYLAND_DISPLAY` |
| `xdg-desktop-portal-gtk.service` | `xdg-desktop-portal-gtk`（extra） | 文件选择/设置等后端 | D-Bus 激活 | 按需 | 由 portal 配置路由（见 §4） |
| `xdg-document-portal.service`、`xdg-permission-store.service` | `xdg-desktop-portal`（extra） | 文档门户/权限存储 | D-Bus 激活 | 按需 | 文件选择器、沙箱应用需要 |
| `polkit-gnome` | `polkit-gnome`（extra） | GUI 授权代理 | 无 systemd 单元；由 labwc autostart/会话脚本启动 | 会话期 | 需要保持常驻以响应授权弹窗；若不需要交互授权可延迟启动 |
| `foot-server.service` / `.socket` | `foot`（extra） | foot 服务端模式（单实例终端） | socket 激活或手动 | 否（默认不启用） | 基础终端不需要 |
| `swaybg` | `swaybg`（extra） | 壁纸 | 会话脚本调用 `mote-wallpaper apply`，由 helper 读取 `$XDG_CONFIG_HOME/mote/wallpaper` 并启动/替换单个 `swaybg` | 默认会话 | 无守护进程、无轮询；helper 只管理自己 PID 文件记录的 `swaybg`；缺失 `swaybg` 或壁纸时跳过，保持可替换 |
| `swaylock` / `swayidle` | extra | 空闲锁定/DPMS | 会话脚本启动 `mote-idle`；`mote-idle` 读取 `$XDG_CONFIG_HOME/mote/screensaver` 后 `exec swayidle`，默认空闲 600 秒调用 `mote-wallpaper lock` | 会话 | 锁屏使用当前壁纸/底色，配置损坏时仍以安全默认底色锁定；超时由 `mote-config` 的 `screensaver.timeout/lock_timeout` 配置，下一次登录生效；swayidle 使用超时事件而非轮询 |
| `mote-screensaver` | Mote 自建 | 空闲屏保动画（非认证） | `mote-idle` 默认在空闲 300 秒后按需启动（`screensaver.enabled=on`）；输入、`mote-wallpaper lock` 或睡眠前退出 | 仅屏保显示期间 | 单进程 Wayland overlay，无全屏位图、无轮询、非常驻；不接收凭据，真正锁屏仍由 `swaylock` 完成；每 700 ms 推进网格扫描，减弱动态时每分钟刷新；锁屏进程存在时不启动 |
| `fuzzel`、`foot` | extra | 启动器、终端 | 键绑定/菜单按需启动 | 否 | 不常驻 |
| `xdg-user-dirs-update.service` | `xdg-user-dirs`（extra） | 首次登录初始化用户目录 | 包提供的用户单元/D-Bus?；D1 验证是否自动启动 | 待验证 | 只在需要时创建目录 |

## 4. Portal 路由与环境（关键兼容点）

- `labwc` 包自带 `/usr/share/xdg-desktop-portal/labwc-portals.conf`：
  ```ini
  [preferred]
  default=wlr;*
  org.freedesktop.impl.portal.Inhibit=none
  ```
  该文件仅当 `XDG_CURRENT_DESKTOP` 包含 `labwc` 时被 xdg-desktop-portal 选中。
- `wlr.portal` 的 `UseIn` 已包含 `wlroots`；`labwc.desktop` 的 `DesktopNames=labwc;wlroots`。`gtk.portal` 的 `UseIn=gnome`，但在 `default=wlr;*` 的兜底与 portal 后端自身能力下，文件选择等接口需要 D1/D2 实测；如不工作，Mote 通过 `mote-session` 提供 `$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf` 显式指定：
  ```ini
  [preferred]
  default=gtk
  org.freedesktop.impl.portal.ScreenCast=wlr
  org.freedesktop.impl.portal.Screenshot=wlr
  ```
  具体最终文件与优先级在 D1 验证后固化，不凭印象写入。
- Arch Wiki 要求 compositor 启动前/后把关键环境导入用户 systemd 与 D-Bus：
  ```bash
  systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP
  dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP=labwc
  ```
  否则 `xdg-desktop-portal` 及其后端可能拿不到 `WAYLAND_DISPLAY`/桌面名。Mote 的 `mote-session` 需在正确时机执行并导入其他必要变量（`XDG_SESSION_TYPE=wayland`、`DISPLAY` 等，D1 验证）。
- `gsettings-desktop-schemas` 由 `xdg-desktop-portal-gtk` 依赖自动安装；GTK 主题/设置走 XDG/portal，不依赖桌面 shell。

## 5. 服务白名单与新增流程

新增一个常驻服务前必须填写：
1. 用户可见的必需功能是什么；
2. 能否用 D-Bus/socket/按需启动替代常驻；
3. 是否有定时器/轮询；若是，是否可由事件驱动替代；
4. 实测内存（PSS）与空闲 CPU/唤醒成本；
5. 失败模式与安全影响；
6. 是否与现有服务冲突（如 networkd vs NetworkManager、pipewire-media-session vs wireplumber）。

没有通过上述门槛的服务不进入默认启用列表。

## 6. D1 验证清单（服务相关）

- [ ] 在 Arch VM 中用 `systemctl list-unit-files --state=enabled` 与 `systemctl --user list-unit-files --state=enabled` 记录基线启用项，确认没有非清单服务。
- [ ] 验证 `greetd` → `tuigreet` → `labwc` → `mote-session` 登录链路，注销后无残留进程、无重复实例。
- [ ] 验证 `systemctl --user show-environment` 中 `WAYLAND_DISPLAY`、`XDG_CURRENT_DESKTOP`（含 `labwc`/`wlroots`）。
- [ ] 验证文件选择器（Flea/portal）、截图（grim/slurp + portal）、方案共享 ScreenCast 接口、音频（PipeWire）工作。
- [ ] 静态检查 unit 文件与定时器/轮询脚本，确认没有引入非必要定时轮询。
- [ ] 记录各常驻进程 PSS 与 60 秒空闲 CPU/唤醒，填入 `performance-budget.md` 的 D1 表。
