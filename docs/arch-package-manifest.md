# Arch 软件包清单

状态：D0 提案 · 2026-12-18。**版本号为核实当日（2026-12-18）参考版本，不是锁定版本**；Arch 是滚动发行版，包版本会随 `pacman -Syu` 变化。所有包名均已对照 Arch 官方 `core.db` / `extra.db`（下载自官方镜像 `geo.mirror.pkgbuild.com`）核实；未列出的依赖由 pacman 自动解析。

标记说明：
- **已验证**：包名/仓库/关键依赖/包内文件已检查。
- **Mote 自建**：不在 Arch 官方仓库，由 Mote `packages/<pkg>/` 维护 PKGBUILD（已有 `packages/mote-branding/`）。
- **待确认**：需要维护者决定或 D1 实测。

## 1. 分类与包来源

| 类别 | 来源 | 说明 |
| --- | --- | --- |
| 基础系统 | Arch 官方 `core` / `extra` | 只从官方仓库安装 |
| 桌面会话 | Arch 官方 `core` / `extra` | Labwc 栈与 XDG/Portal/PipeWire |
| 可选组件 | Arch 官方 `core` / `extra` | 默认不装，按硬件/用户需求安装 |
| Mote 自研组件 | Mote PKGBUILD | 配置包、会话脚本、自研应用；后续发布到仅含 Mote 包的静态仓库 |
| Flea | Mote `components/flea` 的 PKGBUILD | 由独立 Flea 团队迁移；外层 D0 不改其代码与依赖清单 |

## 2. 基础系统（Profile A：最小可启动系统）

目标：UEFI 启动到控制台、有线联网、可登录、可 `pacman -Syu`。没有浏览器、GUI、音频与额外守护进程。

| 软件包 | 仓库 | 参考版本 | 用途 | 状态 |
| --- | --- | --- | --- | --- |
| `base` | core | 3-3 | Arch 基础元包；已核实依赖含 `filesystem`、`glibc`、`bash`、`coreutils`、`pacman`、`archlinux-keyring`、`systemd`、`systemd-sysvcompat`、`iproute2`、`iputils`、`shadow`、`util-linux` 等 27 项 | 已验证 |
| `linux` | core | 7.3.9.arch1-1 | 默认滚动内核；首期主内核 | 已验证 |
| `linux-lts` | core | 6.18.68-2 | 长期支持内核；可选备用引导项/恢复候选 | 已验证（可选） |
| `linux-firmware` | core | 20261124-1 | 固件元包，依赖 12 个固件子包（`linux-firmware-intel`、`linux-firmware-amdgpu`、`linux-firmware-nvidia`、`linux-firmware-realtek`、`linux-firmware-atheros`、`linux-firmware-broadcom`、`linux-firmware-other` 等） | 已验证 |
| `intel-ucode` / `amd-ucode` | extra / core | 20261110-1 / 20261124-1 | CPU 微码；安装器按 CPU 厂商择一安装 | 已验证 |
| `mkinitcpio` | core | 42.2-1 | initramfs 生成 | 已验证 |
| `e2fsprogs` | core | 1.47.4-1 | ext4 工具与 fsck | 已验证 |
| `dosfstools` | core | 4.2-5 | FAT32 ESP 工具 | 已验证 |
| `sudo` | core | 1.9.17.p2-7 | 授权提升；`base` 不含 | 已验证 |
| `iwd` | extra | 3.12-2 | 仅 Wi-Fi 需要时由安装器安装（可选网络组件） | 已验证 |
| `btrfs-progs` | core | 7.3-1 | 仅当 D2 选择 btrfs 本地快照/子卷时安装 | 已验证（可选） |

说明：
- `systemd`、`systemd-networkd`、`systemd-resolved`、`systemd-timesyncd` 都属于 `base` 依赖的 `systemd` 包，不需要额外软件包。
- `systemd-boot` 同样随 `systemd` 包提供，不是独立软件包；`efibootmgr`（core 18-4）仅用于调试/固件启动项排查，可加入 live ISO，不是必需项。
- `base` 不包含 `linux`、固件、`sudo`；这些必须在清单中显式选择。
- 首期不支持离线全量安装：`pacman` 在安装阶段仍从官方镜像下载目标系统包（见 `build-and-release.md`）。

