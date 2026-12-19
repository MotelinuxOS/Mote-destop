# 安装器测试与性能数据（原始记录）

- 采集日期：2026-12-18 ~ 2026-12-19
- 环境：macOS arm64 开发机 + QEMU 11.1.4（x86_64 TCG）Arch Linux 构建 VM；非真机，不能作为正式性能成绩。
- 关联文档：[安装器技术报告](../reports/installer-technical-report.md) · [performance-budget.md](../performance-budget.md) · [安装器验收手册](../../tests/installer/README.md) · [本次真实 VM 证据](../evidence/rolling-update-v3/README.md) · [GUI 安装与桌面实测](../evidence/gui-offline-install-desktop/README.md) · [上一轮完整安装/更新证据](../evidence/rolling-update-v2/README.md)
- 约定：本文件只记录**实际观察到**的数据；未测项写“未测”，不用构建耗时或估算冒充安装性能。

## 1. 源码检查与单元测试

| 项目 | 结果 | 命令/环境 |
| --- | --- | --- |
| Rust 库测试 | 55 passed, 0 failed | `cargo test --offline --locked --manifest-path components/mote-installer/Cargo.toml --lib --bins`（macOS arm64，约 0.06 s） |
| GUI/状态测试 | 8 passed, 0 failed, 1 ignored（`render` 手动快照） | 同上，约 0.21 s |
| 安装器静态检查 | `OK: installer static checks` | `bash tests/installer/static.sh`（新增 `mkinitcpio_fallback_preset` 断言） |
| 桌面会话脚本检查 | `OK: desktop launcher, session shortcuts, ...` | `bash tests/desktop/session-scripts` |
| Linux 交叉编译 | 通过 | `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc cargo build --offline --locked --manifest-path components/mote-installer/Cargo.toml --release --target x86_64-unknown-linux-gnu --bins`（本次约 1m14s） |

覆盖的关键用例（以测试名记录）：

- `source::tests::manifest_and_binding_validate_and_reject_fields`
- `source::tests::manifest_rejects_unknown_json_fields`
- `source::tests::verifies_source_and_rejects_corruption`
- `source::tests::sha256_matches_known_vector`
- `transaction::tests::rejects_corrupt_source_without_writing`
- `transaction::tests::rejects_changed_source_and_old_plan_without_writing`
- `transaction::tests::rejects_device_changes_and_capacity_shortfall_without_writing`
- `transaction::tests::rejects_replayed_session_without_writing`
- `transaction::tests::valid_offline_plan_writes_only_after_all_checks`
- `exec::tests::offline_selection_requires_packages_in_manifest`
- `boot::tests::fallback_preset_enables_default_fallback_image_and_options`（本次新增）
- `boot::tests::fallback_preset_adds_missing_settings`（本次新增）
- `main/tests::multi_disk_notice_explains_single_target_boundary`
- `main/tests::offline_failure_can_explicitly_switch_online`

## 2. Arch VM 源码包构建数据（QEMU TCG）

| 包 | 产物大小（压缩包） | 时间/备注 |
| --- | ---: | --- |
| `mote-installer-0.1.0-1-x86_64.pkg.tar.zst`（本次重建，含 fallback 修复） | 7,497,748 B | 全新 release 编译日志 `Finished release profile in 35m 30s`（QEMU TCG，全依赖重编译） |
| `mote-installer-0.1.0-1-x86_64.pkg.tar.zst`（较早构建） | 7,467,421 B | 之前增量重建 5m 28s；不含 fallback 修复 |
| `mote-cursors-0.1.0-1-any.pkg.tar.zst`（本次新增） | 284,890 B | 打包约 8 s |
| `mote-settings-0.1.0-1-x86_64.pkg.tar.zst` | 5,385,859 B | 全新 TCG 构建（与 software 并行），日志 `Finished release profile in 71m 08s` |
| `mote-software-0.1.0-1-x86_64.pkg.tar.zst` | 5,078,206 B | 全新 TCG 构建（并行），日志 `Finished release profile in 66m 30s` |
| `mote-launcher-0.1.0-1-x86_64.pkg.tar.zst` | 4,715,490 B | 本轮较早构建 |
| `mote-session-0.1.0-1-any.pkg.tar.zst` | 3,263,113 B | 元数据/脚本包 |
| `mote-screensaver-0.1.0-1-x86_64.pkg.tar.zst` | 2,476,337 B | 复用缓存目标后增量构建 |
| `mote-plymouth-0.1.0-1-any.pkg.tar.zst` | 27,690 B | 主题/资源配置包 |
| `mote-branding-0.1.0-3-any.pkg.tar.zst` | 23,864 B | 品牌资源 |
| `mote-keyring-1-1-any.pkg.tar.zst` | 7,020 B | 公钥/信任文件包 |
| `mote-desktop-0.1.0-1-any.pkg.tar.zst` | 5,627 B | 元包 |

