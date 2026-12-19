# Mote 安装器技术报告（开发阶段）

- 日期：2026-12-19
- 范围：`components/mote-installer`、离线系统源构建、ISO 打包与安装验收；不包含桌面会话/应用性能的正式成绩。
- 仓库：`MotelinuxOS/mote-desktop`（原 `Mote-destop`，2026-12-18 改名）；配套 `MotelinuxOS/mote-catalog`。
- 结论先行：**安装器已在一次性 UEFI QEMU VM 中完成断网离线安装（串口执行器与 GUI 向导两条路径）、从磁盘冷启动到 tuigreet 登录并进入桌面；已采集一次 QEMU TCG 安装阶段耗时、已安装桌面内存/CPU/磁盘占用样本，并修复 fallback initramfs 未生成缺陷。当前仍缺正式的多轮 p50/p95、真机/功耗/USB 与 `pacman -Syu` 性能成绩，不能宣称达到性能预算。**
- 原始数据见 [安装器测试数据](../data/installer-test-data.md)，本次实测证据见 [rolling-update-v3](../evidence/rolling-update-v3/README.md) 与 [GUI 离线安装/桌面实测](../evidence/gui-offline-install-desktop/README.md)，更早的完整安装+更新证据见 [rolling-update-v2](../evidence/rolling-update-v2/README.md)；性能预算与测量口径见 [performance-budget.md](../performance-budget.md)。

## 1. 已完成的能力

| 能力 | 状态 | 说明 |
| --- | --- | --- |
| 离线来源绑定 | 已实现、有单测 | 计划 schema v3 绑定 `backend`、`session_id`、`source`（清单 SHA-256、格式版本、镜像版本/架构、镜像文件名/摘要/大小、展开大小）；旧 schema、未知字段、后端与 source 组合非法均拒绝。 |
| 离线清单/签名/镜像校验 | 已实现、有单测 | `manifest.json` 解析与字段白名单；生产路径用 `gpgv` + `/usr/share/mote/offline-keyring.gpg` 验签；镜像流式 SHA-256 与大小校验；容量估算 = 展开量 + 10% 开销 + 512 MiB ESP + 2 GiB 更新余量。 |
| 写前零写入事务 | 已实现、有单测 | 伪设备与计数伪写入器覆盖损坏镜像、错误签名、旧计划、改来源、设备变化、容量不足、会话重放，写入器调用次数均为 0。 |
| 离线部署 | 已真实 VM 验证 | `preflight` 与写前复核后 `unsquashfs` 展开已验证镜像；本地重建 ISO 在断网 VM 中完整到 `done`，退出码 0；在线 `pacstrap` 仅保留为显式高级模式。 |
| 多盘安全边界 | 已实现提示、有单测 | 只允许写入所选的一块空白整盘；已有系统/数据/已挂载/有分区/有签名/只读/未知磁盘列为不可选并显示原因；多盘场景提示其他盘只读不变，不支持批量格式化、全部抹除或与现有发行版并存。 |
| fallback initramfs | 本次修复、已真实 VM 验证 | Arch 当前 `linux.preset` 只有 `PRESETS=('default')`，导致 `mkinitcpio -P` 不生成 `initramfs-linux-fallback.img`，安装器随后校验失败。新增 `boot::mkinitcpio_fallback_preset()` 写入 `default`+`fallback`、fallback 镜像路径与 `-S autodetect`，接入 `exec.rs` initramfs 阶段，附 2 个单测与静态断言。 |
| 来源/构建/签名 | 已实现、已构建验证 | `scripts/build-offline-source.sh` 生成干净目标根 SquashFS 与签名清单；`build-iso.sh` 暂存到 Live `/opt/mote/source/` 与 `/usr/share/mote/offline-keyring.gpg`；支持 `MOTE_REUSE_OFFLINE_SOURCE=1` 复用已校验产物（仅构建期）。 |
| 包构建问题修复 | 已验证 | Rust 包加入 `options=('!lto')`（解决 `-flto=auto` 导致 `ring` 链接缺符号）；`mote-session` 默认配置改到 `/etc/skel`/`/usr/share/mote/config/`；补齐 `mote-keyring`、`mote-screensaver`、`mote-cursors` 等包。 |

