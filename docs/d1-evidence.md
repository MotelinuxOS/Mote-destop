# D1 实施证据（进行中）

更新：2026-12-18。环境：macOS arm64 开发机 + QEMU 11.1.4（TCG）里的 Arch Linux 构建/测试 VM；**不是目标真机，不含性能结论**。当前仓库的图形安装器（ADR 0002）为并行开发，本页区分“已实测”与“未测”。

## 1. 构建环境

- 构建 VM：Arch 官方 cloudimg（`Arch-Linux-x86_64-cloudimg.qcow2`，543 MiB），QEMU TCG + cloud-init 注入 SSH；内核启动后 `pacman -Syu` 至 `7.3.9-arch1-1`。
- 关键工具（`pacman -Q` 实测）：`archiso 92-1`、`mkinitcpio 42.2-1`、`squashfs-tools 4.7.5-1`、`rust 1:1.100.1-2`、`git`、`base-devel`、`libisoburn`、`mtools`、`dosfstools`、`e2fsprogs`、`gnupg`、`librsvg`、`hicolor-icon-theme`、`fastfetch`、`namcap`。
- 测试 VM（live 引导）：QEMU 11.1.4 + OVMF（`edk2-x86_64-code.fd` + `edk2-i386-vars.fd`），UEFI q35，3072 MiB / 4 vCPU，VNC 仅 127.0.0.1，一次性 qcow2。

## 2. 已完成并实测（第一版 D1 原型）

第一版原型在并发图形安装器（ADR 0002）落地前构建；产物与证据保存在临时目录（未提交二进制）：

| 项目 | 结果 |
| --- | --- |
| Mote 包构建 | `mote-branding-0.1.0-1-any.pkg.tar.zst`、`mote-session-0.1.0-1-any.pkg.tar.zst`、`mote-desktop-0.1.0-1-any.pkg.tar.zst` 在 Arch VM 内由 `scripts/build-packages.sh` + `repo-add` 生成；`mote.db` 可被 pacman 读取 |
| ISO 构建 | `mkarchiso -v -w <磁盘工作目录> -o dist images/archiso/mote` 成功；产物 `mote-2026.12.18-x86_64.iso`，约 1.8 GiB；`sha256=469ef0c47fb1c4257bdacdf6a70c208679f1e594c21bf45e7696e7bd7d232155`（原型 ISO，不用于发布） |
| ISO 静态校验 | `scripts/verify-iso.sh <iso> --build-epoch 1797570000` 通过：成员（`arch/pkglist.x86_64.txt`、`arch/version`、`vmlinuz-linux`、`initramfs-linux.img`、`EFI/BOOT/BOOTx64.EFI`）、必需包（`base`、`linux`、`mkinitcpio`、`mkinitcpio-archiso`、`arch-install-scripts`、`sudo`、`fastfetch`、`mote-branding`、`mote-session`、`mote-desktop`）与卷标/版本检查通过 |
| UEFI 引导 | OVMF 启动 systemd-boot 菜单 → `linux 7.3.9` → archiso initramfs → live root shell（串口 `ttyS0` 自动登录 + tty1 自动登录）；截图与串口日志在测试 state 目录（临时） |
| Live 环境 | `pacman -Q` 确认 `mote-session`、`mote-desktop`、`mote-branding`、`labwc 0.20.3-2`、`ironbar 0.19.1-2` 已安装；`/opt/mote/repo/x86_64` 本地 `[mote]` 仓库存在；`systemd-networkd`/`systemd-resolved` active，`enp0s2` 获得 `10.0.2.15/24`，`ping mirrors.ustc.edu.cn` 成功（`NET_OK`） |
| 原型安装器 | `mote-install --help` 正常；`pacstrap -K` 安装 370 个包（含 Mote 包）成功，`mkinitcpio -P` 成功；随后在 post-install 的 `ln -sf ../run/systemd/resolve/stub-resolv.conf /etc/resolv.conf` 因“same file”返回 1 中止（**未完成安装与重启验证**） |

### 已发现并修复的问题（第一版原型）