构建环境工具（build receipt 记录）：`archiso 92-1`、`mkinitcpio 42.2-1`、`pacman 7.1.0.r9.g54d9411-4`、`rust 1:1.100.1-2`、`gnupg 2.4.9-4`。

说明：以上时间为 QEMU TCG 模拟环境下的构建时间，只用于说明构建成本，不构成安装器运行性能。

## 3. 离线源、ISO 与 CI 测试对象

### 3.1 本次修复后本地重建 ISO（真实安装验证对象）

- 源码：`mote-desktop` `8b23900` 工作树 + fallback preset 修复（随后提交为 `93954db`；本地构建验证时该修复与提交内容一致）
- 构建：`MOTE_UNSIGNED_DEV=1 MOTE_REUSE_OFFLINE_SOURCE=1 SOURCE_DATE_EPOCH=1797570000 scripts/build-iso.sh`，QEMU TCG 构建约 15m59s（20:39:02 → 20:55:01 UTC）
- ISO：`mote-2026.12.18-x86_64.iso`
  - 大小：4,043,681,792 B
  - SHA-256：`abebea5582dcf7e9e408f37d4bb0d0c320c60a798073f64d99e34d37bf5fb466`
  - `scripts/verify-iso.sh dist/mote-2026.12.18-x86_64.iso --offline-source dist/offline-source`：通过（开发密钥 WARNING）
  - 本地副本：`/private/tmp/commandcode-501/-Users-mac-Mote-team/422f4802-cde4-42f8-8625-82aa1db57c39/scratchpad/mote-v3.iso`（会话临时目录，不提交）
- 复用的离线源（旧目标根，未重建）：
  - 版本 `2026.12.18`，`x86_64`，内核 `7.3.9-arch1-1`，`SOURCE_DATE_EPOCH=1797570000`
  - `root.squashfs`：1,770,561,536 B（约 1.65 GiB）；展开 3,667,952,623 B（约 3.42 GiB）；100,766 文件；506 包
  - image SHA-256：`b15ae4f4ad25e3f382a3d0d2dcd5344b1cb712db7b7bedfae38c8a6dcedc5056`
  - manifest 大小 35,119 B；manifest SHA-256：`3280e2d927c482ebae92f3c4bf93fc3b792c62597de5a7c7b9f3f8e4e55c21a8`
  - 开发签名密钥：`Mote Dev Offline Source (ephemeral dev key)`（`DEV_UNSIGNED` 标记，不可发布）
  - build receipt：mote-catalog ref `ee4f431b3d2d0579a51eebc8f96c061b04c09d9c`，tree SHA-256 `f2ce04113402be44679a54f7b38c5630e930d2260cee92f4b81c4ee955f3fd59`；`desktop_commit`/`catalog_commit` 为 `unknown`
  - 限制：旧目标根缺少当前 `target-packages.x86_64` 新增的 `mote-cursors`、`mote-shell` 等内容；本次用于验证安装器修复与启动链路，不代表最新完整目标包集合验收。

### 3.2 修复前 CI ISO（失败复现对象，run 20 / 9b378af）

- ISO SHA-256：`88cbffcbe31dc409f9d84de21bf8a2e51751887e964657d793bccaee5c82f999`；大小 4,021,223,424 B
- 离线源：manifest SHA-256 `187b0206907eac58839d255e1e7ddb02f2321611a57cb8df4e39288065a95416`；image SHA `3b87ae961299ab8ac31fefedf2f24ecabe16f6bd4e57109a4a125e3158dbb9f4`；image 1,743,720,448 B；展开 3,674,263,360 B
- 结果：在 `initramfs` 阶段失败（fallback 镜像未生成），失败事件见 [ci-9b378af-failed-events.tsv](../evidence/rolling-update-v3/ci-9b378af-failed-events.tsv)。

