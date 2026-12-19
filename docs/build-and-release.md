# 构建、安装、更新与恢复

> 安装目标以 [ADR 0003：Live USB 默认离线部署](decisions/0003-offline-install.md) 为准。强制联网仅属旧流程，离线后端已在 QEMU/UEFI 下完成一次最小链路实测（见 [滚动更新证据](evidence/rolling-update/README.md)）；修复后的新镜像完整验收仍待复测。

状态：D0 提案 · 2026-12-18。遵循 [ADR 0001](decisions/0001-arch-baseline.md)：官方 Arch 仓库与镜像、原生 pacman 滚动更新、官方 Archiso（不 fork）、GitHub Actions/Releases 等托管设施、不自建服务器/镜像站/全仓快照/独立系统更新渠道。

## 1. 工程目录设计（新）

只列 D1 起需要创建的目录；本轮 D0 只创建 `docs/` 文档，不提前建空目录。

```text
README.md                         现有，入口与规划索引（已更新）
docs/                             规划、决策记录、证据（本轮）
  decisions/0001-arch-baseline.md
  arch-package-manifest.md
  system-services.md
  performance-budget.md
  build-and-release.md
  distribution-architecture.md     总体架构与实施路线
components/flea/                  现有独立 Git 仓库（Flea 团队所有；外层不修改）
images/archiso/mote/              自定义 Archiso profile（不 fork archiso）
  profiledef.sh
  packages.x86_64                  live ISO 包清单
  pacman.conf                      live 构建用 pacman 配置
  airootfs/                        仅 live 环境的覆盖文件（systemd live 单元、installer 等）
  efiboot/                         systemd-boot 配置（loader.conf + entries）
branding/                         现有，Mote 品牌资源（图标、Fastfetch ASCII 默认配置、os-release）+ README
packages/<pkg>/                   Mote 自建包 PKGBUILD（现有 mote-branding；规划 mote-session、mote-desktop、mote-keyring …）
profiles/common/                   共享桌面默认配置源（labwc/ironbar/fuzzel/mako/portal 等，由 Mote 包安装到目标系统）
profiles/arch/                     包选择策略与参考清单（与 docs/arch-package-manifest.md 对齐）
scripts/                           现有 build-branding；规划 build-iso.sh、build-packages.sh、verify-iso.sh、qemu-test.sh 等
tests/{boot,desktop,upgrade}/      现有 tests/branding*；规划跨版本黑盒验收与故障注入场景
bench/                             固定负载、采样脚本、结果格式
.github/workflows/                 CI：packages.yml、iso.yml（及后续 release/update-check）
releases/                          发布说明、证据链接与撤回说明（由 Release/CI 生成）
```

约定：
- `components/flea/` 的改动与版本由 Flea 团队提交；外层仓库通过清单记录其提交与 PKGBUILD，不把工作树差异冒充上游提交。
- 镜像、大日志、包缓存等放 GitHub Actions 产物/Release 或制品存储，不进源码；签名私钥只在 GitHub Actions Secrets 或离线签名密钥介质中，不入库、不入 ISO。

## 2. Archiso 自定义 profile（`images/archiso/mote/`）

依据（已核实）：官方 `archiso` 包（参考 92-1）和 profile 文档 `README.profile.rst`。**不复制或修改 Archiso 源码**；在构建容器内安装官方 `archiso` 后直接调用 `mkarchiso`。

### 2.1 最小 profile 组成

