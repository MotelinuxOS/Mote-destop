# 离线安装回归与阶段耗时实测（2026-12-19）

> 范围：一次性 UEFI QEMU VM（TCG），用于功能回归与相对耗时拆分；不是真机/正式性能成绩。
> 本次发现并修复了一个真实安装缺陷：Arch 当前 `linux.preset` 默认只包含 `PRESETS=('default')`，`mkinitcpio -P` 不再生成 `initramfs-linux-fallback.img`，而安装器既校验 fallback 镜像又写入 fallback 恢复启动项。修复在 `boot::mkinitcpio_fallback_preset()` 中启用 `default`/`fallback` 与其镜像/选项，并接入 `exec.rs` 的 initramfs 阶段。

## 1. 修复前：CI ISO 9b378af 真实 VM 复现

- ISO：CI `iso` run 20，提交 `9b378af`，SHA-256 `88cbffcbe31dc409f9d84de21bf8a2e51751887e964657d793bccaee5c82f999`
- 离线源：manifest SHA-256 `187b0206907eac58839d255e1e7ddb02f2321611a57cb8df4e39288065a95416`；镜像 1,743,720,448 B，展开 3,674,263,360 B；image SHA `3b87ae961299ab8ac31fefedf2f24ecabe16f6bd4e57109a4a125e3158dbb9f4`
- QEMU：macOS arm64、QEMU x86_64 TCG、OVMF UEFI、2048 MiB、2 vCPU、全新 32 GiB qcow2、`--no-network`、VNC 仅本机
- 安装方式：Live rescue 引导的串口 root 控制台，`mote-installer-exec --plan`（计划 `backend=offline`，软件 `foot`、`thunar`）
- 结果：阶段走到 `initramfs` 时失败，`{"event":"failed","stage":"initramfs","message":"mkinitcpio 未生成 /boot/initramfs-linux-fallback.img","writable":true}`；EXEC 退出码 1。事件耗时见 [ci-9b378af-failed-events.tsv](ci-9b378af-failed-events.tsv)。
- 根因证据：从离线根 SquashFS 读取 `/etc/mkinitcpio.d/linux.preset`，内容为 `PRESETS=('default')`，`#PRESETS=('default' 'fallback')` 与 fallback 路径/选项均被注释。

## 2. 修复后：本地重建 ISO 的真实离线安装 + 冷启动

### 2.1 测试对象

- 源码：提交 `8b23900` 工作树 + fallback preset 修复（后在提交 `93954db` 中记录；本地构建验证时修复内容与其一致）
- 构建：Arch VM 内 `MOTE_ONLY_PACKAGES="mote-installer mote-cursors" scripts/build-packages.sh` 重建 `mote-installer`（7,497,748 B；release 编译 35m 30s TCG）与 `mote-cursors`；`MOTE_UNSIGNED_DEV=1 MOTE_REUSE_OFFLINE_SOURCE=1 SOURCE_DATE_EPOCH=1797570000 scripts/build-iso.sh` 重建 ISO（约 16m TCG）。
- ISO：`mote-2026.12.18-x86_64.iso`，大小 4,043,681,792 B，SHA-256 `abebea5582dcf7e9e408f37d4bb0d0c320c60a798073f64d99e34d37bf5fb466`；`scripts/verify-iso.sh --iso ... --offline-source dist/offline-source` 通过（开发密钥 WARNING）。
- 离线源：manifest SHA-256 `3280e2d927c482ebae92f3c4bf93fc3b792c62597de5a7c7b9f3f8e4e55c21a8`；image SHA `b15ae4f4ad25e3f382a3d0d2dcd5344b1cb712db7b7bedfae38c8a6dcedc5056`；image 1,770,561,536 B，展开 3,667,952,623 B；100,766 文件；506 包（旧目标根复用，未重建离线源；因此新目标包 `mote-cursors`/`mote-shell` 未进入该旧根）。
- QEMU：macOS arm64、QEMU x86_64 TCG、OVMF UEFI、2048 MiB、2 vCPU、全新 32 GiB qcow2、`--no-network`、`--fresh-ovmf`。rescue 串口 `--plan` 安装，用户名 `mote`，主机名 `mote-test`，`zh_CN.UTF-8`，`Asia/Shanghai`。

### 2.2 结果

- 安装事件完整到 `done`，退出码 0；从 `verified` 起算总耗时 **305.894 s**。
- 冷启动（仅磁盘、不挂 ISO、新 UEFI vars）：systemd-boot 菜单显示 `Mote Linux` 与 `Mote Linux (fallback)`；默认入口启动到 `tuigreet` 登录界面的用户名提示；输入 `mote` / 测试密码后进入 Mote 桌面（Mote Grid 壁纸、顶部栏、通知正常）。截图：
  - [installed-login.png](installed-login.png)
  - [installed-desktop.png](installed-desktop.png)
