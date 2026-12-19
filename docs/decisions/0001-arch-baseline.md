# ADR 0001：Mote 采用原生 Arch 衍生发行版模式

- 状态：**D0 提案，待维护者确认**（2026-12-18）
- 范围：D0 架构基线；不包含已实现的镜像、软件仓库或性能成绩
- 相关文档：[总体架构](../distribution-architecture.md)、[包清单](../arch-package-manifest.md)、[系统服务](../system-services.md)、[性能预算](../performance-budget.md)、[构建与发布](../build-and-release.md)

## 1. 决策

Mote 是**原生 Arch Linux 衍生发行版**：原样使用 Arch 官方仓库、官方镜像网络、`pacman`、滚动更新模型和 `systemd`，在此之上只交付 Mote 自己的桌面体验、默认配置、安装介质和自研组件。

| 编号 | 决策 | 含义 |
| --- | --- | --- |
| D-01 | 完全依赖 Arch 官方软件仓库和现有镜像网络 | 不镜像官方仓库，不建立自建镜像站，不引入 archlinuxcn/arch4edu 等第三方仓库作为基线 |
| D-02 | 保留原生 `pacman` 和 Arch 滚动更新 | 系统更新就是标准 `pacman -Syu`；不建立独立系统更新渠道或自更新守护进程 |
| D-03 | 使用 Archiso 构建安装镜像 | 使用 Arch 官方 `archiso` 包及 `mkarchiso`；Mote 只维护自定义 profile |
| D-04 | 优先维护自定义 Archiso profile，不 fork Archiso | `mkarchiso` 等工具来自官方包；不复制、修改、长期维护 Archiso 源码 |
| D-05 | 不维护整个 Arch 软件仓库的快照 | 不使用 Arch Linux Archive 快照或自建全量软件仓库 |
| D-06 | 不要求自建服务器或常驻网络后端 | 构建、发布、分发全部使用 GitHub Actions、GitHub Releases / Pages 等现有托管设施 |
| D-07 | 自研组件采用标准 PKGBUILD 打包 | 遵守 Arch package guidelines；产物是标准 `.pkg.tar.zst` |
| D-08 | 后期按需增加仅包含 Mote 自研组件的静态软件仓库 | 仓库只含 Mote 自建包；随 GitHub 托管发布；不镜像 Arch 包 |
| D-09 | 保留本地恢复能力、软件包签名和供应链验证 | 签名私钥不入库、不入镜像；校验下载/构建产物；保留本地救援与降级手段 |
| D-10 | 不重复建设 Arch 已提供的基础设施 | 不自研内核、包管理器、合成器、引导器；资源优先投入桌面体验与自研应用 |

## 2. 产品边界与首期范围

- **首期目标**：`x86_64` / UEFI；单用户；有线网络；Labwc 会话；从自定义 Archiso 镜像启动、联网安装、重启进入桌面、使用原生 Arch 方式更新。
- **兼容性合同**：验证 Arch 原生包、XDG 标准（`xdg-desktop-portal`、mimeapps、`org.freedesktop.FileManager1`）、XWayland 和必需应用工作流。**不承诺原生 deb 兼容**。
- **不在首轮范围**：非 x86_64 架构、BIOS 引导、双启动管理、原地跨发行版迁移、自研合成器/内核/包管理器、Secure Boot 签名链（预留，后续决策）。
- **默认桌面组件**：Labwc（合成器）、Ironbar（面板，见 §4 的包核实）、fuzzel（启动器）、mako（通知）、greetd + greetd-tuigreet（登录）、foot（终端）、Flea（文件管理器，由独立团队迁移，外层不修改其代码）、CPUI 为自研 UI 方向。
- **原生 Arch 生态**：系统底包全部来自官方仓库；Mote 自建包只承载配置文件、会话脚本和 Mote 自研应用。

## 3. 架构原则（强制）

1. 从最小系统增量添加组件，不先装完整桌面再裁剪。
2. 常驻组件必须事件驱动；禁止定时轮询状态；非必要组件按需加载/启动（D-Bus、socket、显式启动）。
3. 每个常驻服务必须说明必要性、资源成本和可否按需激活（见 `system-services.md`）。
4. 禁止 Electron 与常驻 WebView。
5. 不为降低内存数字牺牲安全性、可靠性或基本功能。
6. 不引入无明确收益的抽象层、自建服务和重复基础设施。
7. 研发资源集中在：自研桌面、原生应用、极致性能、开箱即用的系统体验。

