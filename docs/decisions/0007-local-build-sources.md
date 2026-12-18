# ADR 0007 · 可选本地构建来源与 GitHub/AUR 导入边界

- 状态：提案（2026-12-18），仅清单与只读 CLI 已实现；构建/安装流程未实现
- 范围：GitHub 小众软件、AUR PKGBUILD、本地构建包在 Mote Catalog / Mote Software 中的边界
- 不改变：[ADR 0001](0001-arch-baseline.md) 的官方仓库与滚动更新、[ADR 0004](0004-update-ownership-and-wml-update.md) 的包所有权与来源白名单、[ADR 0003](0003-offline-install.md) 的离线安装、[ADR 0006](0006-release-signing.md) 的发布签名

## 1. 问题

部分 GitHub 小众软件的开发者可能维护 AUR PKGBUILD，也可能没有维护。需要一种方便、与主目录解耦、易维护/扩展/删除的方式管理这类软件，同时不破坏：

- `catalog.toml` 受控来源白名单（`core` / `extra` / `mote`）；
- `pacman` 为唯一包数据库与所有权事实；
- 默认不启用 AUR/Flatpak/第三方源、不调用 AUR helper（`yay`/`paru` 等）；
- 最小主机验收标准（无常驻服务、无轮询、低内存/依赖、无 Electron/WebView）。

## 2. 决策

1. **可信目录不变**：`catalog.toml` 只保留 `core` / `extra` / `mote`。GitHub 项目若要进入默认目录，必须走现有评审路径：`upstream.toml` 跟踪 → 人工核对许可/资产/依赖/SHA-256 → `packages/<name>/PKGBUILD` → CI 构建、签名、发布 `[mote]` → `catalog.toml` 条目（先 `pending = true`）。有 AUR PKGBUILD 只作参考，不自动复制，须核对许可与原声明。
2. **可选本地来源独立成清单**：用户级本地构建记录放在 `$XDG_CONFIG_HOME/mote/local-packages.toml`（默认 `~/.config/mote/local-packages.toml`），与 `catalog.toml` 完全分离，不参与离线安装器、不参与 `mote-desktop` 安装目标、不写入默认软件目录。
3. **清单只描述，不执行**：第一阶段只提供只读查询/校验（`motectl local list|show|validate|path`），不下载、不构建、不安装、不提权。后续若增加构建流程，必须是显式用户操作并遵循本 ADR §3 边界。
4. **删除即回退**：删除 `motectl local` 子命令/清单模块/清单文件不会影响系统包数据库、`[mote]` 仓库、默认目录或已安装的 pacman 包；本地条目只是用户侧元数据。
5. **来源类型**：`aur`（记录 pkgbase 与可选上游 GitHub）、`github`（必须记录 `owner/repo`）、`local`（本地审阅过的 PKGBUILD）。条目记录：`id`、`name`、`source`、`upstream`、`pkgbase`、`pkgbuild_sha256`、`artifact_sha256`、`installed_version`、`status`、`checked_at`；状态为 `review` / `built` / `installed` / `update` / `rebuild`。清单版本当前为 `1`，未知字段拒绝（`deny_unknown_fields`）。
6. **权限与所有权**：
   - 不调用 AUR helper；不写 `pacman.conf`；不启用第三方二进制仓库；不执行 `-Sy`。
   - 未来构建流程：非特权用户下在隔离环境（clean chroot/容器/独立 build 用户）用 `makepkg` 构建；展示 PKGBUILD 差异、来源 commit、依赖与许可；用户显式确认后才 `pkexec pacman -U`；安装后为 pacman 本地包。
   - 本地构建包不自动更新、不覆盖官方或 `[mote]` 包；检测到新版只提示 `update`/`rebuild`，需用户重新审阅与构建。
   - 构建产物可记录 SHA-256；不冒用 Mote 发布签名，不自动进入 `[mote]` 仓库。
7. **GitHub Release 不自动猜包**：不根据 release 资产名自动生成或安装包；必须人工/半自动生成并审阅 PKGBUILD（进入 Mote 仓库），或由用户提供已审阅的本地 PKGBUILD 走本地构建流程。

## 3. 后续构建流程的必须门禁（尚未实现）

若后续在 Mote Software 增加“导入 GitHub/AUR PKGBUILD”入口，必须同时满足：

- 明确的可选来源分区与首次使用确认，不默认展示为可一键安装的目录条目；
- PKGBUILD 审阅页：展示文件内容/diff、来源 URL/commit、`sha256sums`、依赖、许可；未审阅不可构建；
- 非特权构建；构建环境与宿主隔离；失败不留下半安装状态；
- 事务预览（`pacman -U --print`/等价只读预览）与二次确认后再授权安装；
- 冲突/覆盖官方或 `[mote]` 包时停止并说明，不静默替代；
- 不常驻、不轮询、不新增运行时依赖；最小主机（HP t628）下不因该功能增加空闲进程；
- 验收：清空/损坏清单、未知字段、错误 SHA-256、缺失依赖、取消授权、构建失败、卸载后无残留；一次性 UEFI VM 实测前不写“已通过”。

## 4. 实现状态（2026-12-18）

- 已实现：
  - `mote-catalog/src/local.rs` 清单解析/校验（版本、id 唯一性、来源/状态枚举、`owner/repo`、pkgbase、64 位十六进制 SHA-256、未知字段拒绝）与原子写入/`.bak` 备份；
  - `motectl local list|show|validate|path [--json]` 只读命令；
  - `motectl local review <PKGBUILD|dir> [--json]`：不执行 PKGBUILD 的受限文本解析（`pkgbase/pkgname`、`pkgver`、`pkgrel`、`depends`、`makedepends`、`license`、`source`）与内置纯 Rust SHA-256；
  - `motectl local record <PKGBUILD|dir> --id <id> [--source ...] [--upstream ...] [--status ...] [--installed-version ...] [--artifact-sha256 ...]` 与 `motectl local remove <id>`：显式管理清单，写前备份、0600、严格校验；
  - `motectl local build <PKGBUILD|dir> --id <id> [--reviewed] [--dry-run]`：要求非 root、显式 `--reviewed`；复制到 `$XDG_CACHE_HOME/mote/build/<id>-<hash>/` 独立工作目录，指 confined 的 `PKGDEST/SRCDEST/BUILDDIR/LOGDEST/TMPDIR`，以普通用户调用 `makepkg --cleanbuild --force --noconfirm`；**不安装、不调用 pacman、不写清单**；`--dry-run` 只显示命令与目录；测试用 `MOTE_MAKEPKG_BIN` 假脚本；
  - 库/CLI 测试覆盖缺失清单、非法来源/字段、重复 id、PKGBUILD 解析不执行代码、SHA-256 向量、记录/更新/删除/备份、构建确认门禁与假 makepkg 产物哈希。
- **未实现/明确限制**：
  - 本地构建目前是“非特权 + 独立工作目录 + 受限 env”，**不是完整文件系统/网络沙箱**；在不信任的 PKGBUILD 上运行仍可能访问用户可读文件与网络。完整隔离（clean chroot / bwrap 等）完成前，不得在 Mote Software GUI 暴露、不得默认启用、不得宣称安全沙箱；
  - 未实现 AUR/GitHub 网络获取、PKGBUILD diff 审阅 UI、更新检查、`pkexec pacman -U` 安装与 GUI 入口；
  - `local build` 不检查/安装 `makedepends` 与 `depends`，缺少构建依赖时由 makepkg 失败并按错误返回。
- 不改变现有 `catalog.toml`、安装器、`mote-software` 默认安装/卸载流程。