## 3. 桌面系统（Profile B：Labwc 桌面，叠加在 A 上）

### 3.1 会话、面板、启动器、通知、终端

| 软件包 | 仓库 | 参考版本 | 用途 | 状态 |
| --- | --- | --- | --- | --- |
| `labwc` | extra | 0.20.3-2 | Wayland 堆叠合成器；依赖含 `seatd`、`libwlroots-0.20.so`、`wayland`；自带 `labwc-portals.conf`、`labwc.desktop`（`DesktopNames=labwc;wlroots`）、`labwc-session.target` | 已验证 |
| `ironbar` | extra | 0.19.1-2 | **面板基线提案**；Rust + GTK4 + `gtk4-layer-shell`；依赖含 `gtk4`、`gtk4-layer-shell`、`luajit`、`lua51-lgi` | 已验证；替换因官方仓库缺失的 yambar |
| `waybar` | extra | 0.16.0-3 | 面板备选/对照；GTK3，依赖 41 项 | 已验证（可选） |
| `fuzzel` | extra | 1.15.0-5 | 应用启动器；Wayland 原生；`mote-session` 提供 Mote Grid 默认样式 | 已验证 |
| `mako` | extra | 1.11.0-1 | 通知守护进程；包内提供 `mako.service` 用户单元（`PartOf=graphical-session.target`，`Type=dbus`） | 已验证 |
| `swaybg` | extra | 1.2.2-1 | 壁纸客户端；会话脚本启动 Mote Grid 默认壁纸，缺失时跳过 | 已验证 |
| `foot` | extra | 1.28.0-2 | 终端；Wayland；启动器 `xdg-terminal-exec` 的目标；`mote-session` 提供深色默认样式 | 已验证 |
| `greetd` | extra | 0.10.3-2 | 登录守护进程；包内 `greetd.service`，`Alias=display-manager.service` | 已验证 |
| `greetd-tuigreet` | extra | 0.11.2-1 | 文本 UI greeter；默认会话目录 `/usr/share/wayland-sessions`；支持 `--cmd`/`--env`/`--session-wrapper` | 已验证 |
| `xdg-terminal-exec` | extra | 0.14.4-1 | `xdg-terminal-exec` 约定 | 已验证 |
| `polkit` | extra | 128-1 | 授权框架（D-Bus 激活） | 已验证 |
| `polkit-gnome` | extra | 0.105-12 | 图形授权代理；包内无 systemd 单元，需会话启动 | 已验证 |

> 面板决策：`yambar` 在 Arch 官方 `core`/`extra` 中均不存在（已核实）。按“优先使用官方仓库”的决策，D0 将 `ironbar` 作为面板基线提案；若维护者坚持 yambar，则需要 Mote 自行维护其 PKGBUILD 并承担跟随上游的安全更新成本。

### 3.2 XDG、Portal、文件选择、截图

| 软件包 | 仓库 | 参考版本 | 用途 | 状态 |
| --- | --- | --- | --- | --- |
| `xdg-desktop-portal` | extra | 1.22.2-1 | Portal 主服务（用户 D-Bus 激活） | 已验证 |
| `xdg-desktop-portal-wlr` | extra | 0.8.4-1 | 截图/屏幕录制后端；`wlr.portal` 的 `UseIn` 含 `wlroots`；依赖 `grim`、`slurp`、`pipewire` | 已验证 |
| `xdg-desktop-portal-gtk` | extra | 1.15.3-2 | 文件选择/打印/设置等通用后端；`gtk.portal` 的 `UseIn=gnome`，需要 portal 配置路由 | 已验证 |
| `xorg-xwayland` | extra | 26.1.0-1 | XWayland；`labwc` 的 `optdepends` 项，提供 X11 兼容 | 已验证 |
| `xdg-utils` | extra | 1.2.1-2 | `xdg-open` 等 | 已验证 |
| `xdg-user-dirs` | extra | 0.20-1 | 用户目录约定 | 已验证 |
| `shared-mime-info` | extra | 2.5.1-2 | MIME 数据库 | 已验证 |
| `desktop-file-utils` | extra | 0.29-1 | `.desktop` 数据库 | 已验证 |
| `hicolor-icon-theme` | extra | 0.18-1 | 图标主题基础设施 | 已验证 |
| `adwaita-icon-theme` | extra | 51.0-1 | 默认图标集 | 已验证 |
| `gtk3` / `gtk4` | extra | 1:3.24.52-2 / 1:4.24.2-1 | GTK 运行时；`gtk3` 由 `xdg-desktop-portal-gtk`、`polkit-gnome` 依赖；`gtk4` 由 `ironbar` 依赖 | 已验证（依赖自动拉取，可显式列出） |
| `gtk4-layer-shell` | extra | 1.3.0-1 | Wayland layer-shell；`ironbar` 依赖 | 已验证 |
| `grim` / `slurp` | extra | 1.5.0-2 / 1.5.0-2 | 截图/区域选择；`xdg-desktop-portal-wlr` 依赖 | 已验证 |
| `wl-clipboard` | extra | 2.3.0-1 | 剪贴板工具 `wl-copy`/`wl-paste`；Flea 依赖 | 已验证 |