- `profiledef.sh` 的 `file_permissions` 指向不存在的 `/root/.gnupg`、`/etc/shadow` → mkarchiso 报错；改为仅列出实际存在的 live 路径。
- VM `/tmp` 为 tmpfs（2 GiB），`mkarchiso` 工作目录放在 `/tmp` 导致解压 2.4 GiB 安装树失败 → `scripts/build-iso.sh` 默认 `WORK_DIR=$ROOT/dist/work`（磁盘上）。
- VM 默认镜像（fastly）下载 945 MiB 超时 → 构建 VM mirrorlist 换 USTC/TUNA 后成功（不改变发行版只使用 Arch 官方镜像网络的决策；用户环境由官方 `pacman-mirrorlist`/`reflector` 选最快镜像）。
- ISO 内 UEFI 文件实际为 `EFI/BOOT/BOOTx64.EFI`（小写 x）→ 修正 `verify-iso.sh`。
- `qemu-test.sh`：QMP/串口 Unix socket 路径超过 104 字节 → 放到 `/tmp/mote-qemu-<cksum>`；macOS Homebrew OVMF 不接受 `-bios` → 改用 pflash code+vars；QMP `screendump` 响应读取与位置参数解析修复；新增 `--serial-socket` 便于无头交互。
- 原型 `mote-install` 的 `resolv.conf` 链接步骤已定位为 `rm -f` 后重建；**该脚本随后被并行图形安装器（ADR 0002，`components/mote-installer` + live `mote-live-session`）取代并从 airootfs 移除**，因此不再在旧脚本上继续验证。

## 3. 当前仓库（ADR 0002 图形安装器）状态

- 并行工作已加入 `components/mote-installer`（Rust 2024 + CPUI，`mote-installer` 图形向导 + `mote-installer-exec` 特权执行器）、`packages/mote-installer`、live 图形会话（`greetd` initial_session → `mote-live-session` → labwc + 安装器窗口）、构建期 pacman hooks 与 polkit 规则；旧 `airootfs/usr/local/bin/mote-install` 已移除。
- 本机 macOS 交叉编译验证（`x86_64-unknown-linux-gnu`，linker `x86_64-linux-gnu-gcc`）：
  `components/mote-installer` 的 `cargo build --release --locked --target x86_64-unknown-linux-gnu --bins` 成功（约 72 s，330 个 lock 包的依赖闭包）。
- Arch VM 内 `cargo build --release --locked --bins`（TCG）未完成：首次因 `/tmp` tmpfs 2 GiB 配额失败；恢复构建时因把中断过的 Cargo target 目录从 tmpfs 移到磁盘，链接阶段出现 `ring` 静态库参数丢失（`-lring_core_0_17_14_` 缺失）。在干净目录验证 `ring 0.17.14` 最小项目可正常编译链接（1m41s），确认不是工具链问题；已把 `scripts/build-packages.sh` 临时工作目录改到 `dist/build-work`，**原生源码构建尚未完成**。
- **当前仓库图形 Live 已验证（开发二进制包）**：在 Arch VM 里构建 `mote-branding`/`mote-session`/`mote-desktop` 配置包，并用本机交叉编译的当前源码 release 二进制（`mote-installer`、`mote-installer-exec`、`mote-software`，macOS `x86_64-unknown-linux-gnu`，1m25s/17s）制作临时开发二进制包放入本地 `[mote]` 仓库（**未修改仓库 PKGBUILD，非发布制品**）。用当前 profile 重新 `mkarchiso` 产出 `mote-2026.12.18-x86_64.iso`（1.9 GiB，`sha256=d4f8ec0b17b1ed207009b800c28693a056023167f530937f955edf6280d65989`，开发用），`verify-iso.sh --build-epoch 1797570000` 通过。
- **图形 Live 实测（QEMU UEFI + OVMF）**：ISO 启动 → UEFI systemd-boot → Linux 7.3.9 → graphical target → greetd initial_session → `mote-live-session` → labwc → Ironbar 顶栏（显示 Mote 安装程序、电量/日期）与 CPUI `mote-installer` 窗口（中文“地区与输入”页、直角网格风格）。截图证据：[evidence/d1-graphical-live.png](evidence/d1-graphical-live.png)。确认图形 Live 不再是 root shell 替代。
- **未验证**：`tests/installer/live-check.sh`、`installed-system-check.sh`、`vm-acceptance.sh`；安装后系统从磁盘重启、登录与桌面会话；真实源码构建的 `mote-installer`/`mote-software` Arch 包（TCG 太慢，需干净源构建）；性能 A/B/C 基线。
- **按 ADR 0003（已采纳，待实现）**：默认离线部署尚未实现——`components/mote-installer/src/main.rs` 仍有网络检查、`exec.rs` 仍调用 `pacstrap`；当前 ISO 是联网安装器，不能当作离线安装验收通过。`docs/system/README.md` 的下一张工单是离线来源/清单摘要/版本拒绝与伪设备零写入测试。

