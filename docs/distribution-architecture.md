# Mote 发行版总体架构与实施路线

> [整机实施与验收路线：0.1.0-preview.1 至日用](system/README.md)。接手任务先对照阶段与用例；旧路线的联网优先和阶段停点不再适用。

状态：D0 修订版 · 2026-12-18。**已按“原生 Arch 衍生发行版”方向修订**：完全依赖 Arch 官方仓库与现有镜像网络，保留原生 `pacman`/滚动更新，使用 Archiso 构建镜像并维护自有 profile，不 fork Archiso，不自建镜像站/全仓快照/独立更新渠道/常驻服务器。Mote 的核心竞争力是自研桌面、原生应用、极致性能与开箱即用的体验。

相关文档：[ADR 0001](decisions/0001-arch-baseline.md) · [Arch 包清单](arch-package-manifest.md) · [系统服务](system-services.md) · [性能预算](performance-budget.md) · [构建与发布](build-and-release.md) · [Flea CPUI 专项计划](cpui-frontend-parity-checklist.md)（独立推进）

## 1. 首版范围与决策权

- **首期目标**：`x86_64` / UEFI、虚拟机空白磁盘起步、有线网络、单用户、Labwc 会话；从自定义 Archiso 镜像启动、联网安装（官方镜像）、离线重启进入桌面、标准 `pacman -Syu` 更新、本地恢复。
- **不重复建设**：不自研内核、包管理器、合成器、引导器；只维护 Arch 构建链与 Mote 自研/配置层；不同时维护两个底座。
- **不在首轮范围**：BIOS 引导、其他架构、双启动管理、原地跨发行版迁移、独立系统更新渠道、全仓库快照、自建服务器/镜像站、原生 deb 兼容。
- **兼容性合同**：验证 Arch 原生包、XDG（`xdg-desktop-portal`、mimeapps、`org.freedesktop.FileManager1`）、XWayland 与必需应用工作流；不承诺原生 deb 兼容。
- **决策权**：维护者批准平台范围、兼容性清单、资源预算、默认应用替换、发布与撤回；执行 AI 负责实现与举证，不自行改变决策（待确认清单见 ADR 0001 §7）。

## 2. 系统边界

| 层 | 首轮方案 | 对外合同与验收 |
| --- | --- | --- |
| 基础系统 | Arch 原生内核、固件、systemd、pacman；仅官方 `core`/`extra` 仓库 | 启动、存储、网络、时间、电源；不混用两套包数据库或第三方仓库 |
| 发行工程 | Mote 维护自定义 Archiso profile、Mote 自建 PKGBUILD、GitHub Actions/Releases、本地静态软件仓库（仅 Mote 包，后期按需） | 每个产物可追溯源码/提交、依赖清单、校验值、构建日志；签名私钥不入库 |
| 桌面服务 | `systemd-networkd`+`resolved`+`timesyncd`（基线）；按需 D-Bus 服务（polkit/udisks2/portal） | 联网、音频、授权、文件选择、截图、屏幕共享；缺能力列为缺口 |
| 会话与 Shell | greetd + greetd-tuigreet、Labwc、Ironbar（面板基线提案，待确认；官方仓库无 yambar）、fuzzel、mako、foot | 会话启动/清理；面板只订阅事件、不轮询；注销无残留/重复实例 |
| 应用 | Flea（GPUI 对照，由独立团队迁移）、CPUI 独立候选；设置中心按需分模块 | XDG 目录、MIME、FileManager1、Portal、Wayland 与 XWayland；应用不直接写系统包数据库 |
| UI 与设计 | CPUI 先服务真实文件浏览；保留原生 GTK4 等可用方案 | 先统一主题、字体缩放、焦点、输入法、无障碍；第二个使用方出现后再抽公共库 |

依赖方向：官方仓库 + Mote 自建包 → 安装介质与系统；配置/会话脚本属于 Mote 包；应用只消费桌面接口。发行版差异留在打包与配置层，不重复建设 Arch 基础设施。

## 3. 工程目录设计