| 文件/目录 | 作用 | 约束（官方文档已核实） |
| --- | --- | --- |
| `profiledef.sh` | 镜像名、卷标、发布者、版本、安装目录、build/boot mode、squashfs 选项、文件权限 | `install_dir` 最多 8 字符且仅 `[a-z0-9]`；首期 `buildmodes=('iso')`、`bootmodes=('uefi.systemd-boot')`、`arch="x86_64"`、`install_dir="arch"`、`airootfs_image_type="squashfs"`；`file_permissions` 显式设置 `/etc/shadow` 等权限 |
| `packages.x86_64` | live ISO 安装的软件包 | ISO 模式**必须**含 `mkinitcpio` 与 `mkinitcpio-archiso`；包名见 `arch-package-manifest.md` §4；不引入重型桌面 |
| `pacman.conf` | 构建与 live 环境使用 | 只配官方 `core`/`extra`（首期不含 `multilib`）、`Include = /etc/pacman.d/mirrorlist`；`SigLevel` 保持签名校验，不使用 `Never`；live 本地 `[mote]` 仓库（如有）必须签名或仅在测试 profile 用测试密钥并明确标记 |
| `airootfs/` | live 专属覆盖文件 | 只放 live 需要的东西；`file_permissions` 控制权限；构建期 pacman hook 必须自清理（见 §2.3） |
| `efiboot/` | systemd-boot 配置 | `loader/loader.conf` + `entries/*.conf`；模板标识（`%ARCHISO_LABEL%`、`%INSTALL_DIR%`、`%ARCH%`）只在 entry `.conf` 中被替换（官方文档说明 `loader.conf` 不替换） |
| `bootstrap_packages.x86_64` | 仅 `buildmodes` 含 `bootstrap` 时需要 | 首期只用 `iso`，可不建 |

首期不提供 BIOS/syslinux、不 fork `mkarchiso`；若以后需要 GRUB/Secure Boot，先形成单独决策（见 ADR 0001 待确认问题）。

### 2.2 构建命令与可重复性

在 Arch 构建容器（GitHub Actions 使用 Arch 官方镜像容器或 Linux runner 的 `container:`）内：

```bash
# 只使用 Arch 官方仓库
pacman -Syu --noconfirm --needed archiso git
export SOURCE_DATE_EPOCH=<固定 Unix 时间戳>
export TZ=UTC
mkarchiso -v -w /tmp/mote-archiso-work -o /path/to/out images/archiso/mote
```

- 构建前记录 `pacman -Q archiso mkinitcpio mkinitcpio-archiso` 与 Arch 镜像同步时间。
- 同一上游状态下在干净工作目录构建两次，比对：ISO 内 `arch/pkglist.x86_64.txt`、`arch/version`、文件列表与 `sha256sum`；差异必须解释。Arch 是滚动的，不承诺跨日期逐字节一致，只能称“可重复执行的干净构建”。
- 不把 `README` 或敏感信息打进 ISO；确认无私有密钥、无凭据、无开发机路径。
- 构建脚本静态校验：`bash -n profiledef.sh`、脚本语法检查、`shellcheck`（如可用）。

### 2.3 Live ISO 与安装后系统配置隔离（强制）

| 类别 | 只放 live（`airootfs/`） | 只放已安装系统（Mote 包/安装器） |
| --- | --- | --- |
| 登录与服务 | `getty@tty1` 自动登录（安装/救援用）drop-in；`pacman-init.service` + tmpfs 上 `/etc/pacman.d/gnupg`；`choose-mirror.service`（可选）；`journald` 易失存储 drop-in | `greetd.service` 启用与 `/etc/greetd/config.toml`；`systemd-networkd`/`resolved`/`timesyncd` 配置与 enable；用户创建与 `wheel`/`sudo` 组 |
| 配置来源 | live-only `mote-installer` 包（图形向导 + 特权执行器，见 [组件说明](../components/mote-installer/README.md)）、Live greetd/镜像列表/polkit 规则与 live-only 提示 | `/etc/xdg/labwc/`、`/etc/skel/` 默认配置、`mote-session`、`mote-desktop` 均由标准包安装；**不得**从 live 根目录拷贝用户/桌面点文件到目标系统 |
| 包仓库 | live 的 `/etc/pacman.conf` 可包含本地 `[mote]`（`file://`）；不写入目标系统 | 目标系统默认仅官方仓库；构建期 `MOTE_REPO_URL` 注入 `/usr/share/mote/repo.conf`，安装器写入 `[mote]`（默认 `Required DatabaseOptional`）并初始化目标 keyring、导入 ISO 携带的 `mote-keyring.asc` 本地签名；详见 [first-experience](system/first-experience.md) |
| 构建期钩子 | 构建用 pacman hook 在 `airootfs` 内自删除（参考 CatOS 的 `zzzz99-remove-custom-hooks-from-airootfs.hook` 思路，按 Mote 实际重写） | 不使用 live hook |

