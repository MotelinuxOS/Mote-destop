# 安装器测试与性能数据（原始记录）

- 采集日期：2026-12-18 ~ 2026-12-19
- 环境：macOS arm64 开发机 + QEMU 11.1.4（x86_64 TCG）Arch Linux 构建 VM；非真机，不能作为正式性能成绩。
- 关联文档：[安装器技术报告](../reports/installer-technical-report.md) · [performance-budget.md](../performance-budget.md) · [安装器验收手册](../../tests/installer/README.md)
- 约定：本文件只记录**实际观察到**的数据；未测项写“未测”，不用构建耗时或估算冒充安装性能。

## 1. 源码检查与单元测试

| 项目 | 结果 | 命令/环境 |
| --- | --- | --- |
| Rust 库测试 | 53 passed, 0 failed | `cargo test --offline --locked --manifest-path components/mote-installer/Cargo.toml --lib --bins`（macOS arm64） |
| GUI/状态测试 | 8 passed, 0 failed, 1 ignored（`render` 手动快照） | 同上；库测试约 0.04 s，GUI 测试约 0.20 s（本机测试耗时，不代表目标机性能） |
| 安装器静态检查 | `OK: installer static checks` | `bash tests/installer/static.sh` |
| 桌面会话脚本检查 | `OK: desktop launcher, session shortcuts, ...` | `bash tests/desktop/session-scripts` |
| Linux 交叉编译 | 成功（debug/test 与 release） | `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc cargo build --offline --locked --manifest-path components/mote-installer/Cargo.toml --release --target x86_64-unknown-linux-gnu --bins`，缓存命中时约 8.75 s |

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
- `main/tests::multi_disk_notice_explains_single_target_boundary`
- `main/tests::offline_failure_can_explicitly_switch_online`

## 2. Arch VM 源码包构建数据（QEMU TCG）

| 包 | 产物大小（压缩包） | 时间/备注 |
| --- | ---: | --- |
| `mote-installer-0.1.0-1-x86_64.pkg.tar.zst` | 7,467,421 B | 本轮增量重建 5m 28s（依赖缓存复用；二进制 15,007,808 B + 3,166,304 B） |
| `mote-settings-0.1.0-1-x86_64.pkg.tar.zst` | 5,385,859 B | 全新 TCG 构建（与 software 并行，2 jobs）日志 `Finished release profile in 71m 08s` |
| `mote-software-0.1.0-1-x86_64.pkg.tar.zst` | 5,078,206 B | 全新 TCG 构建（并行），日志 `Finished release profile in 66m 30s` |
| `mote-launcher-0.1.0-1-x86_64.pkg.tar.zst` | 4,715,490 B | 本轮较早构建 |
| `mote-session-0.1.0-1-any.pkg.tar.zst` | 3,263,113 B | 元数据/脚本包 |
| `mote-screensaver-0.1.0-1-x86_64.pkg.tar.zst` | 2,476,337 B | 复用缓存目标后增量构建 |
| `mote-plymouth-0.1.0-1-any.pkg.tar.zst` | 27,690 B | 主题/资源配置包 |
| `mote-branding-0.1.0-3-any.pkg.tar.zst` | 23,864 B | 品牌资源 |
| `mote-keyring-1-1-any.pkg.tar.zst` | 7,020 B | 新增公钥/信任文件包 |
| `mote-desktop-0.1.0-1-any.pkg.tar.zst` | 5,627 B | 元包 |

构建环境工具（build receipt 记录）：`archiso 92-1`、`mkinitcpio 42.2-1`、`pacman 7.1.0.r9.g54d9411-4`、`rust 1:1.100.1-2`、`gnupg 2.4.9-4`。

说明：包大小来自本轮 Arch VM 实际产物（其中 `mote-installer` 为包含多盘提示之前构建的产物，需重新打包）；以上时间为 QEMU TCG 模拟环境下的构建时间（且并行构建互相争用 CPU），只用于说明本机/CI 构建成本，不构成安装器运行性能。

## 3. 离线系统源与 ISO 数据

- 版本：`2026.12.18`；架构：`x86_64`；内核：`7.3.9-arch1-1`；`SOURCE_DATE_EPOCH=1797570000`
- 离线镜像文件：`root.squashfs`
  - 镜像大小：1,770,561,536 B（约 1.65 GiB）
  - 展开大小：3,667,952,623 B（约 3.42 GiB）
  - 文件数量：100,766
  - 软件包数量：506
  - 镜像 SHA-256：`b15ae4f4ad25e3f382a3d0d2dcd5344b1cb712db7b7bedfae38c8a6dcedc5056`
  - 清单大小：35,119 B；清单内部 SHA-256：`3280e2d927c482ebae92f3c4bf93fc3b792c62597de5a7c7b9f3f8e4e55c21a8`
  - 开发签名密钥：`Mote Dev Offline Source (ephemeral dev key)`（`DEV_UNSIGNED` 标记，开发产物，不可发布）
  - build receipt 的 source lock：mote-catalog ref `ee4f431b3d2d0579a51eebc8f96c061b04c09d9c`，tree SHA-256 `f2ce04113402be44679a54f7b38c5630e930d2260cee92f4b81c4ee955f3fd59`（`desktop_commit` / `catalog_commit` 为 `unknown`，正式发布需补齐）