## 4. 对 CatOS 参考工程的审查

参考对象：`https://github.com/CatOS-dev/CatOS`（2026-12-18 浅克隆，HEAD `2730c93`）。

### 值得借鉴

- **单一入口的构建脚本**：`Makefile` 提供 `doctor`（检查主机工具）、`iso`、`test`、`check`、`vendor`，构建在干净工作目录执行并在结束时清理。
- **profile 与宿主机隔离**：`profiledef.sh` 设定 `iso_name`、`iso_label`、`buildmodes`、`packages.x86_64`、`pacman.conf`、`airootfs`、`efiboot`/`grub`/`syslinux`；构建用固定 `SOURCE_DATE_EPOCH` 与 `TZ=UTC`。
- **安装介质配置与已安装系统配置分离**：live 专属文件放 `airootfs/`；桌面/品牌配置由独立软件包安装到目标系统。
- **live 专属 systemd 单元模式**：`pacman-init.service` + `etc-pacman.d-gnupg.mount`（tmpfs）、`choose-mirror.service`、`reflector.service.d` 条件、`getty@tty1` 自动登录、`journald` 易失存储。
- **构建期 pacman hook 自清理**：`zzzz99-remove-custom-hooks-from-airootfs.hook` 防止构建 hook 污染 live 环境与 `pacstrap`。
- **ISO 产物校验脚本**：`verify-test-iso.py` 检查必需成员（`arch/pkglist.x86_64.txt`、`arch/version`、EFI 文件）、必需软件包、版本/卷标与签名，而不只看构建退出码。
- **QEMU 验收纪律**：一次性 qcow2 + 独立 state 目录 + 本地 VNC + 截图 + 明确区分“live 桌面看到”与“安装后首登验证”；禁止操作宿主机磁盘。
- **Secure Boot 材料管理**：构建前校验公钥/私钥匹配、私钥权限、外部 shim 的签名与哈希；私钥不入库（本项为后续可选）。

### 明确不照搬

- **不复制/不 fork Archiso 源码**：CatOS 在仓库内携带了上游 `archiso` 副本（`archiso/UPSTREAM` 记录 v88）并扩展了私有 boot mode；Mote 直接使用官方 `archiso` 包，只维护自定义 profile（D-03、D-04）。
- **不引入第三方仓库**：CatOS 的 `pacman.conf` 启用 `archlinuxcn`、`arch4edu` 并自建 `[catos]`（且 `SigLevel = Never`）。Mote 只使用官方仓库 + 签名校验；Mote 自有仓库必须签名。
- **不依赖自建服务器**：CatOS 使用 `repo.aromatic05.top`、`pkgs.catos.info` 等自有仓库；Mote 不要求任何自建服务器（D-06）。
- **不照搬其桌面/安装器栈**：KDE Plasma、Calamares、大量 GUI/救援包、`paru` 与 NVIDIA 专属镜像不在 Mote 首批基线中；`yay` 自 2026-12-19 起作为用户级 AUR helper 默认预装（见 ADR 0011 D9）。
- **不照搬其庞大的 `packages.x86_64` 清单**：Mote 按最小可用集合起步。

## 5. 已验证事实（2026-12-18）

来源：
- Arch 官方软件包数据库：从官方镜像 `geo.mirror.pkgbuild.com` 下载 `core.db`、`extra.db`（2026-12-18）解析；
- 下载并检查官方包内容（`labwc`、`greetd`、`greetd-tuigreet`、`ironbar`、`mako`、`fuzzel`、`foot`、`pipewire`、`wireplumber`、`xdg-desktop-portal*`、`systemd` 等）；
- Arch Wiki API（`Archiso`、`Labwc`、`Greetd`、`Systemd-boot`、`Pacman`、`Xdg-desktop-portal`、`PipeWire`、`PKGBUILD`、`Arch package guidelines`、`Creating packages`、`Reproducible builds`、`Installation guide`、`Systemd` 等页面）。

事实列表：