验证方法：`bsdtar -tf` 查 ISO 内不应出现的文件；VM 安装后检查目标系统 `/etc/pacman.conf`、`/etc/systemd/system`、`/home/<user>/.config` 不含 live-only 文件；`pacman -Q` 中 Mote 包与清单一致。

### 2.4 ISO 产物校验脚本（`scripts/verify-iso.sh`）

借鉴 CatOS `verify-test-iso.py` 的检查维度，重写为 Mote 自己的脚本：
1. 输出目录只有一个 ISO；
2. 检查 ISO 成员：`arch/pkglist.x86_64.txt`、`arch/version`、`%INSTALL_DIR%/boot/%ARCH%/vmlinuz-linux`、initramfs、`EFI/` 启动文件；
3. 解析 `arch/pkglist.x86_64.txt`，断言必需包存在（`base`、`linux`、`mkinitcpio`、`mkinitcpio-archiso`、`arch-install-scripts`、`mote-*` 等按 D1 清单）；
4. 校验版本/卷标与 `SOURCE_DATE_EPOCH` 一致（`xorriso -indev <iso> -pvd_info`）；
5. 校验未包含禁止文件（私钥、live 以外的用户数据、开发路径）；
6. 生成 `*.sha256`；启用签名后校验签名（不伪造、不跳过）。
7. 退出码非 0 时 CI 必须失败，不得发布。

## 3. Mote 自建包与静态仓库

### 3.1 PKGBUILD 规范

- 每个 `packages/<pkg>/PKGBUILD` 遵守 Arch package guidelines / `PKGBUILD(5)`：显式 `pkgname`/`pkgver`/`pkgrel`/`arch`/`source`/`sha256sums`/`depends`/`makedepends`/`package()`；不引入 AUR 依赖；已有 `packages/mote-branding` 与 `scripts/build-branding` 遵循该约定，保留并接入 CI；
- 源码用固定 tag/commit + 校验值或 VCS `pkgver()`；提交 `.SRCINFO`（`makepkg --printsrcinfo > .SRCINFO`）；
- 构建在干净 Arch 容器/clean chroot（`devtools` 的 `pkgctl build` 或容器内 `makepkg`）里执行，用 `namcap` 检查；
- 现有品牌包契约以 `branding/README.md` 为准：Live 与目标系统都显式安装 `mote-branding` 与 `fastfetch`；品牌包不接管 `/usr/lib/os-release`，仅提供 `/usr/share/mote/os-release`；Live profile 与安装器在确认 `/etc/os-release` 无包归属且无本地冲突（或仅为默认 `../usr/lib/os-release` 链接）后，才建立指向 `/usr/share/mote/os-release` 的相对链接，冲突即停止；
- 自研组件（`mote-session`、`mote-desktop`、`mote-keyring`、未来的 Mote UI 应用）都以标准 `.pkg.tar.zst` 产出；Flea 的 PKGBUILD 由其团队维护并遵守同一规范。

### 3.2 分发（不自建服务器）

- 阶段 1（首版）：Mote 自建包随 ISO 内的本地仓库一起构建/携带，安装器从本地仓库安装（或其依赖从官方仓库拉取）；不需要任何服务器。
- 阶段 2（D3 之后按需）：在 GitHub Pages（或 GitHub Releases 静态目录）托管**只含 Mote 自研包**的静态仓库，例如结构：

  ```text
  <repo-root>/x86_64/
    mote.db        （repo-add 生成的数据库；带签名）
    mote.files
    <pkgname>-<ver>-<rel>-x86_64.pkg.tar.zst
    <pkgname>-<ver>-<rel>-x86_64.pkg.tar.zst.sig
  ```

  目标系统 `pacman.conf` 增加：
  ```ini
  [mote]
  SigLevel = Required DatabaseOptional
  Server = https://<mote-owned-github-pages>/repo/x86_64
  ```
  该仓库**不包含**任何 Arch 官方包；Arch 基础包始终来自官方仓库。GitHub Pages 仅静态文件，无常驻后端，不需要自建服务器。