### 3.3 字体

| 软件包 | 仓库 | 参考版本 | 用途 | 状态 |
| --- | --- | --- | --- | --- |
| `fontconfig` | extra | 2:2.18.4-1 | 字体配置（多包依赖自动拉取） | 已验证 |
| `noto-fonts` | extra | 1:2026.12.01-1 | 拉丁/符号字体 | 已验证 |
| `noto-fonts-cjk` | extra | 20240730-1 | 中日韩字体；中文显示必需 | 已验证 |
| `noto-fonts-emoji` | extra | 1:20260924-1 | Emoji（体积较大，可选） | 已验证（可选） |
| `ttf-dejavu` | extra | 2.37+18+g9b5d1b2f-8 | 基础等宽/无衬线字体 | 已验证（可选） |

### 3.4 图形、Vulkan、音频

| 软件包 | 仓库 | 参考版本 | 用途 | 状态 |
| --- | --- | --- | --- | --- |
| `mesa` | extra | 1:26.3.2-1 | OpenGL/EGL 与 VA-API 驱动（元包提供 `libva-mesa-driver`/`opengl-driver`） | 已验证 |
| `vulkan-icd-loader` | extra | 1.4.370.0-1 | Vulkan loader（GPUI/Flea 需要） | 已验证 |
| `vulkan-intel` / `vulkan-radeon` / `vulkan-swrast` | extra | 1:26.3.2-1 | Vulkan ICD；安装器按 GPU 选择，`swrast` 作为软件渲染回退 | 已验证 |
| `plymouth` | extra | 26.134.222-3 | 启动画面守护进程与 `script` 主题插件；仅启动阶段运行，greetd 拉起后退出 | 已验证（主题运行待 VM 验收） |
| `intel-media-driver` | extra | 26.3.5-1 | Intel VA-API 硬件视频解码（按 GPU 可选） | 已验证（可选） |
| `pipewire` | extra | 1:1.6.12-1 | 音频/视频服务；用户单元含 `pipewire.socket` | 已验证 |
| `pipewire-pulse` | extra | 1:1.6.12-1 | PulseAudio 兼容层 | 已验证 |
| `wireplumber` | extra | 0.5.21-1 | PipeWire 会话管理器 | 已验证 |
| `pipewire-alsa` | extra | 1:1.6.12-1 | ALSA 应用路由到 PipeWire | 已验证（可选，建议装） |
| `alsa-utils` | extra | 1.2.16-1 | ALSA 基础工具（诊断/混音） | 已验证（可选） |

### 3.5 Mote 自建组件（`packages/`，已有 `mote-branding`，D1 起补充）

