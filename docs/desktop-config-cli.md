# 桌面配置的标准 CLI 接口（提案）

状态：**第一版已实现**（2026-12-18）：`mote-config` CLI 随 `mote-settings` 包安装，覆盖 `appearance.*`、`launcher.program`、`bar.provider`、`boot.splash`、`wallpaper.*` 与 `screensaver.*`、`info`/`schema`/`list`/`get`/`set`/`unset`/`validate`/`diff`，含集成测试；隔离预览 `mote-preview` 与当前会话受控应用/恢复 `mote-session-control`、`mote-bar.service`、`mote-idle.service` 随 `mote-session` 包安装（见 §4.1、§4.2）。其余键与 GUI 共用库为后续提案。目标：让用户和 AI 助手通过固定的、可校验的命令调整 Mote 桌面外观与行为，而不是猜测配置文件格式或执行任意脚本。遵守 [Mote Grid 交互规范](grid-desktop.md) 与 [ADR 0001](decisions/0001-arch-baseline.md)（无常驻服务、事件驱动、不新增第二套数据源）。

## 1. 问题

其他发行版中用户会让 AI“分析我适合哪个桌面 shell，要高自定义、不要侵入式”。如果桌面配置散落在 `labwc/rc.xml`、`ironbar`、`fuzzel`、`foot`、`mako` 等多个文件中：

- AI 或用户只能猜文件路径、键名、允许值和格式，容易写坏配置或写到错误位置；
- 没有校验、没有预览、没有回滚，改完不知道是否需要重启会话；
- GUI（mote-settings）、CLI、AI 各自实现一套读写逻辑，容易漂移。

固定 CLI 可以解决的是**配置类操作**；它不能也不应该替代包事务与会话切换。

## 2. 边界：什么适合用 CLI，什么不适合

| 类别 | 例子 | 适合 `mote config` | 说明 |
| --- | --- | --- | --- |
| 用户级外观/偏好 | 明暗、强调色、减少动画、启动器、终端字体、壁纸 | 是 | 有明确 schema 与用户配置文件；改完提示重登或重启组件 |
| 用户级组件配置 | 面板布局、通知、快捷键（用户文件） | 渐进支持 | 需要适配器写官方格式并校验，不覆盖未知内容 |
| 只读能力探测 | 当前会话、合成器、面板、启动器、配置路径 | 是 | `mote info --json`，供 AI 先理解环境再给建议 |
| 系统级设置 | 网络、显示输出、电源模式、用户管理、系统服务 | 仅显式白名单 + 授权 | 走 NetworkManager/powerprofiles/output 工具与 polkit；`boot.splash` 是首个实现项：`mote-config` 只读预览，写入经 `pkexec /usr/bin/mote-system-config` |
| 安装/卸载/切换桌面 shell | 换面板、换启动器、换合成器 | 否 | 属于 pacman 包事务与会话入口；须用户确认，不得被 AI 静默替换 |

即：**“桌面 shell 选择”不是配置文件改写**；Mote 当前基线是 Labwc + Ironbar + fuzzel + mako + foot，固定 CLI 应先服务“在基线内高自定义”，不要在配置接口里隐藏包管理或切换会话。

## 3. 设计原则

1. **配置文件的单一事实来源不变**：`$XDG_CONFIG_HOME`（默认 `~/.config`）下的文件仍是真相；CLI 是类型化适配器，不建独立数据库、不常驻守护进程。
2. **和手动改文件等价且更安全**：所有写入都解析为对应文件的标准格式；保留未识别键/注释（或明确拒绝覆盖），原子写入（同目录临时文件 + rename），权限 0600，写前备份可 `reset`。
3. **可发现**：`mote config schema --json` 输出键、类型、枚举、默认值、当前值、来源文件、是否需要重登/重启、是否需特权、说明（中英）；AI 先查 schema 再改。
4. **先验证再应用**：`--dry-run` 输出将写入的文件路径与 diff；`get/list` 可 `--json`；失败返回非零退出码和结构化错误。
5. **权限最小化**：只允许修改当前用户配置；不读取/写入系统配置与秘密；永远不要求 root，不拼接 shell 命令，不执行用户输入。
6. **与 GUI 共用库**：把配置模型抽成共享 Rust crate（`mote-style` 现有 `appearance` 读写可扩展），mote-settings、mote-shell、mote-launcher 和 CLI 共用同一解析/校验/写入实现，避免漂移。
7. **生效语义明确**：组件在进程启动时读取配置；CLI 返回 `reload: none|component|session` 提示，不擅自杀进程；可选 `--reload` 只重启已知用户服务（如 `systemctl --user restart ironbar.service`），默认关闭。