- 签名与供应链：
  - Mote 发布密钥（PGP/`gpg`）用于签包与 `repo.db`（`repo-add --sign` / `makepkg --sign` 按 D1 验证后的流程）；公钥通过 `mote-keyring` 包分发，并在安装时加入 pacman keyring；
  - 私钥只存 GitHub Actions Secrets（受保护环境/仅 tag 发布）或离线签名介质；仓库、镜像、PR 中不得出现；
  - 校验点：CI 验证包/DB 签名，用户在 `pacman-key --lsign-key`/`pacman-key --populate` 后由 pacman 强制校验（`SigLevel = Required...` 绝不使用 `Never`）；
  - `archlinux-keyring` 提供官方包签名信任链（由 `base` 依赖），随 `pacman -Syu` 更新；
  - 发布产物附 SHA256 与来源提交/构建日志；保留撤回/已知问题说明。
- 版本策略：Mote 包遵循 `pkgver`/`pkgrel`；ISO 用日期版本（`YYYY.MM.DD`，参考 Archiso releng `iso_version` 的 `%Y.%m.%d` 与 `SOURCE_DATE_EPOCH` 约定）。Mote 包滚动更新，需在 CI 中针对当前 Arch 官方仓库最新状态重建测试。
- 镜像分发（部分落地）：GitHub 保持主源，GitCode 作只读镜像（公开仓库已首次导入，自动 Pull 未开启，校验见 `scripts/mirror-verify.sh`）；源码、产物与 `[mote]` 仓库的镜像边界、校验和用户更新路径见 [ADR 0005](decisions/0005-gitcode-mirror.md) 与 [发行镜像与用户更新](release-mirror.md)。

## 4. 安装器、硬件适配与首次启动

首期推荐：**Mote 薄安装器**，拆成 `components/mote-installer` 的 CPUI 图形向导（非特权，只读探测 + 不可变方案 + 镜像检查）与独立特权执行器 `mote-installer-exec`（经 polkit 授权，重新核对设备/容量/挂载/软件源后执行，密码只走受保护 stdin 管道）；底层基于官方 `arch-install-scripts`（`pacstrap`、`genfstab`、`arch-chroot`，均已核实为 extra 32-1）。Live ISO 不再预装另一套 `archinstall`（Live 精简；在线高级模式仍由 Mote 薄安装器调用 `pacstrap`）。不采用 Calamares（避免引入其重型依赖与第三方配置包链；如未来需要图形安装器再立决策）。

### 4.1 安装流程（首期）

1. 检查 `/sys/firmware/efi`（只支持 UEFI x86_64）；提示联网（有线最简；Wi-Fi 用 `iwd` 交互或用户手动 `iwctl`）；核对 `pacman-key` 状态。
2. 磁盘：列出块设备；引导磁盘提示：GPT 分区方案：
   - ESP：FAT32，512 MiB（类型 EFI System），挂载 `/boot`（供 systemd-boot 与内核/initramfs）；
   - 根分区：剩余空间，默认 ext4（若维护者确认 btrfs 则切换，见 ADR 待确认问题）；
   - 可选 LUKS/LVM 只在明确要求时启用（`cryptsetup`/`lvm2` 在 live 内）；首期自动安装不默认加密；交换分区/文件首期不自动创建（低内存机器可手动；zram 待评估）。
