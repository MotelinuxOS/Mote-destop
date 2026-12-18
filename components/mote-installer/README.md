# Mote Installer · 图形安装向导与特权执行器

> 安装目标以 [ADR 0003：Live USB 默认离线部署](../../docs/decisions/0003-offline-install.md) 为准。默认从 Live 内的已验证离线镜像部署；在线 `pacstrap` 仅保留为显式高级模式。2026-12-18 已在 QEMU/UEFI 下通过 rescue 串口 `--plan` 完成一次离线安装、首次重启进入桌面与 `pacman -Syu` 冒烟（见 [滚动更新证据](../../docs/evidence/rolling-update/README.md)）；GUI 逐页点击安装、修复后的新镜像复测与 `live-check.sh`/`installed-system-check.sh` 仍待补。

Rust 2024 + CPUI 0.4.0（同一 cpui 提交 `ac063fe8`），遵循 Mote 新视觉规范（直角 radius = 0、细线边框与矩形网格，不使用圆角卡片/胶囊）。与 `../mote-style` 同目录构建；Live ISO 通过 `packages/mote-installer/PKGBUILD` 打包，目标系统不安装它。目标仍是保留原生 Arch 工具链与 `pacman -Syu`，普通用户不需要输入 Arch 命令。

## 二进制与预览

| 命令 | 作用 |
| --- | --- |
| `mote-installer` | Live 非特权图形向导（Linux）；`--preview` 强制示例数据，macOS 默认预览 |
| `mote-installer --probe` | 只读探测磁盘并输出 JSON（非 root 可运行） |
| `mote-installer --net-check` | 解析 `/etc/pacman.d/mirrorlist` 并 HTTPS HEAD 检查官方 Arch 镜像 |
| `mote-installer-exec --plan PLAN` | 需 root 的安装执行器；只接受方案路径，凭据从 stdin 管道读取 |
| `mote-installer-exec --check-plan PLAN` | 只重跑方案校验与只读探测，不写入；供验收/排错 |
| `mote-installer-exec --help` | 用法；不存在 `--password` 或 `--yes` |

构建与测试：

```sh
cd components/mote-installer
cargo test --locked
cargo run --locked -- --preview
bash ../../tests/installer/static.sh
```

## 只读探测与数据保护

不打开块设备写句柄，仅读取内核与 udev 接口：

- `/sys/block`、`/sys/block/<dev>/device/...`、`/sys/block/<dev>/size`、`/sys/block/<dev>/dev`、`/sys/block/<dev>/<part>/partition`；
- `/run/udev/data/b<major>:<minor>` 的 `ID_FS_TYPE`、`ID_FS_USAGE`、`ID_PART_TABLE_TYPE`、`ID_FS_UUID/LABEL`、`ID_SERIAL`、`ID_WWN`、`ID_BUS` 等；
- `/proc/self/mountinfo`（挂载）、`/proc/swaps`（交换）、`/proc/cmdline`（`archisosearchuuid`、`archisolabel`）、`/run/archiso/*` 挂载来源。

默认不选盘；以下任一情况都不可选，并在界面显示原因：

- 安装介质（Live USB/ISO 所在整盘或其分区，按 `/run/archiso/*` 挂载来源、`archisosearchuuid`、文件系统 UUID/标签识别）；
- 整盘或其分区已挂载，或正在作为交换空间；
- 已存在分区表或文件系统签名（包括分区表签名但无分区的盘）；
- 只读设备；无法读取设备号/容量/udev 信息（状态不明，fail-closed）；
- 容量小于 16 GiB；`loop`、`ram`、`zram`、`dm-*`、`md*`、`sr*`、`fd*` 不列为候选。

方案里保存稳定标识：`path`、`major:minor`、字节容量、型号、序列号（若有）和 WWN（若有）。进入核对页和开始安装前都会重新探测；任一标识、容量、挂载、分区/签名、UEFI/架构或方案内容变化都会撤销选择/确认。

## 界面与复杂逻辑