## 4. 命令（第一版已实现）

```text
mote-config info [--json]                 # 会话/桌面/配置路径/启动器可用性与当前值
mote-config schema [--json]               # 可配置键、枚举、默认值、当前值、文件与生效提示
mote-config list [--json]                 # 当前值
mote-config get <key> [--json]            # 单键读取
mote-config set <key>=<value>... [--dry-run] [--json]
mote-config unset <key>... [--dry-run] [--json]   # 回到默认（删除该键/启动器文件）
mote-config validate                      # 校验现有文件；不修改
mote-config diff                          # 当前值 vs 默认值
mote-config build-receipt [--json]        # 读取 /usr/share/mote/build-receipt.json，用包公钥环 /usr/share/pacman/keyrings/mote-receipt.gpg 验签并展示构建来源
```

`--reload` 自动重启组件尚未实现；`set`/`unset` 只返回 `reload: relogin|next-launch|reboot|wallpaper|none` 提示。`wallpaper.*` 修改后由 `mote-wallpaper apply` 显式切换当前会话（无守护进程）。`bar.provider` 写入 `$XDG_CONFIG_HOME/mote/bar`，默认 `mote-shell`（缺失/崩溃自动回退 Ironbar），也可显式设为 `ironbar`；设置 `mote-shell` 需要它在 PATH 中；`mote-session-control apply` 重启 `mote-bar.service` 时生效。`screensaver.*` 由 `mote-idle` 在下次登录启动 `swayidle` 时读取；关闭屏保不会关闭 `swaylock` 空闲锁屏。`validate` 目前只校验本地文件，不接受任意路径参数。

首批键（均有现成实现或明确来源）：

| 键 | 来源文件 | 允许值/说明 | 生效 |
| --- | --- | --- | --- |
| `appearance.mode` | `mote/appearance` | `light`、`dark` | 新启动的 Mote 组件 / 重登 |
| `appearance.accent` | `mote/appearance` | `iris`、`ocean`、`mono`、`amber`、`rose`、`mint` | 同上 |
| `appearance.motion` | `mote/appearance` | `normal`、`reduced` | 同上 |
| `launcher.program` | `mote/launcher` | `auto`、`fuzzel`、`mote-launcher` | 下次打开启动器 |
| `bar.provider` | `mote/bar` | `mote-shell`（默认原生 CPUI 顶栏，需可执行文件）、`ironbar`（回退/手动选择） | 重登或 `mote-session-control apply` 重启 bar；mote-shell 缺失/反复崩溃自动回退 Ironbar |
| `wallpaper.image` | `mote/wallpaper` | 绝对路径 PNG/JPEG（保存前校验可读与文件头） | `mote-wallpaper apply`（保存后立即） |
| `wallpaper.mode` | `mote/wallpaper` | `fill`、`fit`、`stretch`、`center`、`tile` | 同上 |
| `wallpaper.color` | `mote/wallpaper` | 六位十六进制 `RRGGBB`（无壁纸时底色） | 同上 |
| `screensaver.enabled` | `mote/screensaver` | `on`、`off`（默认 `on`；关闭只停 Mote Grid 屏保动画，不关闭锁屏） | 重登（`mote-idle` 读取） |
| `screensaver.timeout` | `mote/screensaver` | 整数秒，30–86400（默认 300；须小于 `lock_timeout`） | 同上 |
| `screensaver.lock_timeout` | `mote/screensaver` | 整数秒，60–86400（默认 600；须大于 `timeout`） | 同上 |
| `boot.splash`（系统级） | `/boot/loader/entries/mote-linux*.conf` | `on`、`off`；关闭时移除 `splash`、加入 `plymouth.enable=0`，不改 `quiet` 与 rescue/其他系统入口 | 重启；写入需 `pkexec` 授权（助手 `mote-system-config`），写前备份 `.bak` |
| `login.theme`（系统级） | `/etc/greetd/config.toml` | `mote`（默认 Mote Grid 主题/边框标题/问候语）、`classic`（经典 tuigreet）；只改 `[default_session]` command，保留其他参数/注释 | 下次注销/重启登录；写入需 `pkexec` 授权，写前备份 `.bak` |
| `login.remember`（系统级） | `/etc/greetd/config.toml` | `on`、`off`（默认 `on`）；控制 `tuigreet --remember` | 同上 |
| `login.asterisks`（系统级） | `/etc/greetd/config.toml` | `on`、`off`（默认 `on`）；控制 `tuigreet --asterisks` 密码星号反馈 | 同上 |
| `launcher.favorites`（只读先做） | `mote-launcher/favorites` | 桌面 ID 列表 | 下次打开 |
| `shortcuts.*`（只读先做） | `labwc/rc.xml` | 当前显式绑定；写回需 XML 适配器与重登 | 重登 |