```text
README.md                         入口与规划索引
docs/                             规划、决策记录、证据（本轮）
components/flea/                  现有独立 Git 仓库（Flea 团队所有，外层不修改）
branding/                         现有品牌资源与 fastfetch 配置（由 packages/mote-branding 打包）
images/archiso/mote/              自定义 Archiso profile（不 fork archiso）
  profiledef.sh / packages.x86_64 / pacman.conf / airootfs/ / efiboot/
packages/<pkg>/                   Mote 自建包 PKGBUILD（现有 mote-branding；规划 mote-session、mote-desktop、mote-keyring …）
profiles/common/                  共享桌面默认配置源（由 Mote 包安装到已安装系统）
profiles/arch/                    能力到官方包名的映射与参考清单
scripts/                          build-iso.sh、build-packages.sh、verify-iso.sh、qemu-test.sh
tests/{boot,desktop,upgrade}/     一次性 VM 黑盒验收、升级回归与故障注入
bench/                            固定负载、采样脚本、结果格式
.github/workflows/                packages.yml、iso.yml（后续 release/update-check）
releases/                         发布说明、证据链接与撤回说明
```

只列 D1 起会创建的目录；本轮 D0 只写入 `docs/`。镜像/包缓存/大日志放 CI 产物或 Release，不进源码；签名私钥只在 Actions Secrets 或离线介质，不入库、不入镜像。

## 4. 关键决策表

| 决策项 | 结果 | 文档 |
| --- | --- | --- |
| 底座 | Arch Linux + pacman + systemd + Wayland/Labwc + Rust/CPUI | ADR 0001 |
| 仓库与更新 | 只用 Arch 官方仓库/镜像与原生滚动更新；无全仓快照、无自建镜像、无独立系统更新渠道 | ADR 0001、build-and-release |
| 安装介质 | 官方 `archiso` 包 + Mote 自定义 profile；不 fork | build-and-release |
| 面板 | Ironbar（提案，官方 extra）替换官方仓库缺失的 yambar；Waybar 备选 | arch-package-manifest、ADR 0001 待确认 |
| 安装器 | Mote 薄安装器（基于 `arch-install-scripts`）；`archinstall` 留作备用 | build-and-release |
| 服务 | 最小启用集；能 D-Bus/socket/显式启动则按需；禁止轮询 | system-services |
| 性能 | 方法优先，D1 实测后冻结预算；虚拟机不当真机/功耗结论 | performance-budget |
| Live/已安装隔离 | live 专属文件只在 `airootfs/`；已安装配置来自标准包 | build-and-release |
| 签名 | 官方 `archlinux-keyring`；Mote 自建包/仓库独立密钥与校验；不使用 `SigLevel = Never` | build-and-release |
| 待确认 | 面板二选一、网络栈、文件系统/本地恢复、安装器、Secure Boot、维护资源、兼容性清单、版本节奏 | ADR 0001 §7 |

## 5. Arch 性能基线与回归

沿用总体架构的分层测量：**A 最小系统 → B Labwc 会话 → C GPUI Flea → D 在 B 上改用 CPUI M1**；A–C 不等 CPUI。固定同一 Arch 上游状态（记录镜像同步日期、包版本、内核/Mesa/工具链），逐层测；一次只改一个变量。方法与表格见 [performance-budget.md](performance-budget.md)。

- 虚拟机用于构建/功能/相对性能；真机用于冷启动、内存、功耗正式成绩；功耗需可靠仪器，CPU% 不等于功耗。
- 每版本应用场景至少 20 次、整机冷启动至少 10 次；冷暖分表，保留失败与超时，报 p50/p95；先测噪声再冻结预算。
- 首窗口不是可操作时间；必须包含正确内容与首次键盘反馈；“0.1 秒”是方向，不是首轮硬门槛。
- Arch 滚动更新后按 performance-budget §2.6 在一次性 VM 做升级回归：记录包差异、重启功能、复测受影响指标。

## 6. 构建、更新与恢复

**上游输入 → 干净构建 → 验证 → GitHub 发布**。直接使用 Arch 官方仓库与镜像网络；不自建快照、镜像站或独立更新渠道。

