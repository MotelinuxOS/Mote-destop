# ADR 0009 · `[mote]` 仓库配置的检测、迁移与自愈

状态：已实现（2026-12-18），尚未在目标 Arch 系统/VM 上验收。补充 [ADR 0001](0001-arch-baseline.md)、[ADR 0004](0004-update-ownership-and-wml-update.md)、[ADR 0006](0006-release-signing.md) 与 [first-experience](../system/first-experience.md)，不改变“仅官方 Arch 仓库 + 签名 Mote 静态仓库、原生 pacman 滚动更新、无独立更新守护进程”的边界。

## 背景

已安装系统靠 `/etc/pacman.conf` 中的 `[mote]` 在 `pacman -Syu` 时一起升级 Mote 自研包。原机制只由安装器写一次内联配置，以下情况会让 Mote 修复静默丢失或不安全：

- 用户重写/恢复默认 `/etc/pacman.conf`、手动删除 `[mote]`；
- `pacman` 包升级产生 `.pacnew` 或管理工具改写配置；
- 手工编辑造成重复 `[mote]`、拼写错误、`file://`、`SigLevel = Never`/`Optional TrustAll`、HTTP 仓库；
- 安装介质构建时没有 `/usr/share/mote/repo.conf` 或该文件丢失；
- 写入中断或写入后配置无法解析。

外部 `Include = /etc/pacman.d/mote.conf` 不采用：被包含文件缺失会使 pacman 连官方源也无法解析，阻塞救援和更新。

## 决策

1. **唯一事实源是 `/etc/pacman.conf` 内受管标记块**：

   ```ini
   # >>> Mote repository (managed by mote-system-config)
   [mote]
   SigLevel = Required DatabaseOptional
   Server = https://motelinuxos.github.io/mote-catalog/x86_64
   # <<< Mote repository
   ```

   缺失 `[mote]` 时只是暂时收不到 Mote 包更新，官方 pacman 仍可运行；不会拖垮整机包管理。安装器已改为直接写入上述标记块；旧版安装介质写入的未标记内联 `[mote]` 作为 `legacy-inline` 兼容接受，并在修复时迁移为标记块。

2. **统一管理入口**：`mote-settings` 包内的 `mote-system-config repo status|repair`（Rust 模块 `components/mote-settings/src/repo.rs`）。
   - `status [--json]`：只读检查，报告 `ok` / `legacy-inline` / `missing` / `duplicate` / `invalid`、是否可用、是否安全、Server、SigLevel、问题与警告；不修改文件，不要求 root。
   - `repair [--dry-run] [--repo-url URL] [--siglevel required|trustall] [--json]`：要求 root；原子重写，修复前保留 `/etc/pacman.conf.mote-backup`，写入后再次解析自检，失败自动回滚；幂等，重复执行无变化时不写文件。
   - `--root DIR`：供 Live/救援环境修复挂载到 `<DIR>` 的已安装系统，只读写 `<DIR>/etc/pacman.conf`（及其备份）和读取 `<DIR>/usr/share/mote/repo.conf`；要求直接以 root 运行，拒绝经 pkexec 传入，避免扩大 GUI 助手权限面。旧系统完全没有 `[mote]` 时的引导流程：启动新 ISO/救援环境 → 挂载目标根到 `/mnt` → `mote-rescue-repo`（或直接 `mote-system-config repo repair --root /mnt --dry-run` → `--root /mnt`）；只改 `[mote]` 块，不运行安装器、不触碰分区/引导/其他仓库配置。
   - Live 救援专用命令 `mote-rescue-repo`（`images/archiso/mote/airootfs/usr/local/bin/mote-rescue-repo`）：交互式检查状态、展示 dry-run、再确认写入；默认目标 `/mnt`，拒绝 Live 根与同一文件系统目录，不自动挂载/卸载/重启；支持 `--repo-url`/`--siglevel` 透传供开发/自建镜像使用。Live 的 motd 已提示该入口。
   - 修复保留所有官方段（`core`/`extra`、官方 `Include`、注释与其他用户配置），移除所有 `[mote]`（内联与旧块）及旧标记，只在文件末尾写一个受管块。
   - 配置来源优先级：显式参数 > 现有有效 `[mote]` > `/usr/share/mote/repo.conf` > 内置 Pages 默认 URL；SigLevel 同理，默认强校验 `Required DatabaseOptional`。
   - 安全约束：拒绝 `file://`、空白/控制字符、未知配置项、`Never` 等 SigLevel；强校验必须配 HTTPS；`Optional TrustAll` + HTTP 只作为开发预览并明确 `secure=false` 警告；`--dry-run` 只读。
   - 支持的 Server 变更保留：如果现有 `Server`/`SigLevel` 本身合法，修复保留用户自定义值（如自建镜像）而不是强制改回默认。