3. 安装软件包：`pacstrap -K /mnt base linux linux-firmware mkinitcpio e2fsprogs dosfstools sudo <按 CPU 选 intel-ucode/amd-ucode> <Mote 自建包: mote-desktop mote-session ...>`；其中 Arch 基础包从官方镜像下载，Mote 包从 live 本地 `[mote]` 仓库（file://）安装。安装阶段联网是前提（首期不承诺全离线安装）。
4. 目标系统配置（`arch-chroot`）：
   - `genfstab -U /mnt >> /mnt/etc/fstab`；
   - 时区、`locale-gen`（en_US.UTF-8 + zh_CN.UTF-8 按需）、键盘布局；主机名；
   - `mkinitcpio -P`（或按 `mkinitcpio` preset 生成）；
   - systemd-boot：`bootctl --esp-path=/boot install`（或 `bootctl install` 在挂载 `/boot` 后，按 Arch Wiki 校验）；写 `loader/loader.conf` 与 `loader/entries/mote-linux.conf`（`linux /vmlinuz-linux`、`initrd /initramfs-linux.img`、`options root=UUID=<root-uuid> rw`，具体 root 参数由 `fstab`/`blkid` 确定）；
   - 创建用户并加入 `wheel`，设置 sudo 权限（`/etc/sudoers.d/10-wheel`，`visudo` 校验）；
   - 启用最小服务：`systemctl enable greetd systemd-networkd systemd-resolved systemd-timesyncd`（与 `system-services.md` 一致）；用户级启用/首登配置由 `mote-session` 包提供并验证；
   - 部署硬件适配（见 4.2）；清理安装日志/临时文件；卸载并重启提示。
5. 首次启动：应进入 greetd/tuigreet → 选择 Mote 会话 → Labwc；验证无 live-only 文件泄露（§2.3）。

### 4.2 硬件适配策略（检测→官方包）

- **CPU 微码**：读 `/proc/cpuinfo` 厂商 → 选择 `intel-ucode`（extra）或 `amd-ucode`（core），并配置 systemd-boot/initramfs microcode 加载（按 `mkinitcpio` 与 Arch Wiki 的微码加载方式，D1 验证）。
- **GPU/Vulkan**：用 `/sys/class/drm` / `lspci`（`pciutils` 已在 `base` 依赖中）识别：
  - Intel → `vulkan-intel`；AMD → `vulkan-radeon`；无匹配或虚拟机 → `vulkan-swrast`（软件回退）；OpenGL/EGL 用 `mesa`（已装）；
  - Intel 媒体解码可选 `intel-media-driver`；NVIDIA 专有驱动首期不进基线（需单独授权/决策，不擅自引入）。
- **固件**：默认安装 `linux-firmware` 元包覆盖常见 Wi-Fi/GPU/音频；不为了减小磁盘而删固件，除非有测量证据并由维护者批准。
- **Wi-Fi**：安装器检测到无线网卡时可选安装 `iwd`；有线不需要额外包。
- **虚拟化**：仅在检测到虚拟机时可选安装 guest 工具（如 `qemu-guest-agent`、`virtualbox-guest-utils` 等，按需确认官方包名后加入可选清单），不默认装入物理机。
- **显示器/多屏**：首期使用 Labwc 默认配置；多屏策略、缩放、HDR 待 D4 实测决定，不从现在假设配置参数。

## 5. ISO 自动化构建与虚拟机测试

### 5.1 GitHub Actions（优先使用托管设施）

- `.github/workflows/packages.yml`：
  - 触发：`push`/`pull_request`/`workflow_dispatch`/tag；
  - 运行在 Arch 官方容器中，安装 `base-devel`、`devtools`、`namcap` 等构建工具；
  - 构建 `packages/*`（含 `.SRCINFO` 校验、`makepkg`/`pkgctl build`、`namcap`；`mote-branding` 用现有 `scripts/build-branding` 或等价 Arch 容器命令），产物签名（发布 job 才用签名密钥），上传 artifact；不发布未签名包。
- `.github/workflows/iso.yml`：
  - 依赖包构建产物或同一 run 内构建 Mote 包 → 组装本地 `[mote]` 仓库到 profile；
  - Arch 容器内 `pacman -Syu --noconfirm --needed archiso` → `SOURCE_DATE_EPOCH` 固定 → `mkarchiso -v -w ... -o out images/archiso/mote`；
  - 运行 `scripts/verify-iso.sh`（必须通过）；
  - 上传 ISO、SHA256、`arch/pkglist.x86_64.txt`、构建日志为 artifact；
  - `workflow_dispatch` 手动构建；tag 时才创建 GitHub Release 并附产物；不自动推送镜像站（无自建镜像）。
