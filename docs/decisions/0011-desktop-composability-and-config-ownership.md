# ADR 0011 · 桌面组件可替换性、会话并存与用户配置所有权

状态：**提案 / 已开始分阶段落地（2026-12-19）：Phase 1 已落地 last-good/recover 白名单、mako/polkit-gnome/fcitx5/swayidle 重复 provider 检测、D3 方案 A 单活动 Mote 会话 owner；Phase 2 已收敛 Labwc/Fuzzel/Foot/Ironbar/Fcitx5 默认配置到单一模板并移除 `/etc/skel` 双写；Arch VM 回归已通过（`.pacnew` 保留、headless Labwc 单 owner/拒绝第二会话、完整白名单 recover、真实校验拒绝与重复 provider）；未拆分包、未实现档案导入**。承接 [issue #1](https://github.com/MotelinuxOS/mote-desktop/issues/1)，补充 [ADR 0001](0001-arch-baseline.md)、[ADR 0002](0002-desktop-installer.md)、[ADR 0004](0004-update-ownership-and-wml-update.md) 与 [Grid 桌面规范](../grid-desktop.md)。编号说明：issue #1 草案拟用 0009，但 0009 已被 [仓库配置自愈](0009-repo-config-resilience.md) 使用、0010 已被 [镜像选择](0010-mirror-selection.md) 使用，故本文使用 0011。issue #2 是 `[mote]` 国内镜像，与本 ADR 无关；issue #4 是 Labwc/Niri 双会话实现线，本 ADR 只规定它必须遵守的合同，不重复其实现。VM 证据见 [session-ownership](../evidence/session-ownership/README.md)。

## 1. 背景与边界

Mote 当前默认桌面能把单一 Labwc 会话装好并启动，但长期需要允许：

- 基础系统不强制安装某一套桌面应用、面板或合成器；
- 多个桌面组件/会话可安装并存，登录时按标准会话入口选择；
- 已安装 ≠ 当前会话正在运行；未启用组件不产生常驻进程；
- 系统默认配置、用户配置、第三方美化/dotfiles 档案有明确所有权和恢复路径；
- 不引入新的常驻守护进程，不改 Arch 原生 pacman/签名/滚动更新。

本 ADR 先固定合同、现状审计和分阶段门槛。**[issue #1] 明确要求：在 ADR 批准且当前 ISO/离线安装/滚动更新验收完成前，不实施大规模包拆分、会话脚本重写或 dotfiles 导入。**

## 2. 附录 A：只读审计（2026-12-19）

### 2.1 包与依赖图

| 对象 | 现状 | 影响 |
| --- | --- | --- |
| `packages/mote-desktop/PKGBUILD` | meta 包，但有 **59 个硬 `depends`**：`mote-session`、`mote-screensaver`、`mote-branding`、`mote-keyring`、`mote-plymouth`、`mote-software`、`mote-settings`、labwc、ironbar、fuzzel、mako、foot、greetd*、polkit*、portal*、pipewire*、fcitx5* 等 | 替换任一组件都牵动 meta 依赖；`mote-desktop` 不是可选体验包，而是完整依赖集合 |
| `packages/mote-session/PKGBUILD` | **49 个硬 `depends`**，与 meta 大量重叠；同时包含会话包装、默认配置、网络配置、systemd user 单元和业务脚本；`mote-software` 的 PKGBUILD 实际位于 `../mote-catalog/packages/mote-software/` | 安装会话包即强制拉入完整桌面栈；会话/配置/网络/组件的职责和发布仓库混在一起，替换/卸载会把会话一起带走 |
| `images/archiso/mote/target-packages.x86_64` | 显式列出 `mote-desktop`、`mote-session`、`mote-screensaver`、`mote-software`、`mote-settings`、thunar、swaybg、swaylock、swayidle、fcitx5* 等；既有 meta 已含的重复项，也有 meta 未含的显式项（如 thunar） | 离线镜像、meta 依赖和安装器选择三处事实源可能漂移；卸载/替换行为不一致 |
| 能力声明 | 各 PKGBUILD 未发现 `provides`/`conflicts`/`replaces` 的能力命名（除 `mote-bar.service` 的 `Conflicts=ironbar.service`） | 没有 panel/launcher/notify/terminal/IM/idle 的可替换能力协商；当前只有 bar 有运行时单所有者约束 |

### 2.2 会话启动与运行时所有权

`packages/mote-session/mote-session` 固定 `exec labwc --startup /usr/bin/mote-session-startup`；只提供 `mote.desktop`（`DesktopNames=labwc;wlroots`，`/usr/share/wayland-sessions/` 标准入口）。多会话选择依赖 greetd-tuigreet 读取标准目录；issue #4 跟踪 Labwc/Niri 双会话实现。

| 角色 | 当前启动者/拥有者 | 重复/冲突风险 | 已有保护 |
| --- | --- | --- | --- |
| 合成器 | `mote-session` 硬编码 `labwc --startup` | 单会话入口；并发/切换未验收 | 标准会话目录；issue #4 |
| 面板/顶栏 | `mote-session-startup` → `mote-bar.service`（不存在则回退 `ironbar.service`）；`mote-bar` 包装脚本 + systemd user 单元 | 已在 `mote-preview` 中隔离；`mote-bar.service` 与旧 `ironbar.service` 有 `Conflicts=`，`mote-session-control apply/recover` 清理同会话多余 Ironbar | **当前唯一有完整单实例、限次重启、简化 fallback、last-good 和恢复命令的角色** |
| 壁纸 | `mote-wallpaper apply` 启动单个 `swaybg`，PID 记录在 `$XDG_RUNTIME_DIR/mote-wallpaper.pid` | 替换会先验校验再替换旧 PID | 单 PID helper |
| 通知 | 有用户/系统配置时直接后台启动 `mako`；否则尝试 `mako.service` | 已有 mako/mako.service 时不再启动 | provider 检测 + `startup.log`（stub 测试） |
| Polkit 代理 | 存在 `/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1` 就后台启动 | 已有代理时不再启动 | provider 检测 + `startup.log`（stub/静态） |
| 输入法 | 存在 `fcitx5` 就 `fcitx5 -d` 后台启动；启动前补种 profile | 已有 fcitx5 时不再启动 | profile 补种/备份 + provider 检测 |
| 空闲/锁屏/屏保 | `mote-idle.service`（不存在则后台 `mote-idle` 或 `swayidle`） | 已有 swayidle 时不再启动；`mote-idle` 自身也拒绝重复 | `mote-idle.service` 归 systemd user；`swayidle` 检查；锁屏仍由 `swaylock` 负责 |
| PipeWire/portal | 启动 `pipewire.service`、`pipewire-pulse.service`、`wireplumber.service`；portal 依赖 D-Bus 激活/标准配置 | systemd 单元有自身幂等性 | 标准 systemd/D-Bus 路径 |

关键缺口（Phase 1 后剩余）：角色 provider 检测基于当前用户进程/systemd unit 名，尚未接入显式 profile 选择或替代 provider 矩阵；已安装但未启用的替代组件不启动；D3 方案 B 的并发会话隔离仍为 BLOCKED（见 D3）。

### 2.3 配置与备份所有权

| 位置 | 当前来源/安装者 | 升级/备份行为 | 问题 |
| --- | --- | --- | --- |
| `/etc/xdg/labwc/{rc.xml,menu.xml}` | `mote-session` PKGBUILD | `backup=(...)` 已包含 | **唯一权威默认**（Phase 2 移除 skel 双写） |
| `/usr/share/mote/config/{mako,ironbar/*,fcitx5/profile,fuzzel/fuzzel.ini,foot/foot.ini}` | `mote-session` PKGBUILD | 包内只读模板/fallback | `fuzzel/foot` 由 `mote-session-startup` 在用户配置缺失时补种（不覆盖上游 `/etc/xdg/foot`、`/etc/xdg/fuzzel`，它们由 Arch 官方包拥有）；`ironbar/mako` 由 wrapper 回退；`fcitx5` 由启动补种 |
| `/etc/fastfetch/config.jsonc` | `mote-branding` | `backup=` 已包含 | 单独规则，不与其它配置统一 |
| `/usr/share/themes/Mote/labwc/themerc`、`/usr/share/mote/wallpapers/*` | `mote-session` | 包管理只读资源 | 与用户主题/壁纸覆盖关系未集中文档化 |
| `/etc/systemd/network/*.network` | `mote-session` | `backup=` 已包含 | 与桌面配置无统一策略 |
| `$XDG_CONFIG_HOME/mote/{appearance,launcher,wallpaper,screensaver}` | `mote-config` / `mote-settings` | 写前 `.bak`、原子写入、保留未知行；`mote-config` 单键校验 | 单键恢复可用，但没有“整套美化/点文件档案”导入/冲突/整体回滚 |
| `$XDG_CONFIG_HOME/ironbar/*`、`$XDG_CONFIG_HOME/{labwc,fuzzel,foot,mako,fcitx5}` | 用户/上游应用 | `mote-session-control` 的 last-good 已扩展为白名单 `format=2`（mote/ironbar/labwc/fuzzel/foot/mako/fcitx5）；旧版仅 mote/ironbar 快照仍兼容 | 更广的 dotfiles/第三方档案导入与真正“整套美化包”仍待 Phase 4 |
| 第三方 dotfiles/美化档案 | 尚无入口 | 无统一冲突检测/备份/回滚；不得自动执行脚本 | issue #1 第 7 条待设计，且不能假设安全 |

### 2.4 测试覆盖现状

- `tests/desktop/session-scripts`：静态检查 + stub 测试覆盖 wallpaper、idle、`mote-bar`（单实例/崩溃 fallback）、`mote-session-control`（snapshot/apply/rollback/recover/duplicate bar）、`mote-userdirs`（初始化/迁移/冲突/回滚）、`mote-preview`（隔离参数）与 locale/输入法 profile。
- `tests/installer/static.sh`、`installed-system-check.sh`、`live-check.sh`：检查包列表、PKGBUILD/脚本存在与已安装文件；没有完整依赖闭包检查，也没有替换组件后的会话回归。
- `tests/desktop/foot-bench`、`screenshot-smoke.sh`、`session-metrics`：终端/截图/会话指标工具，不覆盖 provider 所有权或配置升级。
- 缺口：完整 `.pacnew`/升级后用户配置保留 VM 回归、并发会话方案 B、有限 profile provider 选择、卸载默认组件后的会话启动、完整美化档案导入，仍无自动测试。

## 3. 决策提案

### D1 基础层与桌面层解耦

1. `mote-desktop` 明确为**可选默认体验 meta 包**；基础系统（base/内核/网络/存储/基础服务）不依赖 `mote-desktop`、`mote-session` 或任何特定合成器/面板/终端/通知/输入法。
2. `mote-session` 收缩为会话核心（会话包装、标准会话入口、角色启动/所有权脚本、必要的最小会话依赖）；默认应用改为由 meta/optdepends 提供，不再用 49 个硬依赖把所有组件绑死。最终拆包命名待批准（候选：`mote-session` 核心 + `mote-desktop-labwc` 默认档案），但不在本 ADR 立即改 PKGBUILD。
3. 镜像/安装器的“目标包清单”只声明 base + meta/明确系统项，组件由 meta 依赖解析，避免 `target-packages` 重复列出桌面组件；`mote-software` 的 PKGBUILD 归属在后续跨仓库整理中单独处理。

### D2 组件独立可替换

1. 每个面板、启动器、通知、终端、输入法、空闲/锁屏提供者独立打包；Mote 不重写上游组件。
2. **角色语义**固定为 `compositor`、`panel`、`launcher`、`notify`、`terminal`、`input-method`、`idle-lock` 等；能力命名/Arch `provides`（如虚拟能力名）可能由并行实现线确定，本 ADR **不抢定义最终字符串**，只要求：`provides` 表达可替换性，不代替运行时选择；运行时按角色与单 owner 检测，未声明的替代组件通过显式会话档案选定，不能仅凭安装就抢占角色。并行工作已落盘的能力名直接作为输入接入，避免两套命名。
3. 选择矩阵记录每个角色的默认提供者、已验证替代项、依赖差异、IME/字体/缩放/协议边界（例如 foot 仅支持 Sixel，不支持 Kitty graphics）。

### D3 会话并存与每用户实例边界

1. 所有会话使用标准 `/usr/share/wayland-sessions/*.desktop`；greetd-tuigreet/登录管理器按标准目录展示；每个会话只启动自身选中的组件，不能接管其他会话。
2. issue #4 的 Labwc/Niri 双会话必须遵守本 ADR：进入不同会话不启动对方的面板/通知/输入法/空闲锁；注销后无残留。
3. **D3 已选方案 A 并落地**：同用户只允许一个活动 Mote 会话 owner。`mote-session` 在 exec labwc 前用 `$XDG_RUNTIME_DIR/mote-session/owner` + `owner.lock` 原子取得 owner 记录；第二个并发 Mote 会话在启动 labwc 前被拒绝并记录到 `refused.log`（不杀已有会话）；owner 进程退出后下一次登录清理 stale 记录并接管。`mote-session-startup` 再次校验 `MOTE_SESSION_OWNER_PID`，非 owner 会话即使被直接启动也不启动 Mote 角色。
   - B（暂不采用）：systemd user transient/per-session 实例命名（带 `XDG_SESSION_ID`）并为每个会话隔离 runtime state；若未来需要同用户并发两个 Mote 会话，再以此替换方案 A；此前 D-ARCH-03 并发能力必须标注 BLOCKED，不得宣称已支持。

### D4 标准接口优先，无新常驻守护进程

使用 XDG Base Directory、MIME、D-Bus、Wayland、systemd user units、标准会话目录和现有 `mote-config`/`mote-session-control`/`mote-userdirs` 显式 CLI。配置档案/ provider 选择不新增常驻 daemon、timer 或轮询；选择只在登录/显式命令/包事务（已有 pacman hook 机制）发生。

### D5 已安装 ≠ 正在运行

1. 会话只启动当前会话 profile 明确选择的角色 provider；不存在可执行文件或“已安装”本身不再触发启动。
2. 每个角色有单所有者机制：优先 systemd user 单元（`mote-bar.service`、`mote-idle.service` 已是先例），没有上游单元的应用由 Mote 薄 unit/wrapper 持有（mako 可复用 `mako.service` 时优先复用；polkit-gnome/fcitx5 需评估单实例 wrapper 或可靠检测，禁止裸后台重复启动）。
3. 角色启动前按“systemd unit active 或同角色进程/状态”检测已有 provider；未知 provider 不杀，报告冲突并让用户选择；明确失败，不假报成功。
4. 保持 `mote-session-control apply/recover` 的现有行为不回退；扩展它前先完成角色矩阵与并发会话决策。

### D6 配置所有权与默认隔离

1. 每个配置文件名只保留一个权威默认位置，按上游查找语义逐项确认，再移除双写（Phase 2 已按以下路径落地）：
   - 上游应用读取 `XDG_CONFIG_DIRS` / `/etc/xdg` 的：`labwc/{rc.xml,menu.xml}` 只安装到 `/etc/xdg` 并保留 `backup=`，升级产生 `.pacnew`；`foot`/`fuzzel` 的 `/etc/xdg` 文件由 Arch 官方包拥有，Mote 不覆盖；
   - Mote wrapper/模板：`mako`、`ironbar/*`、`fuzzel/fuzzel.ini`、`foot/foot.ini`、`fcitx5/profile` 只放 `/usr/share/mote/config/<component>`；`ironbar/mako` 在用户配置缺失时回退，`fuzzel/foot/fcitx5` 由 `mote-session-startup` 在用户配置缺失时补种（不覆盖已有用户配置）；
   - **不再把同一默认同时安装到 `/etc/skel` 与 `/etc/xdg`/`/usr/share/mote/config`**。Phase 2 后 `/etc/skel/.config` 无 Mote 默认文件；旧用户已有副本保留，不自动删除。包升级不写已有用户 home。
2. 用户配置只放 `$XDG_CONFIG_HOME`（或 XDG 标准位置），用户值优先；升级不得静默覆盖。需要管理员覆盖的系统默认走上游 `.pacnew`/`backup=` 流程；需要用户修改时由显式命令/设置中心创建用户副本并备份。
3. 将 `mote-session-control` 的 last-good 从仅 `mote`+`ironbar` 扩展到明确白名单配置目录（`mote`、`ironbar`、`labwc`、`fuzzel`、`foot`、`mako`、`fcitx5` 等），保留 manifest/时间戳/审批前备份；`mote-config` 单键 `.bak`、`mote-userdirs` 迁移备份、fcitx `.before-mote` 统一记录在恢复文档中，不互相覆盖。
4. 已有用户迁移只做只读检测和显式迁移，不自动删除旧配置；配置损坏/只读目录/冲突默认拒绝写入并保持旧值。

### D7 第三方美化/dotfiles 档案导入（后续显式能力）

1. 未来提供一次性 CLI（候选归属 `mote-config profile` 或独立 `mote-profile`，本 ADR 不先定名）：`plan/diff/apply/rollback/list`；无守护进程、无后台同步。
2. 只接收声明式文件，不执行第三方脚本/install hook；默认拒绝符号链接逃逸、父目录穿越、设备文件、非声明路径；对二进制/非 UTF-8 给出拒绝或明确不导入。
3. 先显示目标路径、新增/修改/冲突、来源/许可提示和预计备份大小；默认不覆盖，冲突要求逐项选择或整体取消；应用前创建 manifest + 备份，失败/可回滚；不改 `/etc`、`/boot`、包数据库、认证或会话服务。
4. 档案不替代 Mote 自己的配置 schema；导入后由各组件正常读取，不建立第二套配置事实源。

### D8 服务所有权矩阵

| 角色 | 目标唯一 owner | 失败/退出处理 | 验收 |
| --- | --- | --- | --- |
| compositor | 会话入口选中的合成器 | 回登录/安全会话，不循环拉起 | D-ARCH-03/08 |
| panel | `mote-bar.service`（默认 `mote-shell`；Ironbar 为自动回退/显式替代 provider） | 限次重启→简化 bar；已有 `mote-session-control recover` | D-ARCH-04/06/08 |
| notifications | 一个通知 daemon（mako 或替代） | 重启限次/降级，不重复 D-Bus 名 | D-ARCH-04/08 |
| polkit agent | 一个代理（当前 polkit-gnome） | 缺失显示不可用，不裸重复启动 | D-ARCH-08 |
| input method | 一个输入法进程（fcitx5 或替代） | 缺失保留键盘输入；不重复 profile 破坏 | D-ARCH-04/08 |
| idle/lock | `mote-idle.service` + `swaylock` 认证边界 | 屏保先停再锁；锁屏不可被绕过 | D-ARCH-04/08 |
| wallpaper | `mote-wallpaper` 单 PID | 旧 PID 替换/校验失败保持旧图 | D-ARCH-04 |
| audio/portal | 标准 systemd/D-Bus 服务 | 标准退出/激活语义 | D-ARCH-08 |

### D9 不改 Arch 原生机制

pacman 仍是唯一系统包数据库、签名和滚动更新入口；不新增 `[mote]` 之外的 OS 更新渠道、不引入 AUR 默认源、不新增配置同步服务器。桌面默认预装 `flatpak`，并通过包拥有的 `/etc/flatpak/remotes.d/flathub.flatpakrepo` 将 Flathub 指向 CERNET 联合镜像；同时默认预装 `yay`（由 `[mote]` 签名包提供上游发布二进制，依赖 `git`/`base-devel`）供用户显式使用 AUR。两者仅用于用户级应用分发，Mote 自动安装/软件中心流程不调用 AUR helper，也不替代 pacman 系统更新（2026-12-19 维护者确认）。

## 4. 验收标准（细化 issue #1 草案）

| ID | 场景 | 通过标准 | 当前状态 |
| --- | --- | --- | --- |
| D-ARCH-01 基础独立性 | 仅基础系统，不装桌面 meta/session | 可启动、网络/控制台可用；依赖树无桌面组件 | 待测；当前 `mote-session` 49 硬依赖、meta 59 |
| D-ARCH-02 组件替换 | 卸载默认面板/启动器/终端/通知，换替代组件 | 基础会话不依赖被移除组件；卸载不强删共享依赖；选择器明确 | 待设计；当前硬耦合 |
| D-ARCH-03 会话并存 | 安装第二套会话，greetd 选择登录/顺序切换；并发项单独标记 | 标准目录可见；各会话独立启动/清理；并发策略符合 D3 决定 | 部分：issue #4；方案 A（单活动 Mote owner/拒绝并发）已实现并在 headless Labwc VM 验证；B 并发实例为 BLOCKED |
| D-ARCH-04 仅运行已选组件 | 安装多个面板/通知/输入法，只启用一个 | 每角色仅一个 provider；无未启用常驻；进程/systemd 证据 | bar + mako/polkit/fcitx5/swayidle 重复启动检测已实现（stub/static）；显式 profile 选择待设计 |
| D-ARCH-05 配置所有权 | 用户改配置后升级组件/系统 | 用户配置保留；系统默认不静默覆盖；`.pacnew`/backup 符合矩阵 | Phase 2 已收敛默认位置、移除 skel 双写；Arch VM 验证本地 `/etc/xdg/labwc/rc.xml` 保留并生成 `.pacnew`、用户配置保留 |
| D-ARCH-06 损坏配置回退 | 写坏配置/只读目录/冲突默认 | 拒绝覆盖、无半写入、可恢复到 last-good | 白名单 last-good/recover + ironbar/foot/fuzzel/mote-config 校验已实现；Arch VM 验证 7 项恢复、备份和坏配置拒绝 |
| D-ARCH-07 档案导入 | 导入第三方 dotfiles（冲突、非 UTF-8、符号链接、脚本） | 先差异、默认不执行、备份可回滚、危险路径拒绝 | 未实现（待 D7） |
| D-ARCH-08 所有权矩阵 | 逐角色检查 instance/owner/注销清理 | 每角色唯一 owner、重复启动检测、失败清晰 | bar/wallpaper/idle/mako/polkit/fcitx5/swayidle 有检测；单活动 Mote owner 已实现并在 VM 验证真实计数均为 1；并发隔离（方案 B）为 BLOCKED |
| D-ARCH-09 无新守护进程 | 检查 systemd/timer/进程/唤醒 | 无新增常驻/轮询；基线 PSS/CPU 不回退 | 设计约束；后续 PR 必测 |
| D-ARCH-10 Arch 机制回归 | 签名/仓库/`pacman -Syu`/离线安装/救援 | 仍只用官方源+签名 `[mote]`；现有验收不回退 | 每个 PR 必跑现有测试 |

## 5. 收益优先顺序与分阶段执行（待 ADR 批准后开启）

不要把收益押在一次性的大规模拆包上。按“用户马上能感知、复用现有 `mote-bar.service`/`mote-idle.service`/`mote-session-control`/`mote-userdirs`、不新增守护进程”的原则，建议把发布顺序调整为：

1. **Phase 0（本文件）**：只读审计 + ADR 决策；不改 PKGBUILD、会话脚本、ISO 或安装器。保留现有 bar 单 owner/fallback/last-good 能力作为局部先例，不扩展范围。
2. **Phase 1（高收益竖切：单 owner + 恢复）**：先把 `mote-session-startup` 对 mako/polkit-gnome/fcitx5/swayidle 的“找到可执行文件就裸启动”改为角色 provider 检测/单 owner（复用 `mote-idle.service`/`mako.service` 等 systemd 单元）；把 `mote-session-control` 的 last-good 扩展到明确白名单配置目录并支持完整 `recover`；确定并发会话策略（D3）并与 issue #4 协调。目标是立即解决“多个美化/组件并存时重复进程”和“改坏后不知道如何恢复”，补 D-ARCH-04/06/08。**当前已落地：last-good/recover 白名单（mote/ironbar/labwc/fuzzel/foot/mako/fcitx5，format=2 兼容旧快照）、mako/polkit-gnome/fcitx5/swayidle 重复启动检查与 `mote-idle` 自保护、D3 方案 A 的单活动 Mote 会话 owner 锁与拒绝并发会话/非 owner startup 跳过；Arch VM 回归已通过（见 [session-ownership](../evidence/session-ownership/README.md)）。**
3. **Phase 2（配置收敛）**：确认每个上游应用的权威默认路径，消除 `/etc/skel` 与 `/etc/xdg`/`/usr/share/mote/config` 双写；保留 `.pacnew`/用户配置保留策略；补 D-ARCH-05 与升级/只读/损坏测试。**当前已落地：`labwc` 只装 `/etc/xdg/labwc` 且进 `backup=`；`mako/ironbar/fuzzel/foot/fcitx5` 只保留 `/usr/share/mote/config` 模板/fallback，`fuzzel/foot/fcitx5` 由启动补种到用户配置；移除 `/etc/skel` 双写且不覆盖 Arch 官方包拥有的 `/etc/xdg/{fuzzel,foot}`；更新安装/镜像检查；Arch VM 验证 `.pacnew`/用户配置保留与模板补种（见 [session-ownership](../evidence/session-ownership/README.md)）。**
4. **Phase 3（依赖/能力拆分）**：生成完整依赖图，拆 `mote-session` 核心与默认 meta 依赖，移除 `target-packages` 重复桌面项，接入并行工作已确定的虚拟命名/能力登记；为 D-ARCH-01/02 加静态检查 + 一次性 VM。该阶段影响 ISO/离线安装/滚动更新，放在当前验收通过后做。
5. **Phase 4（档案导入）**：实现 D7 的 plan/diff/apply/rollback 与安全拒绝；补 D-ARCH-07；单独 PR，可回滚。

Phase 1 的验收指标（先定再改）：
- 角色矩阵中每个角色在测试会话里只有 1 个 owner 进程/systemd 单元；重复启动检测有日志且不假报成功；
- `mote-session-control recover` 能恢复白名单内全部用户美化配置，备份 manifest 可审计；
- 无新增常驻进程/定时器/轮询；会话空闲 PSS/CPU 不低于既有基线（用 `scripts/measure-session` 对照）；
- 现有 `mote-bar`/会话控制/locale 测试不回退；新行为都有 stub 测试与一次性 Arch VM 记录。

每个 PR 独立可回退；任何一项未在 Arch/VM 实测只能标 `NOT_RUN`，不得写成已支持。

## 6. 明确排除与待批准项

明确排除：本 ADR 立即拆包、重写会话脚本、实现 dotfiles 导入、改变当前 ISO/离线/滚动更新验收、引入新守护进程/第三方源、自动执行第三方脚本。

需要维护者批准的剩余事项：
1. `mote-session` 核心与默认档案的最终包名/边界；
2. 第三方档案导入 CLI 的最终归属与允许目录白名单；
3. 角色能力命名/虚拟包 `provides` 由并行实现线确认后接入，本 ADR 不预先占用最终字符串；
4. 若未来需要同用户并发两个 Mote 会话，再批准 D3 方案 B。

已决定并落地：同用户并发会话策略采用方案 A（单活动 Mote owner）；默认配置权威路径按 Phase 2 收敛（`/etc/xdg/labwc` 与 `/usr/share/mote/config` 单一来源，移除 `/etc/skel` 双写，`fuzzel/foot/fcitx5` 首次会话补种用户配置）。