### 3.3 更早 CI ISO（完整安装/更新已验证，run 18 / dcbb7f9）

- ISO SHA-256：`641b01bd98db9cddb2ac378f93b34d641bf5955efb4b27d74ca554305d61caa6`；大小 4,081,565,696 B
- 已完成：离线安装到 `done` → 磁盘冷启动 → `tuigreet` 登录/桌面 → `pacman -Syu` 与 `[mote]` 升级（无需手工 keyring 步骤）；证据 [rolling-update-v2/README.md](../evidence/rolling-update-v2/README.md)。没有阶段耗时数据。

### 3.4 更早本地开发 ISO（已被 v3 取代）

- `mote-new.iso` SHA-256：`163cec77a562c58367e1d9b829095f9d881bffe469d79d02728e632865cb7682`，大小 4,082,356,224 B；含较早 `mote-installer` 包，**在 bootloader 阶段因 `arch-chroot`/systemctl 修复尚未进入包而失败**，属于陈旧产物，不是当前源码行为。已由 3.1 的 v3 与 CI 证据取代。

## 4. 真实 VM 离线安装与性能观测（QEMU TCG）

### 4.1 环境

- macOS arm64、QEMU 11.1.4、x86_64 TCG（无 KVM/HVF）、OVMF UEFI（`--fresh-ovmf`）、2048 MiB 内存、2 vCPU
- 全新 32 GiB qcow2 空白盘（每次全新创建）、`--no-network`、VNC 仅绑定 `127.0.0.1`
- 方式：Live rescue 引导 + 串口 root 控制台 + `mote-installer-exec --plan`（计划 `backend=offline`，用户 `mote`，主机名 `mote-test`，`zh_CN.UTF-8`，`Asia/Shanghai`，软件 `foot`+`thunar`，512 MiB ESP，ext4，systemd-boot UEFI）
- 计时方法：驱动从串口接收 `ExecEvent` 的单调时间戳（秒），事件间差值近似阶段耗时；单样本。

### 4.2 修复后 v3：成功安装（verified → done）

原始事件：[install-events.tsv](../evidence/rolling-update-v3/install-events.tsv)；输出：[install-output.txt](../evidence/rolling-update-v3/install-output.txt)。

| 阶段 | 时间点 (s) | 阶段耗时 (s) | 占比 |
| --- | ---: | ---: | ---: |
| verified（含 preflight/摘要校验） | 25.934 | 25.934 | 8.5% |
| partition 前置写前复核 | 51.567 | 25.633 | 8.4% |
| partition | 53.888 | 2.321 | 0.8% |
| format | 54.095 | 0.207 | 0.1% |
| mount | 54.200 | 0.105 | 0.0% |
| deploy | 92.149 | 37.949 | 12.4% |
| fstab | 92.511 | 0.362 | 0.1% |
| configure | 137.673 | 45.162 | 14.8% |
| account | 138.741 | 1.068 | 0.3% |
| locale | 152.588 | 13.847 | 4.5% |
| initramfs | 304.771 | 152.183 | 49.7% |
| bootloader | 305.094 | 0.323 | 0.1% |
| cleanup | 305.894 | 0.800 | 0.3% |
| done / 合计 | 305.894 | 305.894 | 100% |

- Deploy 吞吐（按展开量/压缩镜像量计算，单样本）：展开 3,667,952,623 B / 37.949 s ≈ 96.7 MB/s；压缩镜像 1,770,561,536 B / 37.949 s ≈ 46.7 MB/s。仅 QEMU TCG/临时 qcow2 参考，不能代表 USB/真盘。
- 安装后冷启动（仅磁盘、新 UEFI vars、无 ISO）：systemd-boot 菜单显示 `Mote Linux` 与 `Mote Linux (fallback)`；默认启动到 `tuigreet` 登录界面，输入 `mote` 与测试密码后进入 Mote 桌面。截图见 [installed-login.png](../evidence/rolling-update-v3/installed-login.png)、[installed-desktop.png](../evidence/rolling-update-v3/installed-desktop.png)。未测量精确启动时长，未运行 `installed-system-check.sh`。

### 4.3 修复前 CI ISO 9b378af：失败与对比

原始事件：[ci-9b378af-failed-events.tsv](../evidence/rolling-update-v3/ci-9b378af-failed-events.tsv)。