- `.github/workflows/update-check.yml`：每日定时（及手动触发）在 Arch 容器刷新官方仓库后运行 `scripts/check-dependencies.sh`（校验 live/target 包清单、各 PKGBUILD 的 `depends`/`makedepends` 与 catalog 中 `core`/`extra` 包在当前 Arch 仓库可解析），并做一次无签名全量 `scripts/build-packages.sh` 构建冒烟；失败时自动创建或更新 `[update-check]` issue。完整 VM 安装/升级冒烟仍需支持 KVM 的环境（后续）。结果写 artifact/Issue；**不自动发布系统更新**（Arch 更新由用户 `pacman -Syu` 拉取，Mote 无独立系统更新渠道）。
- CI 限制需实测：GitHub 托管 Linux runner 能否运行 KVM QEMU；若不能，CI 只做静态校验与包构建，QEMU 全流程在支持 KVM 的测试机/self-hosted runner 运行并录入证据。

### 5.1.1 跨仓库版本锁定（Mote 源锁）

本仓库通过根目录 `mote.lock` 与 `scripts/mote-lock` 管理跨仓库输入（当前为 `mote-catalog` 的精确 commit SHA 与树摘要），详见 [ADR 0008](decisions/0008-source-lock-and-build-receipt.md)。

- **源锁策略**（[维护手册](mote-lock.md)）：`packages.yml` 与 `iso.yml` 共用冻结检出；只有 `update-check.yml` 跟踪 Catalog main，每次运行解析一次提交；`scripts/mote-lock verify` 在本地报告漂移/脏树（退出 0），但缺目录、缺锁定 commit、锁树摘要不符等结构性错误退出非零；`scripts/mote-lock diff` 可查看漂移文件统计。
- **发布/候选构建**：`iso.yml` 从 `mote.lock` 读取 `mote-catalog` 的 `ref`，检出精确 commit，在构建前运行 `scripts/mote-lock verify --frozen --json`（commit + 树摘要 + 干净工作树全部一致），并把结果保存为 `dist/mote-lock.json` 随构建 artifact 上传。
- **更新流程**：先在 `mote-catalog` 提交并推送，然后在桌面仓库执行 `scripts/mote-lock update mote-catalog --dir ../mote-catalog`，提交 `mote.lock`。源工作树脏时 update 默认拒绝，需要显式 `--allow-dirty`（只锁定已提交 HEAD）；不要在多个工作流里手写 Catalog SHA。
- **本地开发**：`scripts/build-packages.sh` 使用同级 `../mote-catalog` 工作树；本地结果不能冒充 CI/发布产物。发布记录应同时记录两个仓库实际 commit（构建回执见 ADR 0008）。
- **许可/内容联动**：更新锁时按 [授权边界](licensing.md) 复核许可与第三方声明；`mote-catalog` 的 `repo.yml` 要求受保护变量 `MOTE_DESKTOP_SHA`，发布前按维护手册核对提交对。

### 5.2 本地/QEMU 测试脚本（`scripts/qemu-test.sh`）

借鉴 CatOS `tools/docs-vm/catos-docs-vm` 的纪律但不复制其脚本：
- 只操作一次性 qcow2，禁止传宿主机块设备；独立 `--state-dir`；VNC 仅绑定 `127.0.0.1`；UEFI OVMF；默认 `--memory`/`--cpus` 可配置；
- 子命令：`start --iso <iso> --state-dir <dir> [--boot disk] [--vnc-port <port>]`、`status`、`capture`（QMP 截图）、`stop`、`clean`（只清理运行状态，不擅自删 qcow2）；
- 验收场景（`tests/boot/`、`tests/desktop/`）：
  1. ISO 启动到安装器/救援入口（UEFI）；
  2. 空盘安装到 qcow2，记录安装日志与目标包清单；
  3. 从磁盘离线重启（可禁用网络）到 greetd→labwc，验证面板/启动器/终端/Flea、portal 文件选择、音频；
  4. 再次重启验证持久化与配置不重复；
  5. 失败注入：无网络安装、目标磁盘空间不足、错误 ISO 校验（拒绝）、升级中断（仅一次性磁盘）；
  6. 每次记录：ISO sha256、状态目录、场景、结果、截图/日志路径、清理状态；失败如实记录。