1. `archiso` 在 `extra`（版本参考 92-1）；官方文档说明 profile 至少包含 `profiledef.sh`、`packages.<arch>`、`pacman.conf`、可选 `airootfs/` 与对应 boot loader 目录；ISO 模式**必须**包含 `mkinitcpio` 与 `mkinitcpio-archiso`（`extra` 73-1）。
2. `labwc` 在 `extra`（0.20.3-2），依赖 `libwlroots-0.20.so`、`seatd`、`wayland` 等；`optdepends` 含 `xorg-xwayland`（X11 应用支持）。包内自带 `/usr/share/xdg-desktop-portal/labwc-portals.conf`（`default=wlr;*`、`Inhibit=none`）和 `/usr/share/wayland-sessions/labwc.desktop`（`DesktopNames=labwc;wlroots`），以及 `labwc-session.target` 用户目标。
3. `yambar` **不在** Arch 官方 `core`/`extra` 仓库中；`ironbar` 在 `extra`（0.19.1-2，依赖 `gtk4`、`gtk4-layer-shell`、`libinput`、`luajit`、`lua51-lgi` 等）；`waybar` 在 `extra`（0.16.0-3，依赖 41 个包）。因此若坚持只用官方仓库，面板基线应改为 **Ironbar**（或 Waybar），yambar 只能由 Mote 自行维护 PKGBUILD（不作为基线）。
4. `greetd`（extra 0.10.3-2）自带 `greetd.service`（`Alias=display-manager.service`）；`greetd-tuigreet`（extra 0.11.2-1）提供 `tuigreet`，默认从 `/usr/share/wayland-sessions` 读取会话，支持 `--cmd`、`--env`、`--session-wrapper`。
5. `xdg-desktop-portal-wlr` 的 `wlr.portal` 声明 `Interfaces=Screenshot;ScreenCast`，`UseIn=wlroots;sway;Wayfire;river;phosh;Hyprland`；`gtk.portal` 的 `UseIn=gnome`。`xdg-desktop-portal` 按 `XDG_CURRENT_DESKTOP` 查找 `$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf` 或 `/usr/share/xdg-desktop-portal/<DE>-portals.conf`，因此 Mote 会话必须正确设置 `XDG_CURRENT_DESKTOP`（包含 `labwc`/`wlroots`），否则 portal 后端不会按默认路由生效。
6. `labwc` 配置按 XDG 顺序搜索 `${XDG_CONFIG_HOME:-$HOME/.config}/labwc` 再 `${XDG_CONFIG_DIRS:-/etc/xdg}/labwc`；文件包括 `rc.xml`、`menu.xml`、`autostart`、`shutdown`、`environment`；`autostart` 在 labwc 启动后作为 shell 脚本执行；系统级默认配置可放 `/etc/xdg/labwc/`（默认只读取找到的第一个文件；`--merge-config` 才合并）。
7. `systemd`（core 262.2-1）提供 `systemd-networkd.service`、`systemd-resolved.service`、`systemd-timesyncd.service`、`systemd-oomd.service`、`systemd-journald.service`、`systemd-logind.service`、`systemd-udevd.service` 等系统单元与 `graphical-session.target` 等用户目标。
8. `pipewire` / `pipewire-pulse` / `wireplumber` 用户单元由包提供（`pipewire.service`、`pipewire.socket`、`pipewire-pulse.service`、`wireplumber.service`）；`mako.service`、`ironbar.service` 用户单元由各自包提供；portal 服务为用户 D-Bus 激活型单元。
9. `systemd-boot` 包含在 `systemd` 包中，没有单独软件包；Arch Wiki 确认通过 `bootctl install` 安装到 ESP，`/usr/lib/systemd/boot/efi/systemd-bootx64.efi` 被复制到 ESP；普通条目在 `esp/loader/entries/*.conf`。
10. `base` 包（core 3-3）依赖已核实：`filesystem gcc-libs glibc bash coreutils file findutils gawk grep procps-ng sed tar gettext pciutils psmisc shadow util-linux bzip2 gzip xz licenses pacman archlinux-keyring systemd systemd-sysvcompat iputils iproute2`；不含内核、固件、`sudo`。
11. 其他已核实存在包：`linux`、`linux-lts`、`linux-firmware`（元包，依赖 12 个固件子包）、`intel-ucode`（extra）、`amd-ucode`（core）、`mkinitcpio`、`sudo`、`efibootmgr`、`e2fsprogs`、`dosfstools`、`btrfs-progs`、`parted`、`gptfdisk`、`iwd`、`networkmanager`、`chrony`、`openssh`、`fuzzel`、`mako`、`foot`、`polkit`、`polkit-gnome`、`gtk4`、`gtk4-layer-shell`、`xdg-desktop-portal-gtk`、`xorg-xwayland`、`xdg-utils`、`xdg-user-dirs`、`xdg-terminal-exec`、`noto-fonts`、`noto-fonts-cjk`、`mesa`、`vulkan-intel`/`vulkan-radeon`/`vulkan-swrast`、`vulkan-icd-loader`、`intel-media-driver`、`pipewire`/`pipewire-pulse`/`pipewire-alsa`、`wireplumber`、`wl-clipboard`、`grim`、`slurp`、`swaybg`、`archlinux-repro`、`archinstall`、`arch-install-scripts`、`devtools`、`namcap`、`uwsm`（extra 0.27.3-1）。