| 事件 | 时间点 (s) | 阶段耗时 (s) | 说明 |
| --- | ---: | ---: | --- |
| verified | 30.789 | 30.789 | preflight，含 1.74 GB 镜像摘要校验 |
| partition | 60.726 | 29.937 | 写前复核 |
| format | 62.139 | 1.413 | |
| mount / deploy 开始 | 62.457 | 0.318 | |
| deploy | 100.176 | 37.719 | 3.67 GB 展开 |
| fstab | 100.654 | 0.478 | |
| configure | 158.048 | 57.394 | |
| account | 159.323 | 1.275 | |
| locale | 176.065 | 16.742 | |
| initramfs 失败 | 212.193 | 36.128 | 只生成 default，随后 fallback 检查失败；writable=true |

对比（单样本，镜像尺寸略有不同，仅定位瓶颈）：preflight 30.8→25.9 s；写前复核 29.9→25.6 s；deploy 37.7→37.9 s；configure 57.4→45.2 s；locale 16.7→13.8 s；initramfs 36.1→152.2 s（从仅 default 到 default+fallback 成功）。

### 4.4 Live 启动观测（旧开发 ISO，非性能成绩）

- QEMU UEFI + OVMF、3072 MiB、一次性空白盘、`--no-network`、`scripts/qemu-test.sh` + QMP 抓帧；进入 Live 图形会话，截图 [d1-live-new-iso.png](../evidence/d1-live-new-iso.png)（等待超时后落在 Mote Grid 屏保；顶栏图标正常）。精确启动时长未测量。

### 4.5 GUI 离线安装与已安装桌面实测（本地重建 ISO v3）

- 方式：同一本地重建 ISO (`abebea5582dc…`)，全新 32 GiB 空白盘、2048 MiB、2 vCPU、QEMU TCG、OVMF、`--no-network`；Live 图形会话打开 `Mote 安装程序`，通过 QMP 键盘注入（Tab/Enter/Space）走完 7 步：地区与输入（默认）→安装来源（离线镜像校验显示“离线镜像可用”，2026.12.18 / root.squashfs / 1.6 GiB→3.4 GiB）→软件选择（Foot、Thunar）→目标磁盘（选中 32 GiB `/dev/vda`，ESP 512 MiB + ext4 31.5 GiB）→本地账户（mote/mote + 测试密码）→核对方案（勾选确认）→安装（preflight 可以写入→开始写入磁盘→进度 deploy/configure/initramfs→“Mote Linux 已安装完成”）。
- 截图与详细步骤：[GUI 证据目录](../evidence/gui-offline-install-desktop/README.md)。GUI 写入阶段没有独立事件时间戳；同后端执行器直接验收实测 `verified→done` 305.894 s（§4.2）。
- 该 ISO 的 GUI 文案 bug：第 2 步旧提示仍写“在线模式（高级）……离线镜像安装待接入 D1 产物”；已在源码 `main.rs` 修正，未进入本次 ISO。
- 安装后冷启动：仅安装盘、新 OVMF vars、不挂 ISO、`--no-network`；QEMU 启动约 134.1 s 时首次抓帧已到 `tuigreet` 登录界面（首次抓帧时间，不是精确首帧）；登录 `mote` 后进入桌面，打开终端（W-Return/foot）、启动器（W-space/fuzzel；搜索 mote 显示 Mote 设置/软件中心）、Mote 设置窗口成功。
- 内存/占用（登录桌面稳定后，终端测量命令运行中；旧离线源 506 包，无 `mote-shell`/`mote-cursors`，使用 Ironbar）：
  - Guest MemTotal 1,999,076 KiB（约 1952 MiB）；MemFree 587,800 KiB；MemAvailable **1,466,328 KiB（约 1,431.96 MiB）**；SwapTotal 0；`free -m`: total 1952 / used 520 / free 574 / shared 21 / buff-cache 1027 / available 1432。
  - 可读进程 PSS 总和 **413,585 KiB ≈ 403.9 MiB**；UID 1000 可读 PSS 总和 **413,478 KiB ≈ 403.8 MiB**（包含测量用 foot 30.7 + bash 1.4 MiB；labwc 等不可读 PSS 未计入）。
  - 可读 PSS Top (KiB): ironbar 222,392 (217.18 MiB); fcitx5 69,518 (67.89); foot 31,428 (30.69); Xwayland 17,682 (17.27); xdg-desktop-portal 11,076 (10.82); mako 11,059 (10.80); polkit-gnome-au 10,894 (10.64); wireplumber 9,222 (9.01); xdg-desktop-portal 6,741 (6.58); pipewire 4,343 (4.24); swaybg 4,195 (4.10); pipewire-pulse 2,452 (2.39); xdg-document-portal 1,835 (1.79); bash 1,419 (1.39); at-spi2-registryd 1,200 (1.17); mote-bar 1,168 (1.14); at-spi-bus-launcher 1,157 (1.13)。
  - 参考 RSS Top（含共享页，不可当物理内存绝对值）：ironbar 224,492 KiB、fcitx5 85,356、labwc 83,380、foot 59,592、Xwayland 36,440、polkit-gnome 32,696、xdg-desktop-portal 32,464、mako 28,380、portal 22,696、wireplumber 22,348、systemd-journal 17,600 等。
  - 60 秒空闲 CPU（`vmstat 5 13`，12 个 5 s 样本）：典型 `us 0% / sy 2% / id 98%`（一个样本 `sy 4 / id 94`），`wa/st/gu 0`；r 多数 0（一个样本 1），b 0；中断约 147–229/s，上下文切换约 54–70/s；`si/so/bi/bo` 全 0；free ~587,716–587,728 KiB，buff 15,144 KiB，cache ~1,037,340–1,037,384 KiB 基本稳定。
  - 磁盘：根 `/dev/vda2` 31 GiB，已用 3.6 GiB，可用 26 GiB（13%）；ESP `/dev/vda1` 511 MiB，已用 269 MiB，可用 243 MiB（53%，含 default+fallback initramfs 与 systemd-boot）。
  - 约 300 s 空闲进入 Mote Grid 屏保并可按键唤醒；登录后 Wayland/fcitx5 诊断通知出现。
  - 对照：既有旧预览 Live 会话可读用户 PSS 319.71 MiB、Ironbar PSS 190.25 MiB（3072 MiB、带安装器、旧 ISO）；既有原生 `mote-shell --panel` 预览 PSS 11.6–12.5 MiB（对照 Ironbar 190–208 MiB）。当前安装的旧离线源不含 `mote-shell`，因此不能作为最新目标包的最终桌面内存结论。