## 6. 更新、恢复与故障处理

- **系统更新**：标准 `pacman -Syu`，源是用户 `/etc/pacman.d/mirrorlist` 中的 Arch 官方镜像；Mote 不提供独立系统更新服务、不代替 Arch 发布安全更新。滚动更新风险通过 §5.1 的更新冒烟和 `performance-budget.md` §2.6 的回归流程管理。
- **Mote 组件更新**：D3 之前随新 ISO/本地包更新；启用静态 `[mote]` 仓库后，用户 `pacman -Syu` 会同时更新 Mote 自建包（仍只含 Mote 包）。预览先走的构建/发布/更新路径见 [first-experience](system/first-experience.md)。
- **本地恢复能力**：
  - ISO 提供救援入口（如 systemd 启动参数 `systemd.unit=rescue.target` 或单独 boot entry）；
  - 保留本地 pacman 缓存（尤其内核与关键包）用于手动降级：`pacman -U /var/cache/pacman/pkg/<old>.pkg.tar.zst`；
  - 常用修复：`arch-chroot` 修复挂载/`fstab`、`mkinitcpio -P` 重建 initramfs、`bootctl install` 修复 systemd-boot 与条目、`pacman -Qkk` 校验文件、重装损坏包、重设用户密码；
  - 可选备用内核 `linux-lts` 引导项（D2 决定是否默认安装/仅提供安装选项）。
- **故障矩阵（D2 执行）**：

| 故障 | 隔离环境注入 | 期望结果 |
| --- | --- | --- |
| 安装时无网络/镜像不可达 | VM 禁用网络 | 明确报错，不写坏磁盘；重试后成功 |
| 磁盘空间不足 | 小容量 qcow2 | 安装前/中检测并中止，提示要求 |
| ISO 校验不通过/文件缺失 | 篡改/删除 artifact | 验证脚本拒绝，不发布 |
| 新内核无法启动 | 故意安装坏 cmdline/内核 | 可从救援 ISO 进入并降级到缓存旧内核/`linux-lts` 启动 |
| 升级中断 | VM 中中断 `pacman -Syu` 并重启 | 记录状态；可重启/修复，用户数据哈希不变 |
| 用户配置损坏 | 写坏 `~/.config/labwc/rc.xml` | Labwc 回退默认配置或移走用户配置后恢复 |
| 签名错误/不可信包 | 测试仓库篡改包 | pacman 拒绝安装（`SigLevel Required`），不绕过 |

> 不操作宿主机磁盘、不修改宿主引导项、不在真实系统上做破坏性升级演练；所有故障测试只在一次性 VM 磁盘。

## 7. D1 阶段可直接执行的实施清单

**环境**
- [ ] 准备 Arch 构建环境（本地 Arch 容器或 GitHub Actions Arch 容器），记录 `archiso`、`mkinitcpio-archiso`、`devtools` 版本。
- [ ] 在仓库创建 §1 目录骨架（只创建 D1 会用到的目录）。
- [ ] 将 `docs/arch-package-manifest.md` §4 转为 `images/archiso/mote/packages.x86_64`，首次在 Arch 容器执行 `pacman -Sw` 验证包名与依赖闭包可解析。

**Archiso profile 与构建**
- [ ] 编写 `profiledef.sh`（`bootmodes=('uefi.systemd-boot')`、`buildmodes=('iso')`、`install_dir="arch"`、squashfs 参数、`file_permissions`）与 `pacman.conf`（仅 core/extra + mirrorlist；签名开启）。
- [ ] 编写 `efiboot/loader/entries/*.conf`（含 `archisobasedir`/`archisolabel` 等模板变量，按官方 profile 文档）。
- [ ] 编写 `scripts/build-iso.sh` 与 `scripts/verify-iso.sh`；本地容器内构建一次 ISO 并验证成员/包/卷标/版本/SHA256。
- [ ] 在 VM 中从 ISO 启动到安装器/救援 shell（UEFI、一次性 qcow2），保存截图/串口日志。
- [ ] 构建两次对比 `arch/pkglist.x86_64.txt` 与 ISO 摘要，记录差异原因。

