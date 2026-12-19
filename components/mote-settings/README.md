# Mote Settings · 设置中心

Rust + CPUI 0.4.0，按需运行，不要求常驻服务。与启动器共用相邻的 ../mote-style 源码包，构建时须保留相对目录；不需要额外运行时进程。

![中文界面](tests/snapshots/macos/settings.png)

- 预览：`cargo run --locked -- --preview`。非 Linux 系统强制使用预览数据，应用和撤销仅影响内存。
- 实机：Linux 构建需要 GIO 和 pkg-config，中文显示需 CJK 字体。构建后将 mote-settings 放入 PATH；可选安装 integration/mote-settings.desktop 到标准 applications 目录。不要在已有用户环境中做批量验证。
- 修改下拉框只暂存选择；「撤销更改」放弃未提交的选择。「应用」逐项更新当前用户关联并回读检查，失败项单独报告，不回滚其他已成功项。HTTP 与 HTTPS 可分别设置，文件夹使用 inode/directory，不接管 FileManager1 或桌面 Portal。
- 顶栏启动器选择保存在 `$XDG_CONFIG_HOME/mote/launcher`（默认 `~/.config/mote/launcher`）。只列出可执行的 Mote Launcher、Fuzzel 和自动选择；自动模式优先 Fuzzel，`mote-launcher` 为可选回退。显式 MOTE_LAUNCHER 覆盖偏好；面板在下次点击时重新读取。不会改 Labwc 快捷键或卸载应用。
- 在隔离的 Arch Wayland 会话验证：记录原关联、切换并实际打开文件和链接、注销重登、手动恢复原值。检查启动器缺失、配置目录只读、环境变量覆盖和 GIO 回读不一致。
- 配置 CLI：同包安装 `/usr/bin/mote-config`，供用户与 AI 通过固定命令读写配置（不建数据库、无守护进程）：`mote-config info|schema|list|get|set|unset|validate|diff`，支持 `--json` 与 `--dry-run`。当前覆盖 `appearance.mode/accent/motion`（`$XDG_CONFIG_HOME/mote/appearance`）、`launcher.program`（`$XDG_CONFIG_HOME/mote/launcher`）、`bar.provider`（`$XDG_CONFIG_HOME/mote/bar`，默认 `mote-shell`，可设 `ironbar`）、`wallpaper.image/mode/color`（`$XDG_CONFIG_HOME/mote/wallpaper`）、`screensaver.enabled/timeout/lock_timeout`（`$XDG_CONFIG_HOME/mote/screensaver`）与系统级 `boot.splash`（`/boot/loader/entries/mote-linux*.conf`，关闭时移除 `splash` 并加入 `plymouth.enable=0`，重启生效）、`login.theme/remember/asterisks`（`/etc/greetd/config.toml`，`theme` 为 `mote|classic`，默认 `mote`/`on`/`on`，保留未管理的命令行参数和配置注释、写前备份 `.bak`，下次注销/重启生效）。用户文件写入保留未知行、写前备份 `.bak`、原子 rename、权限 0600；`wallpaper` 的模型/校验/写入由 `src/wallpaper.rs` 与设置页共用，屏保配置模型/校验/写入在 `src/screensaver.rs`，由 `mote-idle` 在下次登录时读取；`boot.splash` 与 `login.*` 写入需经 `pkexec /usr/bin/mote-system-config` 授权（同包安装），分别只改 Mote 启动入口和 `/etc/greetd/config.toml` 的 `[default_session]` command，不碰 rescue 或其他系统。`set launcher.program=fuzzel|mote-launcher` 要求对应可执行文件在 PATH；`set bar.provider=mote-shell` 同样要求 `mote-shell` 在 PATH，`mote-bar` 缺失或反复崩溃回退 Ironbar；壁纸路径须为可读的绝对路径 PNG/JPEG，保存后由 `mote-wallpaper apply` 显式切换当前会话（无守护进程）；`reload` 仅返回 `relogin`/`next-launch`/`reboot`/`wallpaper` 提示，不自动重启组件。设计与后续键见 [桌面配置的标准 CLI 接口](../../docs/desktop-config-cli.md)。

## 页面与权限

左栏搜索匹配页面和关键词，输入「内存」「截图」「深色」或「CPU」后按 Enter 导航，Esc 清空搜索。输入法候选确认与跳转分开。各页独立提交，关闭不自动保存。

| 页面 | 数据源及范围 |
| --- | --- |
| 默认应用 | GIO 与顶栏启动器偏好，见上 |
| [外观](tests/snapshots/macos/dark.png) | 立即预览、保存或撤销明暗、强调色、减少动画。保存至 XDG 配置目录 mote/appearance，影响本程序、下次打开的启动器与控制中心、新启动的实验顶栏。详见 [共享外观合同](../mote-style/README.md)。不是全局 GTK 或 Labwc 主题 |
| 壁纸 | 内置 Mote Grid 与六张 Mote Design 壁纸按钮、系统文件选择器（CPUI FileDialog，Linux 走 portal/zenity/kdialog）、拖入图片或手动输入绝对路径 PNG/JPEG；PNG/JPEG 小图可预览，选择缩放方式与备用底色；保存到 `$XDG_CONFIG_HOME/mote/wallpaper` 并调用 `mote-wallpaper apply` 立即切换当前会话，无守护进程；仅在本次会话应用失败时保留已保存配置并提示下次登录生效 |
| [显示器](tests/snapshots/macos/display.png) | CPUI 会话报告的屏幕尺寸及缩放，预览可模拟缩放；Linux 可按需打开可选的 `/usr/bin/wdisplays`，本程序不直接应用输出配置 |
| [快捷键](tests/snapshots/macos/keys.png) | 依次检查 XDG_CONFIG_HOME 和 XDG_CONFIG_DIRS 中的 labwc/rc.xml，只列第一个文件显式声明的绑定；不展开默认、包含文件或自定义命令参数。预览可调整组合键并检测重复，离开页面丢弃未应用的选择；实机仍只读 |
| [电源管理](tests/snapshots/macos/power.png) | 只提供 powerprofilesctl 报告的模式，异步执行并回读；真实修改可能影响整机。服务不可用时不自动安装，不切换内核 |
| [系统性能](tests/snapshots/macos/performance.png) | Linux 内存使用估算为 MemTotal − MemAvailable；另列进程可用并行度、系统负载与 CPU 0 调频策略。进入页面或手动刷新才读取 |
| [关于系统](tests/snapshots/macos/about.png) | os-release、内核版本、架构、会话类型；不显示主机名或机器标识 |

所有快照均取自预览，不能用作性能数据。测试：cargo test --locked；macOS 上可追加 -- --include-ignored 对比界面快照。真实 Linux 仍需在隔离会话复核 GIO、用户配置写入和权限拒绝、多屏缩放与电源服务。