- ISO：`mote-2026.12.18-x86_64.iso`
  - 大小：4,082,356,224 B（约 3.80 GiB）
  - SHA-256：`163cec77a562c58367e1d9b829095f9d881bffe469d79d02728e632865cb7682`
  - `scripts/verify-iso.sh dist/mote-2026.12.18-x86_64.iso --build-epoch 1797570000 --offline-source dist/offline-source`：通过；离线镜像摘要与清单签名均校验通过（开发密钥有 WARNING）。
  - 本地副本：`/private/tmp/commandcode-501/-Users-mac-Mote-team/422f4802-cde4-42f8-8625-82aa1db57c39/scratchpad/mote-new.iso`（会话临时目录，不提交）。

## 4. QEMU Live 启动观测（非性能成绩）

- 方式：QEMU UEFI + OVMF、3072 MiB / 一次性空白虚拟盘、`--no-network`、VNC 仅 `127.0.0.1`；使用 `scripts/qemu-test.sh` 启动并 QMP 抓帧。
- 观察：新 ISO 最终进入 Live 图形会话并完成抓帧，截图 [evidence/d1-live-new-iso.png](../evidence/d1-live-new-iso.png)。由于等待超过空闲阈值（约 300 s），截图显示 Mote Grid 屏保画面；顶栏显示 Mote 菜单、日期时间、音量与电池图标，图标正常渲染，无此前方框问号乱码。
- 未取得：从 UEFI 启动到 greetd/安装器可交互的精确带时序秒数；`tests/installer/live-check.sh`、`installed-system-check.sh`、`vm-acceptance.sh` 的正式通过记录；安装/重启结果。

## 5. 安装性能采集清单（待执行，尚无数据）

所有下表项当前均为 **未测（NOT_RUN）**。执行环境必须是新的一次性 UEFI VM（优先 KVM/真机授权环境），每次记录 CPU/内存/加速方式、磁盘型号、ISO SHA-256、提交号、缓存状态和完整日志。

| 字段 | 采集方法 |
| --- | --- |
| W1 分区 / W2 部署 / W3 配置 / W4 引导 / W5 封存耗时 | 在串口/执行器日志记录各阶段开始/结束单调时间戳 |
| 端到端耗时（确认 → 可重启） | 同一时钟，记录用户确认时间、首次写入、执行器 `done`、可重启时间；报告 p50/p95 与失败样本 |
| 来源校验耗时 | 分别测 GUI 来源校验、执行器 preflight、写前复核三次镜像摘要读取时间 |
| SquashFS 展开吞吐 | 记录 `unsquashfs` 开始/结束时间、CPU、目标盘 I/O；基准值可对照 1.65 GiB 压缩 / 3.42 GiB 展开 |
| 内存与 CPU | 采样 `mote-installer`、`mote-installer-exec` 的 PSS 峰值与 CPU 时间（按 `performance-budget.md` §2.3 口径） |
| 安装后首次冷启动 | 拔 ISO 冷启动到 greetd/tuigreet 可用及登录后可操作时间 |
| 二次重启与更新 | 第二次重启稳定性；`pacman -Syu` 完整升级耗时、ESP/根空间变化、签名失败拒绝 |
| 失败注入 | 损坏源/错误签名/旧 schema/改来源/设备变化/热插拔/取消/W1–W5 中断；核查 `writable=false/true` 与 `vm-disk-guard verify` |

## 6. 本轮发现并修复的问题（与数据相关）

- Rust 包 `makepkg` 默认 LTO 给 C 依赖（`ring`）加 `-flto=auto` 导致链接缺符号 → Rust 包 `options=('!lto')`。
- `mote-session` 默认配置写入 `/etc/xdg/foot/foot.ini`、`/etc/xdg/fuzzel/fuzzel.ini` 与官方包文件冲突 → 改到 `/etc/skel/.config/` 与 `/usr/share/mote/config/`。
- 离线目标包清单新增 `mote-keyring`、`mote-screensaver` 等包，需要纳入本地仓库构建后再构建目标根。
- 顶栏缺图标原因：缺 `ttf-nerd-fonts-symbols`（CPU/内存字符图标）与安装器桌面项 ID 与窗口 `app_id` 不一致（`org.motelinux.Installer`）；已分别补包依赖、改名桌面项并加图标别名。
- 开发构建期间曾因在旧 mkarchiso 仍运行时清理 `dist/work` 导致 Live 根被部分删除、hook `execv` 失败；最终干净重跑通过。该操作问题已警示：构建失败后先确认进程退出，再清理工作目录。

## 7. 更新记录

- 2026-12-19：本轮 Arch VM 源码包构建、离线源、ISO 校验及 QEMU Live 抓帧完成；安装运行时性能仍为未测，等待一次性 VM 离线安装验收后补表。