面板（Ironbar JSON）与终端/通知配置格式复杂、可能含用户自定义内容，作为后续适配器逐项评审；在适配器完成前 CLI 只读展示，不直接改第三方通用文件。

### 4.1 隔离预览：`mote-preview`

AI 用 Bash 直接启动面板、壁纸或合成器时，容易把预览 bar 挂到当前 Wayland 会话上（与现有 Ironbar 出现两个 bar），或让前台进程依赖终端常驻；进程退出后也缺少恢复线索。`mote-preview` 把“预览权限”做成一次性、系统拥有的命令，不依赖提示词约束：

```text
mote-preview [--out FILE] [--wait SECONDS] [--set key=value]...
```

- **完全隔离**：在临时 `XDG_RUNTIME_DIR` / `XDG_CONFIG_HOME` 下启动 `WLR_BACKENDS=headless` 的私有 labwc，使用私有 `WAYLAND_DISPLAY`；可用的 `dbus-run-session` 会提供私有会话总线。它不调用 `systemctl --user`，不连接当前合成器，也不会在当前会话新增 bar。
- **不写用户配置**：只把 `$XDG_CONFIG_HOME/mote` 与 `$XDG_CONFIG_HOME/ironbar` 复制到临时目录。`--set` 只在临时副本中经 `mote-config set` 应用，限 `appearance.*`、`wallpaper.*`、`launcher.program`；`boot.splash` 等系统键与换行值直接拒绝。
- **一次性截图**：在该私有会话中启动 `mote-wallpaper apply`（一个 swaybg）和一个 Ironbar，等待 Ironbar IPC 就绪后 `grim` 截图，随后终止 labwc/swaybg/ironbar 并删除临时目录，打印 `wrote <FILE>`。命令返回后终端或 AI shell 可以直接关闭，不留下常驻进程。
- **范围与限制**：headless 输出为 1280×720；截图覆盖壁纸与 Mote Grid 顶栏（默认 `position: top`、42px、深色直角样式）。`--set appearance.accent/mode` 等会被校验并写入临时配置，但 Ironbar 顶栏不读取 CPUI 外观；设置中心外观预览仍用 `mote-settings --preview`，锁屏动画预览用 `mote-screensaver --preview FILE`。缺少 `ironbar` 时只渲染壁纸并警告；缺少 `labwc`/`grim` 时失败退出。
- **权限边界**：这属于“只读预览权限”，不等于修改当前会话或恢复故障的权限；实际应用仍由 `mote-config` + 用户明确操作（如 `mote-wallpaper apply`、下次登录读取屏保配置）完成。它是隔离预览，不是安全锁屏或系统验收替代品。
- **验证**：`tests/desktop/session-scripts` 静态检查隔离约束、参数拒绝和 Ironbar 默认配置；真实 Arch + labwc/ironbar 隔离 VM 已验证截图输出、用户配置不变、无残留进程，以及 `--set` 只写临时目录。