- **构建**：GitHub Actions / Arch 容器内安装官方 `archiso`，以固定 `SOURCE_DATE_EPOCH` 与 `TZ=UTC` 调 `mkarchiso` 构建 `images/archiso/mote`；同状态干净构建两次比对包清单与摘要，只声称“可重复执行构建”，不承诺跨日期逐字节一致。
- **Mote 包**：标准 PKGBUILD（clean chroot/容器构建 + `namcap`），产物签名；首版随 ISO 本地仓库分发；D3 后按需用 GitHub Pages/Releases 托管仅含 Mote 包的静态 `[mote]` 仓库（`SigLevel = Required...`），不镜像 Arch 包。
- **更新**：用户执行原生 `pacman -Syu`（官方镜像）；Mote 不建立独立系统更新渠道；Mote 包在启用 `[mote]` 时由同一 `pacman -Syu` 更新。升级前验证来源/空间/缓存；升级后按回归流程验证启动与桌面。
- **恢复**：本地恢复能力——ISO 救援入口 + `arch-chroot` 修复 + pacman 缓存手动降级 + 可选备用 `linux-lts` 引导；D2 评估是否增加 btrfs 本地快照（仅本地，无服务器、无远程渠道）。
- **故障演练**：只在一次性 VM 磁盘注入：无网络/空间不足/签名错误/升级中断/新内核无法启动；验证拒绝错误制品、可回到可启动状态、用户数据哈希不变；不操作宿主机磁盘、引导项或真实更新源。
- **安全维护**：`archlinux-keyring` 保证官方包签名链；Mote 发布密钥只存 secrets/离线介质；公告跟踪、修复验证、签名与撤回需指定负责人（维护资源待确认）。

## 7. 实施路线（D0–D5）

| 阶段 | 前置 | 单次交付与出口 |
| --- | --- | --- |
| **D0 Arch 基线**（本轮） | 无 | 修订规划文档：ADR 0001、包清单、服务、性能方法、构建发布、目录设计；列出待确认问题。不改系统、不改 Flea、不发布 |
| **D1 Arch 环境与最小镜像** | D0 确认 | 建立 Arch 容器构建环境；验证包清单闭包；创建 Archiso profile 并产出首个可启动 ISO（QEMU UEFI）；`mote-session`/`mote-desktop`/`mote-installer` 图形向导与特权执行器最小实现；安装到 qcow2 并离线重启进桌面；A–C 初始原始样本；CI 静态构建/校验；回填命令与证据 |
| **D2 生命周期与恢复验证** | D1 | 一次性 VM：空盘安装、Arch 官方 `pacman -Syu` 升级回归、故障注入、救援入口与本地降级；决定本地恢复方案（ext4 缓存恢复 vs btrfs 本地快照）与 `linux-lts` 策略 |
| **D3 首个可安装版本** | D2 | 可重复 ISO 构建流水线、签名与验证、安装器完善、GitHub Release 产物；从干净环境复建并离线重启；按需启用仅含 Mote 包的静态仓库 |
| **D4 桌面集成** | D3 | 登录→联网→启动器→打开目录→文件选择→截图/屏幕共享→音频→注销→再次登录；验证中文输入、XWayland、缩放、portal 路由与资源预算；按硬件检测完善微码/GPU 适配 |
| **D5 候选发布** | D4 | 从上一测试版在 VM 完整升级、故障注入与恢复、再次升级；提交支持机型/已知问题/性能证据/维护责任表；发布需另行批准 |

**独立工作线**：[Flea CPUI 迁移计划](cpui-frontend-parity-checklist.md) 的 M0–M4 独立推进；M1 完成后补实验 D；M4 未通过时继续用 GPUI 交付。应用团队不改系统更新策略，发行团队不改 Flea 协议。

每次交接记录：任务编号、环境与提交、改动路径、复现命令、预期与实际、失败及未测项、证据路径、回退步骤、下一决策。没有真实结果不写“通过”。

## 8. 本轮 D0 交付与停止点

本轮只完成规划文档修订与事实核实（Arch 官方包数据库、包内容、Arch Wiki、CatOS 参考）。D0 交付后**停下等待架构审查**；不创建镜像/仓库、不改宿主机、不发布、不修改 `components/flea/`。下一阶段从 `build-and-release.md` §7 的 D1 清单开始。