## 6. 架构决策落地映射

| 决策 | 落地方式 | 文档 |
| --- | --- | --- |
| 官方仓库 + 滚动更新 | ISO 和目标系统 `pacman.conf` 仅启用 `core`/`extra`（首期不启用 `multilib`），`Include = /etc/pacman.d/mirrorlist`（官方 mirrorlist）；更新就是 `pacman -Syu` | `arch-package-manifest.md`、`build-and-release.md` |
| Archiso profile | `images/archiso/mote/` 自定义 profile；构建调用官方 `mkarchiso`，不改 Archiso 源码 | `build-and-release.md` |
| 自研 PKGBUILD + 静态仓库 | `packages/<name>/PKGBUILD`（现有 `mote-branding`；规划 `mote-session`、`mote-desktop`、`mote-keyring`）；GitHub Actions 构建/签名；后期 GitHub Pages/Releases 托管 `[mote]` 仓库（仅 Mote 包） | `build-and-release.md` |
| Live/installed 隔离 | live 专属配置在 `airootfs/`；已安装系统配置在 Mote 包中；构建 hook 自清理 | `build-and-release.md` |
| 服务最小化 | 基线只启用必要 system service；桌面用户服务按需/随会话启动 | `system-services.md` |
| 性能可验证 | 固定基准方法、原始数据、相对回归门槛 | `performance-budget.md` |

## 7. 待维护者确认的问题

1. **面板基线**：官方仓库无 yambar。是采用官方 `ironbar`（推荐）还是 `waybar`，或由 Mote 维护 `yambar` PKGBUILD？
2. **网络栈**：最小基线建议使用 `systemd-networkd` + `systemd-resolved`（systemd 自带，无额外常驻进程）；是否要求默认安装 `NetworkManager` 以兼容更多桌面工具？
3. **默认文件系统与本地恢复**：ext4 基线还是 btrfs 本地快照？D2 才实施，但安装器和内核参数需提前确定。
4. **安装器实现**：首期是用官方 `archinstall` 加 Mote 非交互配置，还是 Mote 自研薄安装器（基于 `arch-install-scripts`）？推荐后者以获得确定性默认值和低依赖，需维护者确认。
5. **Secure Boot**：首期是否不启用（仅校验 ISO/包签名），后续再评估；需要明确签名密钥的持有与轮换负责人。
6. **维护资源**：AI 无法决定人时预算、安全修复时限和发布负责人；需项目负责人指定。
7. **兼容性清单**：需要维护者签认“必需应用与工作流”清单（例如浏览器、office、输入法、屏幕共享、打印等）。
8. **版本节奏**：Mote 版本号规则（例如日期版/语义版）与 GitHub Release 命名需确认。

## 8. 未验证风险与假设

- **待验证假设**：`tuigreet` 是否将 `/usr/share/wayland-sessions/labwc.desktop` 的 `DesktopNames` 写入 `XDG_CURRENT_DESKTOP`；D1 需在 VM 中 `systemctl --user show-environment` 实测，否则由 Mote 会话 wrapper 显式设置。
- **待验证假设**：`systemd-networkd` + `systemd-resolved` + `iwd` 组合在首期安装介质 Wi-Fi 场景可用；D1/D2 验证。
- **待验证假设**：GitHub Actions 托管 runner 是否具备 KVM 运行完整 QEMU 启动测试；若不具备，CI 只做静态 ISO 校验，完整 VM 测试在支持 KVM 的专用环境执行（当前开发机为 macOS，无法本地启动 Arch 目标；已有局域网 Linux Mint 主机可做部分功能验证但不能代表 Arch）。
- **未测项**：尚未构建任何 Mote ISO、未运行 Arch VM 安装、未采集任何性能数据。