3. **事件驱动的自动修复**：`components/mote-settings/integration/90-mote-repo.hook` 安装到 `/usr/share/libalpm/hooks/`，在 `pacman`、`mote-settings`、`mote-desktop` 安装/升级事务的 `PostTransaction` 执行 `mote-system-config repo repair --quiet`。无常驻服务、无定时轮询；只在包事务结束时运行。新装 `mote-settings` 的事务中钩子未必已加载，之后命中上述包事务或手动执行 `repair` 即生效。

4. **场景处理表**：

| 场景 | 期望行为 |
| --- | --- |
| 缺 `[mote]` | `status` 报 `missing`；`repair` 从 `repo.conf`/默认值恢复；不阻塞官方 pacman |
| 旧版内联 `[mote]` | `status` 报 `legacy-inline`（可用但警告）；`repair` 迁移为标记块并保留有效 Server/SigLevel |
| 重复 `[mote]` | `status` 报 `duplicate`；`repair` 合并为一个块，优先保留受管块中的有效值 |
| 用户改了合法 Server/SigLevel | 合法自定义值被保留；无改动时 `repair` 幂等不改文件 |
| 改成无效/不安全配置（`file://`、`Never`、强校验+HTTP） | `status` 报 `invalid`，`repair` 显式报错或按来源恢复安全值，不静默降级 |
| `pacman` 包升级生成 `.pacnew` | 原配置修改保留，官方 `.pacnew` 留给用户合并；事务后钩子重新确保 `[mote]` 块 |
| 写入中断/自检失败 | 临时文件原子替换；保留备份；自检失败自动回滚原配置 |
| 开发预览 TrustAll/HTTP | 可用但 `secure=false`，输出明确警告；正式发布必须补齐 `mote-keyring` 并转强校验 |

5. **发行侧与信任链补充（2026-12-19）**：
   - **安装器**：`components/mote-installer/src/boot.rs` 现在直接输出受管标记块（`# >>> Mote repository ...` / `# <<< Mote repository`），新装系统首次 `repo status` 即 `ok`，不再先产生 `legacy-inline`。
   - **`mote-keyring` 包**：`packages/mote-keyring` 随仓库发布，包含 `/usr/share/pacman/keyrings/mote.gpg`、`mote-trusted`、`mote-revoked` 与 `mote-keyring.install`（安装/升级时 `pacman-key --populate mote`）；已加入目标离线包清单与 ISO 包构建清单。ISO 内的公钥仍用于安装阶段引导目标 keyring；后续公钥轮换通过升级 `mote-keyring` 包完成。发布私钥只留在受保护 release 环境。
   - **发布侧旧包保留**：`mote-catalog/scripts/retain-previous-repo.sh` 在每次 Pages 发布时校验旧 `mote.db` 与旧包签名，并把旧包/签名保留到新 staging 目录，避免旧索引或中断升级取不到关联包；`repo.yml` 已接入。旧包会随版本增加持续保留（后续可加保留窗口/清理策略）。
   - **仍待验证**：新 ISO 的真实离线安装重测（安装器不再需要手工 `pacman-key`/`systemctl`）、`mote-keyring` 包实机安装与升级、hook 首次升级路径，以及带 `pkgrel` 变化的新 `[mote]` 包版本在 VM/硬件上的 `pacman -Syu` 升级；这些需要在最新 CI ISO 上复测。