### 4.2 当前会话应用与恢复：`mote-session-control`、`mote-bar.service`、`mote-idle.service`

预览之外，当前会话的“应用权限”和“恢复权限”由系统拥有的 systemd user 单元与固定 CLI 承担，避免终端前台 bar 随 shell 退出、重复 Ironbar 占位或配置改坏后无从恢复：

```text
mote-bar.service       # systemd --user 持有 /usr/bin/mote-bar；唯一顶栏所有者
mote-idle.service      # systemd --user 持有 /usr/bin/mote-idle（swayidle）
mote-session-control status [--json]
mote-session-control apply [--no-wallpaper] [--no-idle] [--json]
mote-session-control recover [--dry-run] [--json]
mote-session-control snapshot [--if-missing] [--quiet] [--json]
```

- **单一 bar 所有者**：`mote-session-startup` 优先停止旧 `ironbar.service` 并启动 `mote-bar.service`（unit `Conflicts=ironbar.service`、`PartOf=graphical-session.target`、`ConditionEnvironment=WAYLAND_DISPLAY`）。`mote-bar` 用 `$XDG_RUNTIME_DIR/mote-session/bar.lock` 保证只有一个实例，真正进程由 systemd 持有，终端退出不结束它。默认启动原生 CPUI 顶栏 `mote-shell --panel`；`mote-shell` 缺失、退出或反复崩溃时回退 Ironbar，也可通过 `mote-config set bar.provider=ironbar` 显式换回。Ironbar 启动前先运行 `ironbar --validate-config`；状态写入 `$XDG_RUNTIME_DIR/mote-session/bar.state`（`starting|normal|fallback|failed|stopped`、provider、pid、reason）。
- **限次重启与简化 fallback**：正常配置在 30 秒窗口内失败 3 次（或校验失败）即切换到最小 fallback 配置 `/usr/share/mote/config/ironbar/fallback.json` + `fallback.css`（仅 Mote 菜单与时钟，不依赖可选模块）；fallback 也连续失败则标记 `failed` 并退出，由 systemd `StartLimitBurst` 限制总重启次数。会话仍保留 Labwc 键盘入口、终端和注销。
- **`apply` 语义**：先校验用户配置白名单：`mote-config validate`（存在时）、用户 `ironbar/config.json`（`ironbar --validate-config`）、用户 `foot/foot.ini`（`foot --check-config`）、用户 `fuzzel/fuzzel.ini`（`fuzzel --check-config`，对应工具已安装时）；停止旧 `ironbar.service`、当前 `mote-bar.service` 以及同一 `WAYLAND_DISPLAY`/`XDG_RUNTIME_DIR` 下的重复 `ironbar` 进程；启动 `mote-bar.service` 并等待状态为 `normal`。若启动失败或进入 `fallback`，自动从 last-good 快照回滚配置（当前坏配置先备份）并重试；成功后重新应用壁纸（`mote-wallpaper apply`）并重启 `mote-idle.service`（屏保超时/锁屏时间可即时生效），最后更新 last-good 快照。默认不触碰 `boot.splash`、系统服务或其它用户配置。
- **自动快照与 `recover`**：首次正常启动（`snapshot --if-missing`）与每次成功 `apply` 会把用户配置白名单（`mote`、`ironbar`、`labwc`、`fuzzel`、`foot`、`mako`、`fcitx5`）保存到 `${XDG_STATE_HOME:-~/.local/state}/mote/session/last-good/`（`format=2` manifest 记录时间戳、来源与每个目录是否存在；旧版仅 `mote`/`ironbar` 的快照仍可恢复）。`recover --dry-run` 只显示计划；实际恢复前把当前白名单配置完整备份到 `.../backups/<label>-<timestamp>/`，按快照恢复目录集合（快照中不存在的白名单目录会从用户配置中移除，但保留在备份中），并回读执行同一组配置校验；校验失败自动还原刚备份的当前配置。恢复后重新启动 bar、壁纸与 idle。
- **状态与重复检测**：`status [--json]` 报告 active Mote session owner（`owner_pid`/`owner_session_id`/`owner_active`）、bar unit/provider/模式/PID、idle unit、壁纸 PID、配置校验、last-good 时间戳，以及当前 Wayland 会话中同用户 `ironbar` 进程数量（`duplicate_bar`）。`apply`/`recover` 会清理当前会话的重复 Ironbar；不会终止其它用户或其它 Wayland display 的进程。
- **每用户单活动会话（D3 方案 A）**：`mote-session` 在启动 labwc 前取得 `$XDG_RUNTIME_DIR/mote-session/owner` owner 锁；第二个并发 Mote 会话被拒绝并记录在 `refused.log`，不杀已有会话；owner 退出后下一次登录清理 stale 记录。`mote-session-startup` 验证 owner token，非 owner 会话不启动 Mote 角色。
- **权限边界**：这是“当前用户会话应用/恢复权限”：只读写当前用户 XDG 配置白名单（`mote`、`ironbar`、`labwc`、`fuzzel`、`foot`、`mako`、`fcitx5`）及 `mote-bar.service`/`mote-idle.service` 两个已知用户单元，不要求 root、不调用 polkit、不改包/合成器/认证/引导、不修改 `/boot`。`mote-session-startup` 在已有 mako/mako.service、polkit-gnome 代理、fcitx5 或 swayidle 进程时不重复启动；`mote-idle` 自身也检查已有 swayidle；每用户只允许一个活动 Mote 会话 owner（D3 方案 A）。AI 不应直接 `systemctl --user restart ironbar.service`、在终端前台启动 bar 或手动杀 bar；应调用 `mote-session-control apply/recover/status`。
- **验证**：`tests/desktop/session-scripts` 含 stub 测试（正常启动、崩溃 3 次进 fallback、非法配置 fallback、snapshot/apply/失败回滚/recover/status JSON、参数与隔离静态检查）；真实 Arch + systemd --user + headless labwc + Ironbar 0.19.1 VM 已实测单会话 owner/第二会话拒绝、bar/swaybg/swayidle 状态、7 项白名单 recover 与备份、真实 foot/fuzzel/ironbar 校验拒绝、重复 provider 防护、模板补种和升级 `.pacnew`/用户配置保留，见 [evidence/session-ownership](evidence/session-ownership/README.md)。