借鉴现有安装器的公开页面结构（[Ubuntu Desktop Provision README](https://github.com/canonical/ubuntu-desktop-provision) 的 bootstrap 页面顺序：locale、keyboard、network、source-selection、storage、identity、confirm、done、error；[ArchWiki 安装指南](https://wiki.archlinux.org/title/Installation_guide) 的分区/格式化/引导步骤），安装向导采用：

- 左栏带图标的步骤导航（当前步骤强调块、已完成勾选）、步骤计数与每步说明；
- 统一 `blocker()` 校验：网络/镜像、磁盘加载与有效性、用户名/主机名/密码一致性、核对确认；页脚直接显示不能继续的原因；
- 核对方案页每行提供“修改”跳回并撤销确认；磁盘步骤与核对页显示 GPT/ESP/ext4 布局预览；
- 安装页显示真实执行器阶段列表（完成/当前/待处理）、进度条、不可安全取消与恢复边界提示；
- 待验证 Catalog 软件禁用、磁盘热插拔/刷新变化撤销选择与确认、执行器写盘前再次复核。

## 离线来源绑定与零写入事务

离线目标路径先做只读校验，任何一步失败都在写入器调用前拒绝：

- `scripts/build-offline-source.sh` 用 `images/archiso/mote/target-packages.x86_64` 构建干净目标根（`pacstrap`，保留本地 pacman 数据库，清除构建机标识与 Live 专用路径）、生成 `root.squashfs`（zstd）与 `manifest.json`，并用 `MOTE_SIGN_KEY` 签名；`build-iso.sh` 把 `root.squashfs`、清单、签名暂存到 Live `/opt/mote/source/`，把公钥 keyring 暂存到 `/usr/share/mote/offline-keyring.gpg`。开发模式 `MOTE_UNSIGNED_DEV=1` 使用内嵌临时开发密钥并写 `DEV_UNSIGNED` 标记，绝不用于发布。
- `source.rs` 定义版本化 `manifest.json`（格式版本 1，记录版本、架构、镜像文件名与 SHA-256、文件大小、展开大小、文件数、内核、包版本表与本地可选包）与 `manifest.json.sig` 分离签名；`SourceBinding` 只携带摘要与只读元数据，不含任意路径或命令。生产签名校验使用 `gpgv --keyring /usr/share/mote/offline-keyring.gpg`。
- 校验顺序：清单文件类型/大小/摘要 → 清单格式与字段白名单（拒绝重复包、非法版本/架构/文件名/摘要）→ 与方案绑定逐项比对 → 签名验证回调（生产接入可信公钥/`gpgv`）→ 镜像文件类型/大小/流式 SHA-256 → 容量估算（展开量 + 10% 文件系统开销 + 512 MiB ESP + 2 GiB 更新余量）。
- `transaction.rs` 定义 `InstallWriter`；`prepare()` 只有在方案 schema/后端校验、设备重核对（路径、设备号、容量、型号、序列号/WWN、挂载/可用性）、来源验证与容量检查全部通过后才返回；`execute()` 再消费一次性 `SessionLog`（`0600` 追加、拒绝同一 `session_id` 重放）后才调用 `begin`/`finish`。测试用伪设备与计数伪写入器证明：损坏镜像、签名失败、旧 schema、未知字段/后端、改来源、设备标识变化、磁盘挂载/容量不足、重放确认时 `begin` 调用数均为 0。
- 执行器 `preflight` 对 `offline` 方案验证磁盘、来源签名/摘要/容量与所选软件是否都在离线清单中；`GO` 之后、第一次 `sgdisk` 之前再次核对磁盘与来源，不符合时以 `writable:false` 拒绝，绝不静默回退到在线 `pacstrap`。离线写入走 `unsquashfs -f -d /mnt`，把镜像内核暂存并复制到 ESP 后再做 fstab、配置、账户、locale、机器身份（每次安装生成新 `/etc/machine-id`，清除 random-seed）、mkinitcpio、systemd-boot 与收尾；在线高级模式保留原 `pacstrap` 路径。
- GUI 步骤 1 为“安装来源”：默认异步校验 `/opt/mote/source` 的清单、签名与镜像摘要并显示版本/大小；失败时说明原因，只有用户显式点击“改用在线高级模式”才切到网络检查。软件页对离线镜像未内置的条目标“需在线”并禁止新勾选；跨来源保留的无效选择会由 `blocker()` 与执行器共同拒绝。

## 网络与 Arch 镜像

- 解析 `/etc/pacman.d/mirrorlist` 中未注释的 `Server = http(s)://...`，替换 `$repo=core`、`$arch=x86_64`，最多依次检查前 4 个镜像；
- 用 `ureq`（rustls + webpki-roots）发 `HEAD /core/os/x86_64/core.db`，连接 3 s、读取 5 s、总 8 s；区分“网络不可达”（transport 错误）与“镜像返回 HTTP 错误”；
- 安装执行器在写盘前再次检查镜像并执行 `pacman -Sy` 与 `pacman -Sp` 解析安装包；解析失败或无网络都在写盘前拒绝。

## 不可变方案与特权执行器

`InstallPlan`（方案版本 3，严格拒绝未知字段）为 JSON，绑定 `backend`（`offline` 为默认，`online` 为显式高级模式）、一次性 `session_id`、`source`（离线来源绑定：清单摘要、格式版本、镜像版本/架构、镜像文件名/摘要/大小与展开大小）、设备标识、配置（语言、时区、键盘、主机名、用户名、来自共享 [mote-catalog](../../../mote-catalog/README.md) 的应用 ID 列表）与固定方案（UEFI / GPT / 512 MiB ESP / ext4 / systemd-boot）。`software` 在 GUI、方案校验与执行器三处都通过 `Catalog` 解析；拒绝未知/重复/`pending` ID、路径穿越、非法用户名/主机名、非法设备路径/设备号、过小容量与未知枚举值。安装时可在“软件选择”步骤搜索、按分类过滤并自由勾选软件；默认推荐 foot 与 thunar，待验证条目（如 vykar）禁用。

- GUI 在 `0700` 临时目录中以 `O_EXCL` 写 `0600` 方案文件；执行器用 `O_NOFOLLOW` 打开、校验普通文件/大小/权限位，若设置 `PKEXEC_UID` 还校验文件所有者，防止符号链接/权限放宽/跨用户替换。
- **密码通道**：GUI 通过子进程 stdin 管道发送一行密码；执行器只从 stdin 读取（不进 argv、环境变量、方案文件、日志或错误输出），经 `chpasswd` 的 stdin 写入目标；内存缓冲用后清零。写盘前的 `GO`/`CANCEL` 行也走同一 stdin 管道；GUI 退出关闭管道即等价于写入前取消。
- 流程：`pkexec /usr/bin/mote-installer-exec --plan <0600 文件>`（Live 通过只存在于 ISO 的 polkit 规则授权本地 `mote` 用户）→ 校验方案 → 只读重探测 → UEFI/x86_64/工具/CPU 微码/Vulkan/软件源检查 → 输出 `verified` → 等待 `GO` → 写入。
- 写入阶段：`sgdisk --clear` 创建 512 MiB ESP 与 ext4 根分区 → `mkfs.fat`/`mkfs.ext4` → 挂载 `/mnt` 与 `/mnt/boot` → `pacstrap -K`（包含 `Catalog` 解析出的 `source/package` 目标）→ `genfstab -U` → 写目标配置（locale、keymap、时区、hostname/hosts、仅官方的 `pacman.conf`（存在 `/usr/share/mote/repo.conf` 时严格校验后追加 `[mote]`）、有效 Arch `mirrorlist`、核对 `/usr/lib/os-release` 归属并把 `/etc/os-release` 链接到 `../usr/share/mote/os-release`、`/etc/greetd/config.toml`、sudoers wheel）→ 若目标带 `[mote]` 配置，把 Live 的 `/usr/share/mote/mote-keyring.asc` 写入目标 `/usr/share/mote/` → 在目标 chroot 初始化并填充 pacman keyring（`pacman-key --init`、`--populate archlinux`，导入并本地签名 Mote 公钥）→ `useradd`、锁定 root、`chpasswd` 设用户密码、`visudo` 校验 → `locale-gen` → 确保 `mkinitcpio.conf` 的 `HOOKS` 包含 `microcode` 后 `mkinitcpio -P` → `bootctl --esp-path=/mnt/boot install` → 写 `loader.conf`（timeout 3、默认 `mote-linux.conf`、`editor no`）、主启动项与 fallback 恢复项 → 在 Live 侧用 `systemctl --root=/mnt enable greetd systemd-networkd systemd-resolved systemd-timesyncd`（避免 rescue 引导里的 `systemd.mask=greetd.service` 经 `/run` 泄漏）→ 卸载并同步。
- 失败不自动重试分区：写入一旦开始，错误事件带 `"writable":true` 与恢复边界说明（磁盘可能已被部分修改；可重启后用救援入口或重新安装到其他盘）。写入前错误 `writable:false`，可返回核对重试。
- 所有权竞争：`/etc/systemd/system` 落 `display-manager.service -> greetd.service`、`default.target -> graphical.target`；目标系统 `pacman.conf` 默认仅 `core`/`extra`，存在 `/usr/share/mote/repo.conf` 时追加通过白名单校验的 `[mote]` 段（仅 http(s)，禁止 `file://`）；mirrorlist 无有效 `Server` 时从 Live 复制已启用的官方镜像列表。

## Live ISO 集成（仅 airootfs/本地包）

- `packages/mote-installer` 是 live-only 包（`packages.x86_64` 显式列出；`mote-desktop` 不依赖），包含 `/usr/bin/mote-installer` 与 `/usr/bin/mote-installer-exec`。
- 正常引导：`default.target=graphical.target`、`display-manager.service=greetd.service`；`/etc/greetd/config.toml` 通过构建期 pacman hook 从 `/usr/local/share/mote-live/greetd.toml` 安装，`initial_session` 以无特权用户 `mote` 启动 `/usr/local/bin/mote-live-session`（labwc + 桌面会话脚本 + 安装器窗口），`getty@tty1`/`serial-getty@ttyS0` 自动登录均限定 `ConditionKernelCommandLine=mote.rescue`。
- 会话包装脚本 `mote-session`/`mote-live-session` 设置 `XDG_CURRENT_DESKTOP=labwc`，并在缺失时从 `/run/user/<uid>/bus` 补齐 `DBUS_SESSION_BUS_ADDRESS`；启动脚本把 `WAYLAND_DISPLAY`、桌面名、会话类型与 DBus 地址导入 systemd --user 和 D-Bus 激活环境。
- 救援引导项：`mote.rescue systemd.mask=greetd.service systemd.unit=multi-user.target`，允许 root 控制台；正常项不含救援参数。
- 仅 Live 的 polkit action/rule：`org.motelinux.installer.execute` 绑定 `/usr/bin/mote-installer-exec`，只允许本地 `mote` 用户；目标系统不包含这些文件。
- 仅 Live 的 pacman hooks（`remove from airootfs!` + `zzzz99-remove-custom-hooks.hook` 自清理）：创建 uid 1000 的 live 用户 `mote`、写入启用的官方 Arch mirrorlist、写入 Live greetd 配置。`zzzz99` 在构建后删除所有带标记的构建钩子。
- 已移除旧的 `airootfs/usr/local/bin/mote-install`（其 `--password` 传递方式违反 ADR 0002）。

## 已核实事实与验证边界

已对照官方来源核实（2026-12-18）：

- ArchWiki `Microcode`：现代 mkinitcpio 将微码打包进单个 initramfs；`microcode` hook 需在 `HOOKS` 中（`autodetect` 前才含全部微码）。执行器因此先确保 `HOOKS` 含 `microcode`，启动项只引用 `/initramfs-linux.img` 与 `/initramfs-linux-fallback.img`。
- ArchWiki `Systemd-boot`：`bootctl` 安装到 ESP；`loader.conf` 支持 `default`/`timeout`/`editor no`；`arch-chroot` 非 systemd 模式下 `bootctl` 不写 UEFI 变量，因此执行器在 Live 根命名空间直接对已挂载 `/mnt/boot` 执行 `bootctl --esp-path=/mnt/boot install`。
- ArchWiki `Greetd`：`[initial_session]` 支持自动登录指定用户和命令；`[default_session]` 用 `tuigreet --cmd ...`；Arch 包 `greetd` 提供 `greetd.service`、`/etc/pam.d/greetd`、默认 `config.toml`（备份文件）。
- 官方 `pacman-mirrorlist` 包（`pacman-mirrorlist-20260610-1-any`）默认 `/etc/pacman.d/mirrorlist` 中所有 `Server` 都被注释；因此 Live 必须写入启用的官方镜像列表，并复制到目标系统。所用镜像 URL 取自该官方包 `Worldwide` 段。
- 官方 `polkit` 包提供 `/usr/bin/pkexec` 与 `/etc/polkit-1/rules.d/`；`polkit` action 可用 `org.freedesktop.policykit.exec.path` 绑定 pkexec 程序路径。
- 官方 `rust` 包（extra，`1:1.100.1-2`）`provides=('cargo')`；CI 需显式安装 `rust` 与 `git`。

**本地与 VM 已运行**：`cargo test --locked --lib --bins` 通过（含新增 key fingerprint 解析单测）；`tests/installer/static.sh` 通过；在 QEMU/UEFI 下以 rescue 串口 `--plan` 完成了一次离线安装、首次重启进入桌面，并实测 `pacman -Syu` 同步仓库/升级官方包及从 Pages 下载验签重装 Mote 包（详见证据；测试镜像早于本轮 keyring/systemctl 修复，手工补步骤后通过）。

**未运行（需新镜像/交互式 VM 验收）**：修复后的新 ISO 尚未重建与复测；未走 GUI 逐页点击安装；`live-check.sh`/`installed-system-check.sh` 尚未在新镜像中执行；无网/无盘/多盘/热拔插/授权失败场景、中文输入与低分辨率验证未覆盖；尚未演示 `[mote]` 更高 `pkgrel` 的版本号升级。相关脚本与检查清单见 `tests/installer/`，通过前不应宣称完整虚拟机验收通过。

## 验收脚本

- `tests/installer/static.sh`：无 Arch 主机的静态与安全约束检查。
- `tests/installer/live-check.sh`：在 Live 救援 root 控制台执行；以非特权 `mote` 用户运行只读探测、断言安装介质/已挂载/分区/签名盘不可选、验证非 root 执行器拒绝。
- `tests/installer/installed-system-check.sh`：在已安装系统 root 终端执行；检查 systemd-boot、图形登录、官方仓库/镜像列表、微码与无 Live 残留。
- `tests/installer/vm-acceptance.sh`：一次性 QEMU（UEFI OVMF + qcow2 + VNC 127.0.0.1）启动 ISO、等待 `greetd.service`、抓取并检测非空图形帧；`--mode all` 在 VNC 完成图形安装后重启磁盘验证已安装图形登录；证据写入 state 目录。

已知限制：首版单用户/单盘/UEFI x86_64/ext4，不支持双启动、加密、swap；离线镜像构建/校验/部署路径已接入，并在 QEMU/UEFI 下完成一次 `--plan` 离线安装、首次重启与 `pacman -Syu` 实测（修复前的镜像；手工补做 keyring/systemctl 步骤，详见证据）；GUI 逐页交互安装、修复后新镜像的完整回归、损坏源/错误签名/中断/拔盘冷启场景仍待按 `tests/installer/README.md` 的 guard 流程验证；离线镜像仅内置固定目标包集合（额外 Catalog 软件如 kitty/restic 当前标记“需在线”）；`source = "mote"` 的 Catalog 条目依赖 Live 本地 `[mote]` 仓库实际提供对应包（当前 vykar 仍为 pending）；不处理 Secure Boot 签名。

## 授权范围

本组件新开发的 Mote 原创部分遵循仓库根 [Mote 自研内容许可 1.0](../../MOTE-LICENSE.txt)；`packages/mote-installer` 打包时把许可全文安装到 `/usr/share/licenses/mote-installer/MOTE-LICENSE.txt`。旧版、第三方组件（如 CPUI）与另有许可标注的代码保留各自许可。