## 2. 隔离与安全设计要点

- GUI 无特权，只负责生成计划、异步校验来源/探测磁盘；特权写入只在独立 `mote-installer-exec` 中发生。
- 密码与 `GO`/`CANCEL` 仅通过 stdin 受保护通道传输并清零，不进入参数、环境、计划文件或日志。
- 计划文件 `0600`、`O_NOFOLLOW`，执行器检查所有者；写前重新探测磁盘身份、容量、挂载、UEFI 与来源，任何变化撤销确认。
- `GO` 后、第一次 `sgdisk` 前再次做磁盘与来源校验；首次写入后禁止普通取消，不自动重试分区/写入；错误事件区分 `writable=false/true` 与恢复边界。
- 离线目标根保留 pacman 本地数据库；存在 `/usr/share/mote/repo.conf` 时严格校验并写入目标 pacman 配置，导入并本地签名 Mote 仓库公钥；初始化并填充 Arch keyring。
- 多盘拓扑：首版不提供“多盘同时安装/批量格式化/双启动”自动流程；这是范围决策，后续支持需新增 ADR、逐盘意图模型、备份确认和恢复用例。

## 3. 本轮构建与真实验收结果

| 项目 | 结果 | 证据 |
| --- | --- | --- |
| 当前源码单元测试 | 55 个库测试 + 8 个 GUI/状态测试通过，1 个手动快照测试忽略；`cargo test --offline --locked --lib --bins` | [数据文档](../data/installer-test-data.md) §1 |
| 静态/桌面检查 | `tests/installer/static.sh`（含新增 fallback preset 断言）通过；`tests/desktop/session-scripts` 通过 | 同上 |
| Linux 交叉编译 | `x86_64-unknown-linux-gnu` release 两二进制编译通过（linker `x86_64-linux-gnu-gcc`） | 同上 |
| Arch 包构建 | 重建 `mote-installer` 7,497,748 B（QEMU TCG 全新编译 35m 30s）与 `mote-cursors` 284,890 B（8s） | 数据文档 §2 |
| ISO 重建 | 本地 `mote-2026.12.18-x86_64.iso` 4,043,681,792 B，SHA-256 `abebea5582dcf7e9e408f37d4bb0d0c320c60a798073f64d99e34d37bf5fb466`；`verify-iso.sh --offline-source` 通过；QEMU TCG 构建约 16m | 数据文档 §3 |
| 修复前真实 VM 复测 | CI ISO（`9b378af`，SHA `88cbffcb…`）在断网 UEFI VM 中离线安装至 `initramfs` 失败：`mkinitcpio 未生成 /boot/initramfs-linux-fallback.img`；`writable:true` | [rolling-update-v3](../evidence/rolling-update-v3/README.md) §1 |
| 修复后真实 VM 安装 | 新 ISO 在全新 32 GiB qcow2、2048 MiB、2 vCPU、TCG、OVMF、`--no-network` 中完成离线安装，`verified`→`done` = **305.894 s**，退出码 0 | [install-events.tsv](../evidence/rolling-update-v3/install-events.tsv) |
| GUI 离线安装 | 图形向导 7 步（来源校验→软件→磁盘→账户→核对→写入→完成）在该 ISO 上通过键盘导航真实完成，安装到 `done`（“Mote Linux 已安装完成”），非仅串口后端 | [GUI 安装截图](../evidence/gui-offline-install-desktop/README.md) |
| 安装后冷启动 | 仅用该磁盘、新 UEFI vars、不挂 ISO：systemd-boot 菜单显示主项与 fallback 项；默认启动到 `tuigreet` 登录并登录进入 Mote 桌面 | [installed-login.png](../evidence/rolling-update-v3/installed-login.png) · [installed-desktop.png](../evidence/gui-offline-install-desktop/13-installed-desktop.png) |
| 已安装桌面体验与占用 | 登录桌面、打开终端/启动器/Mote 设置；实测 MemAvailable 1,431.96 MiB、可读进程 PSS ≈403.8 MiB（含测量终端，Ironbar ≈217.2 MiB，约 54% 可读 PSS）、60 秒空闲约 98% idle/2% sys、根分区 3.6 GiB/31 GiB、ESP 269 MiB/511 MiB | [桌面数据](../evidence/gui-offline-install-desktop/README.md#4-已安装桌面的内存cpu占用数据) |
| 自研 `mote-shell` 顶栏实测与美化 | 在同一已安装盘换入自研栏（42px、深色鸢尾紫、分隔线/品牌/工作区组/时钟徽标/描边控件）：`mote-shell` PSS **15.81 MiB**（Ironbar 217.18 MiB）、UID 1000 可读 PSS **212.6 MiB**（原 403.8）、`MemAvailable` **1,539.36 MiB**（+107.4）、60s 空闲约 99–100% idle | [自研顶栏证据](../evidence/native-bar-beautify-2026-12-19/README.md) |
| 更早完整更新链路 | CI ISO（`dcbb7f9`，SHA `641b01bd…`）上完成离线安装、首次启动、`pacman -Syu` 与 `[mote]` 包升级，无需手工导入 keyring | [rolling-update-v2](../evidence/rolling-update-v2/README.md) |
| Live 启动抓帧 | 新 ISO 图形 Live 启动截图；顶栏图标正常渲染 | [d1-live-new-iso.png](../evidence/d1-live-new-iso.png) |

注意：
- 测试 ISO 均为开发构建（`MOTE_UNSIGNED_DEV=1`，内嵌临时开发密钥，含 `DEV_UNSIGNED` 标记），不可发布。
- 修复后本地 ISO 复用了 VM 上的旧离线源（manifest `3280e2d9…`，506 包），未包含后来加入 `target-packages.x86_64` 的 `mote-cursors`/`mote-shell`；本次验证的是安装器修复与启动链路，不是当前完整目标包集合的发布验收。
- 串口 rescue 执行器验收与 GUI 向导验收均已在上述新 ISO 上完成，并验证安装后登录/桌面/终端/启动器/设置；仍缺鼠标逐页点击、`installed-system-check.sh` 与当前最新 `target-packages.x86_64` 离线源复测。GUI 第 2 步旧提示文案（“离线镜像待接入 D1 产物”）在测试中发现并于源码修正，未进入当时 ISO。
- 已安装桌面实测为旧目标根（506 包，无 `mote-shell`/`mote-cursors`，使用 Ironbar）；不能代表当前目标包集合的最终桌面内存。具体数据见 [GUI 实测](../evidence/gui-offline-install-desktop/README.md)。

## 4. 安装性能：已有优化、实测拆分与未测项

### 4.1 已有的安装性能改动（提交 `9b378af`，不是本报告的新增测量结论）

- 去掉逐文件 `sync_all`，安装末尾统一 `syncfs`；
- 目标 ext4/vfat 挂载使用 `noatime`；
- `unsquashfs` 使用 `-no-progress -quiet`；
- 部署时清理离线镜像自带旧 initramfs，避免写入 ESP 后再覆盖；
- 离线目标 SquashFS 与 Live SquashFS 构建使用 `zstd -b 1M`（构建设置，影响镜像体积/解压速度）。

提交说明称其目标是减少 Live 离线安装的 USB 写开销，但**没有提供该提交前后的 A/B 对比数据**；本次只取得修复后单次 TCG 样本，因此不能宣称该项已有可量化提速。

### 4.2 本次单样本阶段耗时（本地重建 ISO，QEMU TCG）

| 阶段 | 耗时 (s) | 占比 | 备注 |
| --- | ---: | ---: | --- |
| preflight（含镜像摘要校验） | 25.934 | 8.5% | 密码/计划/探测/验签/1.77 GB 镜像 SHA-256 |
| 写前复核 | 25.633 | 8.4% | 再次探测磁盘并重算同一镜像摘要 |
| 分区 + 格式化 + 挂载 | 2.633 | 0.9% | partition 2.321 / format 0.207 / mount 0.105 |
| 离线部署 | 37.949 | 12.4% | 展开 3.67 GB 镜像 + 文件移动 + ESP 复制；展开约 96.6 MB/s、压缩镜像读取约 46.7 MB/s（单样本） |
| fstab | 0.362 | 0.1% | |
| 配置 + keyring | 45.162 | 14.8% | 尚未细分到具体命令 |
| 账户 + locale | 14.915 | 4.9% | account 1.068 / locale 13.847 |
| initramfs | 152.183 | 49.7% | `mkinitcpio -P` 生成 default + fallback（修复后两个镜像） |
| bootloader + cleanup | 1.123 | 0.4% | bootloader 0.323 / cleanup 0.800 |
| **verified → done** | **305.894** | **100%** | 单次样本，不含 install 前登录/引导时间 |

修复前 CI ISO `9b378af` 在 `initramfs` 阶段失败（仅生成 default，检查 fallback 失败），其 `preflight` 30.8 s、写前复核 29.9 s、deploy 37.7 s、configure 57.4 s、locale 16.7 s；对比见数据文档 §4。

### 4.3 基于实测的优化候选（部分实施，待复测，不宣称收益）

1. **重复的镜像摘要校验（已实施优化，待 VM 复测）**：原 preflight + 写前复核各读取整镜像一次，共占约 52 s（16.9%）。执行器现在在 preflight 仅校验清单、签名、绑定与镜像类型/大小（`verify_source_manifest_with`），用户确认 GO 后、首次分区写入前执行唯一一次执行器端整镜像 SHA-256（`verify_source_with`）；镜像摘要不匹配仍在任何写入前拒绝。SHA-256 读取缓冲从 64 KiB 提升到 256 KiB。GUI 第 2 步仍执行一次完整校验。下一步需在同条件 VM 记录前后阶段耗时，确认实际收益且不削弱损坏源零写入矩阵。
2. **`mkinitcpio -P` 生成两个 initramfs（并行受 CPU 与可用内存双门槛保护，待 2GB VM 复测）**：原占 152 s（49.7%），其中 fallback 是为恢复启动项所必需。只有同时满足至少 2 个可用 CPU 且 `/proc/meminfo` 的 `MemAvailable >= 2.5 GiB` 时才基于已迁移 preset 生成两个临时单 preset 文件，在同一个 `arch-chroot` 内并行运行 `mkinitcpio -p mote-installer-default` 与 `mkinitcpio -p mote-installer-fallback`，无论成败都清理临时文件；2GB VM 必然低于门槛，回退串行 `mkinitcpio -P`。在 2GB VM 做峰值内存实测前不宣称并行收益或允许低内存环境并行。
3. **configure/keyring 阶段**：占 45 s（14.8%），尚未拆分 `pacman-key --init`、`--populate`、GPG 导入/签名、镜像探测各自耗时；应增加内部阶段计时后再优化。
4. **deploy**：占 37.9 s（12.4%），需在真实磁盘/USB 上对比 `9b378af` 的改动，当前无法确认收益。

**未测**：多轮 p50/p95（按预算至少 10 次冷启动/20 次应用口径扩展）、安装器 PSS/CPU 峰值、USB/真盘写入、从安装到登录的完整首次启动时长、`pacman -Syu` 耗时与空间变化、损坏源/中断/零写入真实 VM 矩阵。性能预算表仍不应填入正式成绩。

**已安装桌面单次观测（不能替代正式预算）**：
- 2048 MiB / 2 vCPU QEMU TCG、旧离线源（无 `mote-shell`）下：`MemAvailable` 1,431.96 MiB；`MemTotal` 1,952 MiB；可读进程 PSS 总和 403.9 MiB（含测量用 foot 30.7 + bash 1.4 MiB；UID 1000 可读 PSS 403.8 MiB）；不可读的 labwc 等未计入（labwc RSS 83.4 MiB）。
- 主要占用：Ironbar PSS 217.2 MiB（约占可读 PSS 总和 54%）、fcitx5 67.9 MiB、Xwayland 17.3 MiB、xdg-desktop-portal 10.8 MiB、mako 10.8 MiB、polkit-gnome 10.6 MiB、wireplumber 9.0 MiB；测量终端 foot 30.7 MiB。
- 空闲 CPU（`vmstat 5 13`，60 s）：典型 `us 0 / sy 2 / id 98`，无 swap/块 IO；上下文切换约 54–70/s；屏保约 300 s 空闲触发。
- 磁盘：根 ext4 3.6 GiB/31 GiB（13%），ESP 269 MiB/511 MiB（53%，含 default+fallback initramfs）。
- 对照既有预览 Live 数据：旧 Ironbar 约 190–208 MiB PSS，原生 `mote-shell --panel` 预览约 11.6–12.5 MiB PSS；当前安装的旧目标根不含 `mote-shell`，需要重建离线源后在已安装桌面复测面板占用与启动/功耗。详见 [GUI 实测](../evidence/gui-offline-install-desktop/README.md)。
- **自研栏替换复测**：在同一已安装盘手动停止 Ironbar 并运行更新后的自研 `mote-shell`（payload 方式部署二进制/字体/最新 Mote Grid 壁纸，深色鸢尾紫外观）后：`mote-shell` PSS **15.81 MiB**（原 Ironbar 217.18 MiB，降低约 201.4 MiB）、RSS 26.56 MiB（原 219.2）、UID 1000 可读 PSS **212.6 MiB**（原 403.8 MiB）、`MemAvailable` **1,539.36 MiB**（原 1,431.96 MiB，+107.4 MiB）、60s 空闲约 99–100% idle（原约 98% idle/2% sys）、上下文切换约 44–68/s（原 54–70/s）。自研栏同时做了 42px 高度、表面+1px 底边线、品牌/工作区分隔与边框组、时钟徽标、托盘/电池/控制中心描边小控件与紧凑布局；新用户默认 seed 深色鸢尾紫外观（可切回浅色）。详见 [自研顶栏实测与美化](../evidence/native-bar-beautify-2026-12-19/README.md)。这仍是单次 QEMU TCG 样本，且尚未用最新目标包重建离线源/ISO 验证默认 provider 自动启动。
- **纯开机/无应用桌面（自研栏自动启动，QEMU TCG 2048 MiB/2 vCPU）**：QEMU 启动→tuigreet 登录界面 **29.34 s**；提交登录→桌面可操作 **7.99 s**；`systemd-analyze` = kernel 2.054 s + initrd 3.454 s + userspace 11.850 s = **17.359 s**（graphical.target 11.845 s userspace，不含 OVMF）。无终端/无应用时 `MemAvailable` **1,609,420 KiB（1571.70 MiB）**、`free -m` used 380 MiB；UID 1000 可读 PSS **190,059 KiB（185.60 MiB，含测量 sh 1.4 MiB）**；`mote-shell` PSS 15,517 KiB（15.15 MiB）/RSS 22,880 KiB（22.34 MiB）；60s idle 典型 `us0/sy1/id99`，无 swap/IO，上下文切换约 37–54/s。截图见 [自研顶栏证据 §5](../evidence/native-bar-beautify-2026-12-19/README.md#5-冷启动与纯桌面不启动软件数据)。

## 5. 待完成发布门槛

1. 用当前 `target-packages.x86_64`（含 `mote-cursors`、`mote-shell` 等）重建离线源与 ISO（本次复用旧源），再验证 `verify-iso.sh --offline-source` 与目标系统检查。
2. 在新 ISO 上执行 GUI 逐页安装、`live-check.sh`、`installed-system-check.sh`、第二次重启与完整 `pacman -Syu`。
3. 写前拒绝/取消/损坏源/错误签名/旧 schema/设备变化/热插拔的真实 VM 变体，使用 `tests/installer/vm-disk-guard.sh` 证明目标盘摘要不变；W1–W5 中断与不自动重试行为验证。
4. 在 KVM/真机与环境记录完整的前提下做多轮安装性能基准与 `9b378af` A/B 对比，再决定优化；预算未冻结前不得宣称安装速度成绩。
5. 正式发布前使用受保护环境中的 `MOTE_SIGN_KEY`，完成签名仓库/ISO 验证与 CI 工作流实际结果回填。