### 4.3 区域设置、中文输入与用户目录：`mote-userdirs`、`mote-session`

- **会话 locale**：`mote-session` 在 exec labwc 前读取 `/etc/locale.conf` 中的 `LANG`/`LANGUAGE`/`LC_*` 并导出；`mote-session-startup` 将同一组变量 `import-environment` 到 systemd user manager 与 D-Bus 激活环境。修复前 `/etc/locale.conf` 即便写着 `zh_CN.UTF-8`，会话子进程也可能拿不到 `LANG`，导致界面、用户目录与 fcitx 落到 `C`/英文。
- **中文输入法**：`mote-session` 包只提供 `/usr/share/mote/config/fcitx5/profile` 模板（`DefaultIM=pinyin`，含 `keyboard-us` + `pinyin`），不再双写 `/etc/skel`；`mote-session-startup` 在首次 Mote 会话启动时为缺失 profile 的用户从模板补种，中文 locale 下检测到仅含默认 `keyboard-us` 的自动生成 profile 时先备份为 `profile.before-mote` 再补拼音；已有自定义 profile 不覆盖。
- **初始用户目录**：安装器在 `locale-gen` 之后以目标用户、目标 `LANG`/`LC_ALL` 调用 `mote-userdirs init --quiet`（旧镜像缺该命令时回退 `xdg-user-dirs-update --force`），在第一次登录前就按语言创建 `桌面`/`文档`/`下载` 等；`mote-session-startup` 也会对已有用户执行 `mote-userdirs init --quiet`，但仅在缺失配置时创建。
- **换语言不自动改名**：`mote-userdirs init` 发现 `$XDG_CONFIG_HOME/user-dirs.dirs` 已存在时只补齐缺失目录，不改写路径，因此系统语言切换后不会自动生成第二套目录或移动旧文件。工具状态在 `${XDG_STATE_HOME:-~/.local/state}/mote/userdirs`。
- **显式迁移**：`mote-userdirs migrate --to zh_CN.UTF-8|en_US.UTF-8 [--dry-run] [--no-symlink] [--json]` 先输出计划并检查冲突（目标已存在且非空、旧路径是软链接、路径不在 `$HOME` 下等都会拒绝且零修改）；确认后移动目录，默认把旧英文路径保留为兼容软链接，并原子更新 `user-dirs.dirs`/`user-dirs.locale`。备份与 manifest 保存于状态目录；`mote-userdirs rollback [--dry-run]` 可恢复目录和配置。`mote-userdirs status [--json]` 只读显示有效 locale、记录 locale 和每个目录是否存在。
- **权限与安全边界**：`mote-userdirs` 只处理当前用户 `$HOME` 与 `$XDG_CONFIG_HOME/user-dirs.dirs`/`user-dirs.locale`，不写 `/etc`、不调用 sudo、不删除非空目录；已有非空目标目录一律视为冲突。截图与实测记录见 [evidence/locale-zh](evidence/locale-zh/README.md)。