- 原始事件与输出：
  - [install-events.tsv](install-events.tsv)
  - [install-output.txt](install-output.txt)
  - [manifest-binding.json](manifest-binding.json)

### 2.3 阶段耗时（单次 QEMU TCG 样本）

事件时间戳是驱动从串口接收到事件的相对时间（秒）；相邻差值近似阶段耗时（含事件传输延迟，毫秒级）。

| 阶段/边界 | 时间点 (s) | 耗时 (s) | 说明 |
| --- | ---: | ---: | --- |
| preflight + verified | 25.934 | 25.934 | 密码/计划读取、磁盘探测、清单验签、镜像 SHA-256 校验（1.77 GB） |
| 写前复核 | 51.567 | 25.633 | 再次探测磁盘并重新校验来源镜像后才执行第一次 `sgdisk` |
| partition | 53.888 | 2.321 | GPT 分区与设备等待 |
| format | 54.095 | 0.207 | mkfs.fat + mkfs.ext4 |
| mount | 54.200 | 0.105 | 挂载目标根 |
| deploy | 92.149 | 37.949 | `unsquashfs` 展开 3.67 GB + 移动文件 + 复制 ESP；约 96.7 MB/s 展开速率（单次，仅参考） |
| fstab | 92.511 | 0.362 | `genfstab` 与写入 |
| configure | 137.673 | 45.162 | 配置、镜像列表、pacman keyring 初始化/填充/签名 |
| account | 138.741 | 1.068 | useradd/passwd/visudo/chpasswd |
| locale | 152.588 | 13.847 | locale-gen 与用户目录初始化 |
| initramfs | 304.771 | 152.183 | `mkinitcpio -P` 生成 default + fallback（修复后包含两个镜像） |
| bootloader | 305.094 | 0.323 | blkid + bootctl + loader/entries + systemctl --root enable |
| cleanup | 305.894 | 0.800 | syncfs + umount |
| **合计** | **305.894** | **305.894** | verified 至 done |

## 3. 与修复前的阶段对比（单样本，不同离线镜像尺寸，仅供定位瓶颈）

修复前（CI 9b378af，镜像 1.74 GB / 展开 3.67 GB）在前一阶段失败；修复后（本地重建 ISO，镜像 1.77 GB / 展开 3.67 GB）完成。可比阶段耗时（秒）：

| 阶段 | 修复前 CI 9b378af | 修复后本地 v3 | 备注 |
| --- | ---: | ---: | --- |
| preflight | 30.789 | 25.934 | 均包含镜像摘要校验；单样本波动明显 |
| 写前复核 | 29.937 | 25.633 | 与 preflight 重复读取同一镜像 |
| deploy | 37.719 | 37.949 | 几乎一致 |
| configure | 57.394 | 45.162 | 差异来源未细分 |
| locale | 16.742 | 13.847 | 单样本 |
| initramfs | 36.128（只生成 default，随后失败） | 152.183（生成 default+fallback） | 修复成本：额外生成一个恢复 initramfs |

## 4. 观察与限制

- 安装前已存在提交 `9b378af` 的“减少 Live 离线安装 USB 写开销”改动（去掉逐文件 `sync_all`、结尾 `syncfs`、noatime 挂载、`unsquashfs -quiet`、清理暂存 initramfs、GitHub ISO 构建时 squashfs `-b 1M`），但尚无该提交前后的 A/B 性能数据；本次只取得修复后单次样本。
- 单次 QEMU TCG 样本不能用于正式预算或真机结论；没有 p50/p95、没有 10/20 次重复；QEMU 无 USB/真盘开销；没有测内存/PSS、CPU 峰值或安装后冷启动时长。
- 观察到的优化候选（需先做多轮测量再改）：来源摘要校验在 preflight 与写前复核共花约 51–61 s（安全要求不应简单跳过）；`mkinitcpio -P` 生成 default+fallback 在 TCG 下约 152 s；`configure` 约 45–57 s 尚未拆分到具体命令；这些占比较大，但当前仍属 TCG/单样本，不应直接外推真机。
- 还未在此新 ISO 上执行 `installed-system-check.sh`、完整 `pacman -Syu`（旧 `rolling-update-v2/README.md` 在更早 CI ISO 上已走通安装/启动/更新）、无网/损坏源/中断等故障注入。
- 本次复用的离线源为旧目标根，缺少 `mote-cursors`/`mote-shell` 等当前 `target-packages.x86_64` 新增包；因此不能作为当前完整目标包集合的发布验收。