| 软件包 | 内容 | 状态 |
| --- | --- | --- |
| `mote-branding` | 已有：桌面图标（`mote-logo*`）、安装器 artwork、Fastfetch ASCII 默认配置与 `mote-fetch`、`os-release` 身份文件（`/usr/share/mote/os-release`；Live profile 与安装器在无冲突时将其链接到 `/etc/os-release`）；已有 `scripts/build-branding`、`tests/branding*` | 已有（2026-12-18 仓库现有） |
| `mote-plymouth` | Mote Grid Plymouth 启动主题（`/usr/share/plymouth/themes/mote/`，script 插件 + 少量 PNG 精灵）；依赖 `plymouth`，`mkinitcpio` hook 与 `splash` 内核参数 | Mote 自建（D1，待 VM 验收） |
| `mote-screensaver` | Mote Grid 空闲屏保动画（`/usr/bin/mote-screensaver`，SCTK Layer Shell + CPUI；`mote-idle` 按 `$XDG_CONFIG_HOME/mote/screensaver` 配置由 swayidle 按需启动，默认 300s/600s，输入/锁屏即退出；不承担认证） | Mote 自建（D1，待 VM 验收） |
| `mote-shell` | Mote 原生 CPUI 顶栏与控制中心（`/usr/bin/mote-shell --panel`，默认 bar provider，Ironbar 自动回退；可选 DBusMenu/托盘/电池显示） | Mote 自建（D1，默认切换待真机复测） |
| `mote-desktop` | 桌面元包：`Depends` 引用 §3.1–§3.4 的基线包与 `mote-session`；作为安装器唯一桌面入口 | Mote 自建（规划） |
| `mote-installer` | live-only 图形安装向导与特权执行器（`/usr/bin/mote-installer`、`/usr/bin/mote-installer-exec`）；不加入 `mote-desktop` 依赖，目标系统不安装 | Mote 自建（D1） |
| `mote-software` | 基于 CPUI 的轻量软件中心（`/usr/bin/mote-software`），由 `mote-catalog` 仓库构建；`mote-desktop` 依赖它，按需运行并通过原生 pacman/polkit 安装卸载 Catalog 软件 | Mote 自建（D1） |
| `mote-session` | 会话环境：`/usr/bin/mote-session` 包装脚本、`/usr/share/wayland-sessions/mote.desktop`（调用 `mote-session`；`DesktopNames=labwc;wlroots`）、导出 `XDG_CURRENT_DESKTOP=labwc`（或 `labwc` 与 `Mote` 的组合，D1 验证）、labwc 系统级默认配置（`/etc/xdg/labwc/`）、portal/服务启动配置 | Mote 自建（规划） |
| `mote-keyring` | Mote 自有仓库公钥与 pacman keyring 信任文件；D3 之后引入 | Mote 自建（规划） |
| `flea` | 文件管理器；PKGBUILD 由 Flea 团队维护；依赖以其 `PKGBUILD` 为准（含 `python`、`qt6-webengine`、`gvfs*`、`udisks2` 等运行时依赖，D0 不擅自变更） | Mote 自建/独立团队 |
| `mote-ui-*` | 未来 CPUI 自研应用/设置中心等，按需求增加 | 后续 |

## 4. Live ISO 软件包（`images/archiso/mote/packages.x86_64` 初选）

Live 环境只服务安装与救援，不包含完整桌面与大量无关工具。Archiso 文档要求 ISO mode 必含 `mkinitcpio` 与 `mkinitcpio-archiso`。

**安装/救援基础**：`base`、`linux`、`linux-firmware`、`intel-ucode`、`amd-ucode`、`mkinitcpio`、`mkinitcpio-archiso`、`arch-install-scripts`、`python`（Live 验收脚本使用）、`sudo`、`nano`、`less`、`pacman`（经 `base`）、`e2fsprogs`、`dosfstools`、`btrfs-progs`、`parted`、`gptfdisk`、`efibootmgr`、`cryptsetup`、`lvm2`（可选加密/LVM）、`mdadm`、`squashfs-tools`；`archinstall` 不预装，在线模式由 Mote 薄安装器调用 `pacstrap`。

**Live 网络**：`systemd`（含 networkd/resolved）、`iwd`、`wpa_supplicant`（可选）、`dhcpcd`（可选备用）；`NetworkManager` 不放入 live 基线。

**Live 服务支持**：`archlinux-keyring`（经 `base`）、`reflector`（可选，不默认启用）、`dnsmasq`/`darkhttpd` 不放入基线。