- 限制：单次 QEMU TCG 样本；未用鼠标逐页点击；未跑 `installed-system-check.sh`；旧离线源底部左角仍有旧 Ironbar 字符方块显示问题；未测真机/多轮 p50/p95/功耗/启动细粒度时间。

### 4.6 自研 `mote-shell` 顶栏替换实测与详细美化（同一已安装盘，2026-12-19）

- 原因说明：§4.5 的旧离线目标根（506 包）早于 `mote-shell` 加入，故当时自动启动的是旧 Ironbar；当前源码默认 provider 已是 `mote-shell`（Ironbar 仅缺失/崩溃回退）。
- 部署方式（验证用）：同一已安装 VM 盘，新增只读 payload CD（本地交叉编译同源码 `mote-shell`、`MoteDisplay-Regular.ttf`、重新渲染的 Mote Grid 壁纸）；在桌面设置 `~/.config/mote/appearance` 为 `mode=dark/accent=iris/motion=normal`，停止旧 `mote-bar`/Ironbar 后运行 `mote-shell --panel`，并替换 `/usr/share/mote/wallpapers/mote-grid.png` 重启 swaybg 修复左下角字符方块。
- 视觉/布局改动（写入源码）：42px 高；`bg_surface` 表面 + 1px 底部分隔线；左侧 semibold 品牌锁定与工作区边框组（active accent/urgent outline/禁用、2px 间距）；品牌/工作区与状态/控制中心间 1px 竖线；中央 muted 时钟徽标（Clock/Calendar 图标 + medium 字体，点击切换日期）；右侧托盘图标、small outline 电池（≤15% danger）、small outline Control Center（Settings 图标 + 文本 + ChevronDown；窄屏 icon-only）；<800px 紧凑布局（隐藏品牌文字、减少工作区、隐藏按钮文字）；`mote-session` 安装 `/usr/share/mote/config/appearance` 并在首次登录 seed 用户外观（已有配置不覆盖），新会话默认深色鸢尾紫；`mote-shell` pkgrel 3 / `mote-session` pkgrel 6；CPUI 快照新增 `panel-dark`、`panel-dark-status`。
- 实测数据（同盘、同终端 foot 打开、QEMU TCG 2048 MiB / 2 vCPU 单样本，PSS=`smaps_rollup`，labwc 等不可读 PSS 未计入）：