**Mote 包与配置**
- [ ] 创建 `mote-session` PKGBUILD（含 `/usr/bin/mote-session`、`/usr/share/wayland-sessions/mote.desktop`、`/etc/xdg/labwc/` 默认配置、portal 环境设置）；在 clean chroot/容器 `makepkg` + `namcap`。
- [ ] 创建 `mote-desktop` 元包 PKGBUILD（依赖 `arch-package-manifest.md` §3 基线）。
- [ ] 创建 live 本地 `[mote]` 仓库注入脚本（测试密钥阶段标清楚，不冒充发布密钥）。
- [ ] 完成 `mote-installer` 图形向导与 `mote-installer-exec` 最小流程（UEFI 检查、空白盘只读探测与数据保护、Arch 镜像检查、分区 ESP/root、`pacstrap`、`genfstab`、`arch-chroot`、`bootctl install`、graphical greetd 登录、用户/服务启用、微码/GPU 适配），在 QEMU 空盘安装成功并跑 `tests/installer/live-check.sh`、`installed-system-check.sh` 与 `vm-acceptance.sh`。

**服务与桌面验证**
- [ ] 验证 greetd→tuigreet→mote-session→labwc 登录链路；`systemctl --user show-environment` 中 `WAYLAND_DISPLAY`、`XDG_CURRENT_DESKTOP=labwc`（含 `wlroots` 语义）正确；`labwc-session.target` 与 `ironbar.service` 顺序正确。
- [ ] 验证 `ironbar`、`fuzzel`、`foot`、`mako`（D-Bus 激活）、`polkit-gnome`、`pipewire`/`wireplumber`、portal（文件选择、截图）可用。
- [ ] 核对未意外启用额外系统/用户单元（`systemctl list-unit-files --state=enabled` 与 `systemctl --user ...`）。
- [ ] 记录 60 秒空闲 `MemAvailable`、会话 PSS、CPU/唤醒初值，填入 `performance-budget.md` §3（标为 D1 原始样本，非冻结预算）。

**安装后系统与更新回归**
- [ ] qcow2 从磁盘离线重启验证进入桌面；检查 `pacman -Q`、目标 `/etc/pacman.conf`、用户目录无 live 配置泄露。
- [ ] 在 VM 快照上跑 `pacman -Syu`（官方仓库）并重启，记录包差异与烟雾结果（`performance-budget.md` §2.6）。
- [ ] 跑一轮故障矩阵中的“无网络安装”与“用户配置损坏”场景并留证。

**CI 与交接**
- [ ] 添加 `packages.yml` 与 `iso.yml` 最小工作流（Arch 容器内构建 + 验证），上传 artifact；验证 GitHub 托管 runner 是否能跑 QEMU/KVM，结果如实记录（不能则标待支持 KVM 的机器）。
- [ ] 回填 D1 实施记录：命令、版本、预期 vs 实际、失败与未测项、证据路径、回退步骤；完成后停下交给架构审查。

## 8. 与旧规划冲突项的删除说明

按新决策已在本文件与 [总体架构](distribution-architecture.md)、[ADR 0001](decisions/0001-arch-baseline.md) 中移除/替换：
- 删除：Arch Linux Archive / 全仓库快照、Mote 自建全量镜像站、自建 `testing → stable` 系统更新渠道、快照锁定与混合仓库方案、自建服务器依赖。
- 替换：从“固定快照、双版本升级回退”改为“官方 Arch 滚动更新 + 一次性 VM 升级回归 + 本地救援/缓存降级”。
- 保留并强化：签名与供应链校验、本地恢复能力、可重复执行的 ISO 构建与产物验证、live/已安装配置隔离、服务最小化、性能可测量与回归纪律。