**Mote 安装相关**：`mote-desktop`、`mote-session`、`mote-branding`、`fastfetch`（extra 2.72.0-1，品牌接入要求 Live 与目标系统显式选择；`fastfetch` 仅为终端信息工具，默认按需运行）；从 ISO 内本地 `[mote]` 仓库安装到目标系统；`mote-installer`（live-only 包：`/usr/bin/mote-installer` 图形向导 + `/usr/bin/mote-installer-exec` 特权执行器，目标系统不安装）；`flea` 包是否随 ISO 携带取决于安装时网络与体积，D1 定。

**Live 专属配置（不进目标系统）**：root 自动登录的 `getty@tty1` drop-in、`pacman-init.service`、tmpfs 上的 `/etc/pacman.d/gnupg`、`journald` 易失存储、`choose-mirror`（若保留）、安装器服务单元；具体清单见 `build-and-release.md` 的 live/installed 隔离表。

> Live ISO **不**追求装下完整 Arch 仓库；目标系统的 Arch 基础包通过网络从官方镜像安装（首期要求联网）。

## 5. 可选组件（默认不启用）

| 组件 | 软件包（已核实） | 何时考虑 |
| --- | --- | --- |
| 图形网络管理 | `networkmanager`、`network-manager-applet`、`nm-connection-editor` | 需要托盘/图形配置 Wi-Fi、VPN、多连接时；与 `systemd-networkd` 二选一，不能同时管理同一接口 |
| 蓝牙 | `bluez`、`bluez-utils` | 蓝牙耳机/输入设备需求 |
| 音量图形控制 | `pavucontrol` | 音频调试/用户需求 |
| 屏幕锁定/空闲管理 | `swaylock`、`swayidle` | 笔记本/锁屏需求 |
| 虚拟输入 | `wtype` | 无障碍/自动化 |
| 电源管理 | `power-profiles-daemon`、`thermald`、`tlp`、`upower` | 笔记本功耗调优；不能同时启用冲突的调优守护进程 |
| 内存保护 | `zram-generator`、`earlyoom` | 低内存机器；需测量后再启用（systemd-oomd 在 `systemd` 内） |
| 本地快照/恢复 | `snapper`、`timeshift` | 仅当 D2 选择 btrfs 本地快照方案 |
| 备用内核 | `linux-lts` | 恢复引导项或硬件兼容回退 |
| 容器/Flatpak | `flatpak`、`podman` | `flatpak` 默认预装，系统级 Flathub remote 指向 CERNET；`podman` 按需 |
| AUR helper | `yay`（Mote 仓库上游二进制包） | 默认预装，依赖 `git`/`base-devel`；仅用户显式用于 AUR，Mote 自动安装流程不调用；`paru` 按需自装 |
| 密钥管理 | `gnome-keyring`、`libsecret` | 需要保存应用凭据时 |
| 终端系统信息 | `fastfetch`（extra 2.72.0-1） | 品牌接入要求显式安装（Live 与目标系统）；`mote-fetch` 配置由 `mote-branding` 提供，无常驻进程 |
| 浏览器/办公等 | （未在本轮选型） | D4 由维护者确认应用清单后再列官方包名 |

## 6. 明确不纳入基线

- Electron / 常驻 WebView 应用；
- `paru` 等其他 AUR helper、AUR 自动安装；
- 第三方二进制仓库（archlinuxcn、arch4edu 等）以及 `SigLevel = Never`；
- KDE/Plasma、GNOME Shell 等重型桌面包；
- 大而全的救援工具集合与 `linux-firmware` 之外的固件包（按硬件需要再装）。

## 7. 核实方法与复现命令

- 官方包数据库（2026-12-18 获取）：
  ```bash
  curl -O https://geo.mirror.pkgbuild.com/core/os/x86_64/core.db
  curl -O https://geo.mirror.pkgbuild.com/extra/os/x86_64/extra.db
  ```
- 包内容检查示例（2026-12-18）：
  ```bash
  bsdtar -tf labwc-0.20.3-2-x86_64.pkg.tar.zst | grep -E 'labwc-portals|labwc-session.target|wayland-sessions'
  bsdtar -xOf greetd-0.10.3-2-x86_64.pkg.tar.zst usr/lib/systemd/system/greetd.service
  ```
- D1 还需在 Arch 环境运行 `pacman -Syu` 后复核上述清单的依赖闭包与安装体积，并把结果记录到 `docs/` 证据文件。