## 5. AI 使用流程

1. `mote info --json` + `mote config schema --json`：确认当前会话与可配置范围；
2. 给出建议和将要修改的键；
3. 对每个改动执行 `mote config set ... --dry-run` 展示 diff；
4. 需要看实际效果时运行隔离预览 `mote-preview --out "$XDG_RUNTIME_DIR/mote-preview.png" --set wallpaper.image=... --set wallpaper.mode=...`，不要在当前会话手动启动第二个 Ironbar/面板或前台 labwc；
5. 用户确认后执行 `mote config set ...` 并读回校验；再运行 `mote-session-control apply --json` 把配置应用到当前会话（其内部会处理单一 bar、壁纸和 `mote-idle.service`，失败自动回滚）；需要恢复时先 `mote-session-control recover --dry-run` 再执行 `recover`；
6. 告知生效条件（重启面板/启动器、壁纸 helper 应用或重新登录）；`boot.splash` 仍需重启，`mote-session-control` 不碰系统级引导。

AI 不应：执行任意 shell、直接编辑 XML/JSON 后不管格式、尝试安装/卸载 shell 或修改系统服务、直接启动/重启/杀死 bar 或用户单元；需要这些能力时使用 `mote-session-control`，其它系统变更转交软件中心/polkit 流程并等待用户确认。

## 6. 落地顺序

1. ✅ 2026-12-18：在 `components/mote-settings/src/bin/mote-config.rs` 实现 `mote-config` CLI（复用 `mote-style` 的 `Style`/`Accent` 与 `mote_settings::boot`，无新增依赖），随 `mote-settings` 包安装到 `/usr/bin/mote-config`：
   - `appearance.mode/accent/motion` → `$XDG_CONFIG_HOME/mote/appearance`（写入时保留未知行/注释，写前备份 `.bak`，原子 rename，0600）
   - `launcher.program` → `$XDG_CONFIG_HOME/mote/launcher`（选择 fuzzel/mote-launcher 时检查 PATH 可执行）
   - `boot.splash` → `/boot/loader/entries/mote-linux*.conf`（系统级；关闭时移除 `splash` 并加入 `plymouth.enable=0`，保留 `quiet` 和 rescue/其他系统入口；只修改 `mote-linux*.conf`，写前 `.bak` 备份）；非 root 写入调用 `pkexec /usr/bin/mote-system-config set boot.splash=...`，`--dry-run` 无需授权
   - `info`/`schema`/`list`/`get`/`set`/`unset`/`validate`/`diff`，支持 `--json` 与 `--dry-run`；schema/list 标明 `privileged`/`scope`（user/system）
   - 特权助手：`components/mote-settings/src/bin/mote-system-config.rs`，支持 `get/set boot.splash=on|off` 与 `login.theme/remember/asterisks`（可一次传多个 `key=value`），拒绝非 root 写入；库逻辑与测试在 `src/boot.rs`、`src/greeter.rs`
   - 登录 CLI（同批实现）：`src/greeter.rs` 解析/更新 `/etc/greetd/config.toml` 的 `[default_session] command`，支持 `login.theme=mote|classic`、`login.remember=on|off`、`login.asterisks=on|off`，保留其他 tuigreet 参数和配置注释，写前 `.bak` 备份并原子写入 0644
   - 测试：`components/mote-settings/tests/mote-config-cli.rs`（默认值/schema/info、dry-run、应用、未知键保留与备份、非法值拒绝、启动器可用性、diff）与 `src/boot.rs` 单元测试（只改 Mote 入口、幂等、dry-run、错误路径）