## 4. 复现命令（Arch 构建机/容器）

```bash
# 1) 构建 Mote 包（开发态未签名仓库；发布必须配置 MOTE_SIGN_KEY）
scripts/build-packages.sh
# 2) 构建 ISO（开发构建需显式允许未签名本地仓库）
MOTE_UNSIGNED_DEV=1 SOURCE_DATE_EPOCH=1797570000 scripts/build-iso.sh
# 3) 静态校验
scripts/verify-iso.sh dist/mote-*.iso --build-epoch 1797570000
# 4) QEMU UEFI 启动（需要 OVMF code+vars，例如 macOS: /opt/homebrew/share/qemu/edk2-*）
scripts/qemu-test.sh start --state-dir <dir> --iso dist/mote-*.iso --vnc-port 5911 --memory 3072 --cpus 4 --serial-socket
scripts/qemu-test.sh status --state-dir <dir>
scripts/qemu-test.sh capture --state-dir <dir> <dir>/screen.ppm
scripts/qemu-test.sh stop --state-dir <dir>
```

## 5. 未验证项 / 风险

- 当前图形 Live 使用开发用途的交叉编译二进制包；**真实 Arch 源码构建**（`mote-installer`/`mote-software`）尚未在 Arch VM 完成，也未跑 `tests/installer/live-check.sh`、`installed-system-check.sh`、`vm-acceptance.sh`。
- ADR 0003 默认离线部署未实现：当前安装器仍联网检查并调用 `pacstrap`；离线源/清单摘要/签名预检/零写入测试均未完成。
- 未验证安装后系统从磁盘 UEFI 重启进入图形登录（`tuigreet` 或自研登录）、桌面会话、Ironbar/终端/启动器/portal/音频/PipeWire；未验证拔盘冷启动。
- 未做 A/B/C 性能测量（冷启动、PSS、空闲 CPU、功耗）；当前仅有 QEMU/TCG 功能环境，不能作为性能结论。
- CI 工作流（`.github/workflows/packages.yml`、`iso.yml`）未在 GitHub 上实际运行；其中 `packages.yml` 依赖本仓库与同级 `mote-catalog` 的相对布局（`../mote-catalog`），单仓库 checkout 时可能失败，需要在 CI 中 checkout 对应仓库或调整路径。
- 当前开发机为 macOS，不能本地执行 Arch 目标测试；上述 Arch/VM 结果来自 QEMU TCG 模拟，耗时明显长于真机（Rust 编译约 25+ 分钟、ISO 压缩约 10 分钟）。

## 6. 后续进展（2026-12-18 晚）

- ADR 0003 离线链路已实现并有测试：`source.rs` 清单/摘要/绑定校验、`transaction.rs` 伪写入器零写入测试、plan v3（offline 默认/online 显式）、`scripts/build-offline-source.sh`（干净目标根 → SquashFS → GPG 签名清单）、`exec.rs` 使用 `unsquashfs` 离线部署与 gpgv 验签；`tests/installer/static.sh` 与 `cargo test --locked` 通过（43 库测试 + 5 GUI/状态测试）。
- 修复 Rust 打包问题：Arch makepkg 把 `-flto=auto` 注入 CFLAGS/LDFLAGS 导致 `ring` 链接缺符号；`mote-installer`/`mote-software` PKGBUILD 加 `options=('!lto')`；另修复 `mote-software` 暂存目录与 makepkg `$srcdir` 冲突（`$startdir/catalog/`）。
- 测试仓库：`MotelinuxOS/mote-desktop`（public）、`MotelinuxOS/mote-catalog`（public）；GitHub Actions `iso.yml` 仅构建 ISO 所需包（`MOTE_ONLY_PACKAGES`）并产出未签名开发 ISO artifact。最新运行见 GitHub Actions（本次记录时仍在构建中，结果未回填；未签名产物不用于发布）。
- 签名安全方案见 `docs/decisions/0006-release-signing.md`：开发用一次性测试密钥并标记 `DEV_UNSIGNED`；正式发布需离线保管的发布 GPG 私钥，通过受保护 Environment secret 注入发布 job，仓库/ISO 只含公钥。
- 仍需在一次性 UEFI VM 完成 ADR 0003 的离线安装/拔盘冷启动/无网/损坏源等验收；本机 QEMU TCG 可运行但较慢。