| 指标 | 旧 Ironbar | 自研 mote-shell | 变化 |
| --- | ---: | ---: | ---: |
| 顶栏进程 PSS | 222,392 KiB (217.18 MiB) | **16,188 KiB (15.81 MiB)** | -206,204 KiB (-201.4 MiB) |
| 顶栏进程 RSS | 224,492 KiB (219.2 MiB) | **27,196 KiB (26.56 MiB)** | -197,296 KiB (-192.7 MiB) |
| UID 1000 可读 PSS 总和 | 413,478 KiB (403.8 MiB) | **217,745 KiB (212.6 MiB)** | -195,733 KiB (-191.1 MiB) |
| MemAvailable | 1,466,328 KiB (1431.96 MiB) | **1,576,308 KiB (1539.36 MiB)** | +109,980 KiB (+107.4 MiB) |
| 空闲 60s CPU (`vmstat 5 13`) | us0/sy2/id98 典型（单 sy4/id94） | us0/sy0–1/id99–100（多数 100） | 更低 |
| 上下文切换 / 中断 | ~54–70/s / ~147–229/s | ~44–68/s / ~122–145/s | 略低 |
| free / cache (60s) | ~587,716–587,728 / ~1,037,340–1,037,384 KiB | 752,112 / 992,256 KiB | free +160.5 MiB |
| Swap / 块 IO | 0 / 0 | 0 / 0 | 持平 |

- 截图与原始记录：[自研顶栏证据目录](../evidence/native-bar-beautify-2026-12-19/README.md)（含实际桌面、内存/RSS、顶栏 PSS、60s vmstat、暗色/浅色/紧凑预览快照）。
- 验证命令：`components/mote-shell` `cargo test --locked --offline -- --include-ignored`、Linux 交叉编译 release、`tests/desktop/session-scripts`、`tests/installer/static.sh`。
- 限制：payload 方式验证于旧离线根；未用当前最新 `target-packages.x86_64` 重建离线源/ISO 复测默认 provider 自动启动与深色 seed；QEMU 无电池故电池样式仅预览快照覆盖；单次 TCG 样本，不是正式预算；未做鼠标交互/多屏/缩放/真机测试。

#### 4.6.1 纯开机与不启动软件的纯桌面（同一已安装盘、自研栏自动启动）