2. ✅ 2026-12-18：壁纸切换接口落地：
   - 共享库 `components/mote-settings/src/wallpaper.rs`：解析/校验/原子写入 `$XDG_CONFIG_HOME/mote/wallpaper`，校验 PNG/JPEG 文件头、模式枚举与 `RRGGBB` 颜色；保留未知行与备份；由 `mote-config` 与设置页共用
   - `mote-config` 新增 `wallpaper.image/mode/color` 键（`schema` 类型 `path`/`enum`/`color`，`reload: wallpaper`）
   - `packages/mote-session/mote-wallpaper` helper：读取配置、只替换 PID 文件记录的自家 `swaybg`，由 `mote-session-startup` 启动；无守护进程/轮询；`tests/desktop/session-scripts` 含 stub `swaybg` 测试
   - 设置中心「壁纸」页：内置 Mote Grid + 6 张 Mote Design 墙纸（1080p PNG，保留 MIT 声明）、CPUI 系统文件选择器（portal/zenity/kdialog）、拖放图片、绝对路径输入、缩放方式、备用底色色板；PNG/JPEG 小图预览；保存调用 `mote-wallpaper apply`，不可读/非 PNG/JPG 拒绝写入；预览与保存分离
   - 渲染器复用 `swaybg`（不新增 `swww`/自研渲染器）；最低标准机器 PSS/空闲 CPU 仍待 Arch/VM 实测
3. ✅ 2026-12-18：屏保配置接口落地：
   - 共享库 `components/mote-settings/src/screensaver.rs`：解析/校验/原子写入 `$XDG_CONFIG_HOME/mote/screensaver`，字段 `enabled=on|off`、`timeout`（30–86400 秒）、`lock_timeout`（60–86400 秒，须大于 `timeout`）；保留未知行、注释、备份与 0600
   - `mote-config` 新增 `screensaver.enabled/timeout/lock_timeout`，`schema` 类型 `enum`/`integer`，`reload: relogin`；`info`/`diff`/`validate` 同步覆盖
   - `packages/mote-session/mote-idle`：读取该配置并 `exec swayidle`，不新增守护进程；`mote-session-startup` 在会话启动时调用；关闭屏保时仍按 `lock_timeout` 交给 `swaylock`；`tests/desktop/session-scripts` 用 stub 验证默认、关闭、非法值与交叉校验回退
4. 待做：让 mote-settings GUI 与 CLI 共用同一外观写入/备份实现（目前 GUI 的 `Style::save()` 仍只写三个键）；
5. 待做：`shortcuts`（只读→受校验写回）与面板/终端/通知适配器；
6. 待做：`mote-config --reload` 自动重启已知用户组件；当前由显式的 `mote-session-control apply`（§4.2）承担受控应用，不默认自动重启；
7. 验收：在隔离 Arch Wayland 会话验证保存/重登、只读目录失败、非法值拒绝、损坏配置不写坏、无 Wayland 时 CLI 仍可查询、所有写入仅限用户配置目录、壁纸 helper 替换/停止与锁屏壁纸、屏保配置与 `mote-idle`/`swayidle`；隔离预览与 `mote-session-control` 已在真实 Arch + systemd --user VM 验证（见 §4.1/§4.2）。
