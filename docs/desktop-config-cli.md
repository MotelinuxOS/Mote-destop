# 桌面配置的标准 CLI 接口（提案）

状态：**第一版已实现**（2026-12-18）：`mote-config` CLI 随 `mote-settings` 包安装，覆盖 `appearance.*`、`launcher.program`、`boot.splash`、`wallpaper.*` 与 `screensaver.*`、`info`/`schema`/`list`/`get`/`set`/`unset`/`validate`/`diff`，含集成测试；其余键与 GUI 共用库为后续提案。目标：让用户和 AI 助手通过固定的、可校验的命令调整 Mote 桌面外观与行为，而不是猜测配置文件格式或执行任意脚本。遵守 [Mote Grid 交互规范](grid-desktop.md) 与 [ADR 0001](decisions/0001-arch-baseline.md)（无常驻服务、事件驱动、不新增第二套数据源）。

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
mote-config build-receipt [--json]        # 读取 /usr/share/mote/build-receipt.json，用离线公钥环验签并展示构建来源
```

`--reload` 自动重启组件尚未实现；`set`/`unset` 只返回 `reload: relogin|next-launch|reboot|wallpaper|none` 提示。`wallpaper.*` 修改后由 `mote-wallpaper apply` 显式切换当前会话（无守护进程）。`screensaver.*` 由 `mote-idle` 在下次登录启动 `swayidle` 时读取；关闭屏保不会关闭 `swaylock` 空闲锁屏。`validate` 目前只校验本地文件，不接受任意路径参数。

首批键（均有现成实现或明确来源）：

| 键 | 来源文件 | 允许值/说明 | 生效 |
| --- | --- | --- | --- |
| `appearance.mode` | `mote/appearance` | `light`、`dark` | 新启动的 Mote 组件 / 重登 |
| `appearance.accent` | `mote/appearance` | `iris`、`ocean`、`mono`、`amber`、`rose`、`mint` | 同上 |
| `appearance.motion` | `mote/appearance` | `normal`、`reduced` | 同上 |
| `launcher.program` | `mote/launcher` | `auto`、`fuzzel`、`mote-launcher` | 下次打开启动器 |
| `wallpaper.image` | `mote/wallpaper` | 绝对路径 PNG/JPEG（保存前校验可读与文件头） | `mote-wallpaper apply`（保存后立即） |
| `wallpaper.mode` | `mote/wallpaper` | `fill`、`fit`、`stretch`、`center`、`tile` | 同上 |
| `wallpaper.color` | `mote/wallpaper` | 六位十六进制 `RRGGBB`（无壁纸时底色） | 同上 |
| `screensaver.enabled` | `mote/screensaver` | `on`、`off`（默认 `on`；关闭只停 Mote Grid 屏保动画，不关闭锁屏） | 重登（`mote-idle` 读取） |
| `screensaver.timeout` | `mote/screensaver` | 整数秒，30–86400（默认 300；须小于 `lock_timeout`） | 同上 |
| `screensaver.lock_timeout` | `mote/screensaver` | 整数秒，60–86400（默认 600；须大于 `timeout`） | 同上 |
| `boot.splash`（系统级） | `/boot/loader/entries/mote-linux*.conf` | `on`、`off`；关闭时移除 `splash`、加入 `plymouth.enable=0`，不改 `quiet` 与 rescue/其他系统入口 | 重启；写入需 `pkexec` 授权（助手 `mote-system-config`），写前备份 `.bak` |
| `launcher.favorites`（只读先做） | `mote-launcher/favorites` | 桌面 ID 列表 | 下次打开 |
| `shortcuts.*`（只读先做） | `labwc/rc.xml` | 当前显式绑定；写回需 XML 适配器与重登 | 重登 |

面板（Ironbar JSON）与终端/通知配置格式复杂、可能含用户自定义内容，作为后续适配器逐项评审；在适配器完成前 CLI 只读展示，不直接改第三方通用文件。

## 5. AI 使用流程

1. `mote info --json` + `mote config schema --json`：确认当前会话与可配置范围；
2. 给出建议和将要修改的键；
3. 对每个改动执行 `mote config set ... --dry-run` 展示 diff；
4. 用户确认后执行 `mote config set ...` 并读回校验；`wallpaper.*` 再显式执行 `mote-wallpaper apply`（或由设置页保存时调用）；
5. 告知生效条件（重启面板/启动器、壁纸 helper 应用或重新登录）。

AI 不应：执行任意 shell、直接编辑 XML/JSON 后不管格式、尝试安装/卸载 shell 或修改系统服务；需要这些能力时转交软件中心/polkit 流程并等待用户确认。

## 6. 落地顺序

1. ✅ 2026-12-18：在 `components/mote-settings/src/bin/mote-config.rs` 实现 `mote-config` CLI（复用 `mote-style` 的 `Style`/`Accent` 与 `mote_settings::boot`，无新增依赖），随 `mote-settings` 包安装到 `/usr/bin/mote-config`：
   - `appearance.mode/accent/motion` → `$XDG_CONFIG_HOME/mote/appearance`（写入时保留未知行/注释，写前备份 `.bak`，原子 rename，0600）
   - `launcher.program` → `$XDG_CONFIG_HOME/mote/launcher`（选择 fuzzel/mote-launcher 时检查 PATH 可执行）
   - `boot.splash` → `/boot/loader/entries/mote-linux*.conf`（系统级；关闭时移除 `splash` 并加入 `plymouth.enable=0`，保留 `quiet` 和 rescue/其他系统入口；只修改 `mote-linux*.conf`，写前 `.bak` 备份）；非 root 写入调用 `pkexec /usr/bin/mote-system-config set boot.splash=...`，`--dry-run` 无需授权
   - `info`/`schema`/`list`/`get`/`set`/`unset`/`validate`/`diff`，支持 `--json` 与 `--dry-run`；schema/list 标明 `privileged`/`scope`（user/system）
   - 特权助手：`components/mote-settings/src/bin/mote-system-config.rs`，仅支持 `get/set boot.splash=on|off`，拒绝非 root 写入；库逻辑与测试在 `src/boot.rs`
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
6. 待做：`--reload` 显式重启已知用户组件；不默认启用；
7. 验收：在隔离 Arch Wayland 会话验证保存/重登、只读目录失败、非法值拒绝、损坏配置不写坏、无 Wayland 时 CLI 仍可查询、所有写入仅限用户配置目录、壁纸 helper 替换/停止与锁屏壁纸、屏保配置与 `mote-idle`/`swayidle`（当前在开发机通过 CLI/设置/helper/stub 测试，尚未在 Arch 实机验收）。