- 环境：仅磁盘、无 ISO、新 OVMF vars、无网络、QEMU TCG、2048 MiB / 2 vCPU；自研 `mote-shell` 通过用户 `mote-bar.service` override 随会话自动启动。
- 开机耗时（墙钟，QMP 抓帧轮询）：QEMU 启动→`tuigreet` 登录界面 **29.34 s**；提交登录→桌面可操作 **7.99 s**；`systemd-analyze time`：**2.054 s (kernel) + 3.454 s (initrd) + 11.850 s (userspace) = 17.359 s**；`graphical.target reached after 11.845 s in userspace`（不含 OVMF 固件；QEMU TCG，仅 VM 参考）。
- 纯桌面内存（终端已关闭、无应用；脚本在终端退出后静置 8 s 采样，含测量 sh 约 1.4 MiB）：`MemTotal=1,999,076 KiB`；`MemFree=1,145,916 KiB`；`MemAvailable=1,609,420 KiB`（约 **1571.70 MiB**）；Swap 0；`free -m`: total 1952 / used 380 / free 1119 / shared 18 / buff-cache 615 / available 1571；UID 1000 可读进程 PSS 总和 **190,059 KiB（185.60 MiB）**；`mote-shell` PSS **15,517 KiB（15.15 MiB）** / RSS **22,880 KiB（22.34 MiB）**；mako PSS 20,737、xdg-desktop-portal 11,988、polkit-gnome 11,942、wireplumber 9,696、portal 7,207、pipewire 4,377、swaybg 4,318 等（labwc PSS 不可读，RSS 80,592 KiB 供参考）。
- 60 秒空闲（无终端，`vmstat 5 13`）：典型 `us 0 / sy 1 / id 99`；r 多数 0（一个样本 1），b 0；中断约 43–55/s，上下文切换约 37–54/s；swap/块 IO 全 0；free ~1,139,936–1,146,044 KiB，cache ~619,412–619,440 KiB。
- 对照：同一自研栏 + foot 终端打开时 `MemAvailable=1539.36 MiB`、UID 1000 PSS 212.6 MiB；差额约 +32.3 MiB 可用 / -27 MiB PSS，与 foot 约 30.7 MiB + bash 1.4 MiB 一致。
- 证据：[自研顶栏证据 §5](../evidence/native-bar-beautify-2026-12-19/README.md#5-冷启动与纯桌面不启动软件数据)（截图 09–13、`boot-timing.txt`）。

## 5. 安装性能采集清单（仍需补测）

| 字段 | 状态 | 采集方法 |
| --- | --- | --- |
| 单次阶段耗时（v3 TCG） | **已采集** | 见 §4.2；单样本，不可作正式成绩 |
| 多轮重复与 p50/p95 | 未测 | 至少 10 次冷启动/重复安装；保留失败样本与环境记录 |
| 安装器内存/CPU（安装过程） | 未测 | 采样 `mote-installer`、`mote-installer-exec` 的 PSS 峰值与 CPU 时间 |
| 已安装桌面内存/CPU（旧目标根） | **单次已采集** | 见 §4.5；QEMU TCG 单样本，不等于正式成绩；需在新目标包离线源与 KVM/真机复测 |
| USB/真盘写吞吐 | 未测 | 目标参考机或授权 KVM 环境，记录盘型号/缓存状态；对照 `9b378af` 前后 |
| 完整首次启动到登录/桌面可操作 | 未测（仅确认可达登录/桌面） | 外部计时：UEFI → 登录提示 → 桌面可操作 |
| `pacman -Syu` 耗时与空间 | 未测（v2 仅功能通过） | 官方 Arch 升级事务 + `[mote]` 包升级；ESP/根空间变化 |
| 失败注入/零写入/中断 | 未测于此 ISO | 损坏源/错误签名/旧 schema/改来源/设备变化/热插拔/取消/W1–W5；`vm-disk-guard.sh` 验证磁盘 SHA-256 不变 |

## 6. 本轮发现并修复的问题（与数据相关）

- **fallback initramfs 未生成**：Arch 现行 `linux.preset` 只含 `PRESETS=('default')`，`#fallback_*` 均注释；安装器校验 `initramfs-linux-fallback.img` 时在真实 VM 失败。修复 `boot::mkinitcpio_fallback_preset()` 并在 `exec.rs` 写回目标 preset；新增 2 个单测和静态断言，并在新 ISO 真实 VM 安装/启动验证通过。
- **陈旧包进入 ISO**：之前本地 ISO 的 `mote-installer` 包早于 keyring/systemctl 修复，真实 VM 安装停在 `bootloader`（`arch-chroot`/systemctl enable 失败）；重建包后修复。CI ISO 9b378af 已包含该修复。
- Rust 包 `makepkg` 默认 LTO 给 C 依赖（`ring`）加 `-flto=auto` 导致链接缺符号 → Rust 包 `options=('!lto')`。
- `mote-session` 默认配置写入 `/etc/xdg/foot/foot.ini`、`/etc/xdg/fuzzel/fuzzel.ini` 与官方包文件冲突 → 改到 `/etc/skel/.config/` 与 `/usr/share/mote/config/`。
- 离线目标包清单新增 `mote-keyring`、`mote-screensaver`、`mote-cursors`、`mote-shell` 等包，需要纳入本地仓库构建后再构建目标根。
- 顶栏缺图标原因：缺 `ttf-nerd-fonts-symbols` 与安装器桌面项 ID 与窗口 `app_id` 不一致（`org.motelinux.Installer`）；已补包依赖、改名桌面项并加图标别名。
- 开发构建期间曾因在旧 mkarchiso 仍运行时清理 `dist/work` 导致 Live 根被部分删除、hook `execv` 失败；最终干净重跑通过。

## 7. 更新记录

- 2026-12-19：补入真实 VM 修复前失败复现与修复后成功安装/冷启动数据；新增 fallback preset 修复；当前安装性能为单样本 QEMU TCG 阶段拆分，尚无正式预算成绩。
