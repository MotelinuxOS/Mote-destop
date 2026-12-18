# Mote Desktop

> [整机实施与验收路线：0.1.0-preview.1 至日用](docs/system/README.md)。接手任务先对照阶段与用例；旧路线的联网优先和阶段停点不再适用。

> 安装目标以 [ADR 0003：Live USB 默认离线部署](docs/decisions/0003-offline-install.md) 为准。强制联网仅属旧流程，离线后端尚未验收。

Mote 的目标是交付可安装、可更新、可恢复的完整 Linux 发行版，提供低内存、低功耗、快速响应的 Wayland 桌面。已选定 Arch Linux Minimal 为唯一发行底座，尚处于规划阶段。

- [Mote Grid 离线交互桌面](design/Mote-Grid.html) · [桌面设计规范、原生组件移交与验收](docs/grid-desktop.md)
- [发行版总体架构与实施计划](docs/distribution-architecture.md) · 原生 Arch 衍生模式下的 D0–D5 路线
- [首次可体验预览版与最小滚动更新](docs/system/first-experience.md) · 先做出可安装、可 `pacman -Syu` 更新的最小预览
- [ADR 0001：Arch 基线决策](docs/decisions/0001-arch-baseline.md) · 决策、已核实事实与待确认问题
- [ADR 0002：可替换桌面与图形安装](docs/decisions/0002-desktop-installer.md) · [桌面和安装向导概念预览](design/index.html)
- [Arch 软件包清单](docs/arch-package-manifest.md) · 最小系统/桌面/可选包（官方包名已核实）
- [系统服务](docs/system-services.md) · 最小 system/user 服务、启动链路与 Portal 路由
- [性能指标与基准方法](docs/performance-budget.md) · 可复现测量与待填预算表
- [构建、安装、更新与恢复](docs/build-and-release.md) · Archiso profile、GitHub Actions、安装器与 D1 清单
- [ADR 0005：GitHub 主源、GitCode 只读镜像与用户更新](docs/decisions/0005-gitcode-mirror.md) · [发行镜像与用户更新操作手册](docs/release-mirror.md) · [ADR 0006：离线清单签名与密钥管理](docs/decisions/0006-release-signing.md)（GitCode 首次导入完成，自动同步未开启）
- [ADR 0007：可选本地构建来源与 GitHub/AUR 导入边界](docs/decisions/0007-local-build-sources.md) · 本地清单 `motectl local`（只读首版，与 catalog 解耦）
- [Flea CPUI 迁移与验收计划](docs/cpui-frontend-parity-checklist.md) · 独立推进，不阻塞底座验证
- [Mote 品牌包与 Fastfetch](branding/README.md) · 预览、打包与发行版接入
- [Mote 设置中心](components/mote-settings/README.md) · [启动器](components/mote-launcher/README.md) · [顶栏与控制中心](components/mote-shell/README.md) · [安装程序与特权执行器](components/mote-installer/README.md) · [Mote Catalog 与软件中心](../mote-catalog/README.md)
- [桌面组件复用审计](docs/desktop-reuse-audit.md) · 官方仓库现成项目 vs 自研边界（含 HP t628 最低标准参考机）
- [授权边界](docs/licensing.md) · Mote 原创源码可见许可 vs 第三方 MIT/Apache/GPL 组件

## 硬性目标

- **功耗优先**：空闲时 CPU 占用趋近 0，常驻进程不得轮询（禁止定时器轮询状态），只用事件驱动（inotify、Wayland 协议、D-Bus 信号）。
- **内存优先**：不引入 Electron / 常驻 WebView / 重型 shell；界面用原生 Rust 或 GTK4；组件按需启动。
- **兼容性不降级**：集成只走 XDG 标准（xdg-desktop-portal、mimeapps、D-Bus `org.freedesktop.FileManager1`、XDG base dirs）；不破坏Arch 原生包、XWayland 和现有应用。
- **可验证**：每个常驻组件都要有实测基线（idle PSS、idle CPU、首帧/首窗口时间），优化以测量结果为准。

## 组件选型

| 部件 | 选型 | 说明 |
| --- | --- | --- |
| 窗口与显示 | Labwc（上游） | 只管窗口管理；面板、截图、壁纸交给独立客户端 |
| 面板 | Ironbar（官方仓库基线提案） | 原选 yambar 不在 Arch 官方 core/extra 仓库（已核实）；Waybar 为备选，待维护者确认 |
| 启动器 / 通知 / 登录 | fuzzel / mako / greetd + greetd-tuigreet | 独立程序，按需启动；portal 后端为 `xdg-desktop-portal-wlr` / `-gtk` |
| 截图 | grim + slurp + wl-clipboard（`packages/mote-session/mote-screenshot`） | 最小按需组合，无常驻；Print=区域 / W-Print=全屏 |
| 文件管理器 | flea（`components/flea`） | Rust + GPUI，fork 上游后二改适配 labwc/Mote |
| 自研 Wayland UI | gtk4-layer-shell / Smithay Client Toolkit | 后续需要时再引入 |

## 仓库结构

```
components/flea/    flea 的 Mote fork（独立 git 仓库，上游 remote 为 upstream，工作分支 mote）
```

## flea fork 适配状态

已完成：

- `src/gui/legacy.rs`：`legacy::replace()` 在缺少 `HYPRLAND_INSTANCE_SIGNATURE` 时直接跳过旧 QML 窗口迁移，不再调用 `hyprctl` 并在 labwc 下因错误退出（exit 2）。

上游已有、在非 Hyprland / 非 Omarchy 会话下自动降级的行为（已核对）：

- Hyprland 相关功能由会话环境变量守卫：合成器圆角/动画读取、glass tagger、标签页几何、焦点顺序查询、`hyprkeys` 快捷键写入。
- 外观主题在无 `~/.local/state/omarchy` 时回退到 XDG portal Settings（`xdg-desktop-portal`）。
- `flea --default` 中 Omarchy 专属步骤（dock、图标集、udiskie 重启）在 helper 不存在时跳过；omarchy 更新助手缺席时仅提示无法更新。
- 面板 shelf（`shelf/`）是 Quickshell 插件，Mote 面板（Ironbar，提案）不可用。

待办（下一轮）：

- 将 `omarchy-update` + `/usr/bin/pacman` 的自更新路径改为跟随 Arch 原生 `pacman -Syu`/官方仓库（Mote 不建独立系统更新渠道）。
- 核对并适配 Flea 的 `PKGBUILD`，验证 Arch 干净环境构建。
- 移除或重写 `shelf/`（Quickshell）为面板模块（随面板选型确认）。
- 去掉/替换 Omarchy 主题路径与品牌命名（保留兼容回退）。
- 在 labwc 下实测 idle PSS、idle CPU、首窗口时间，并据此继续削减占用。

## 授权范围

本仓库新开发并由项目方持有相应权利的 Mote 原创部分采用 [Mote 自研内容许可 1.0](MOTE-LICENSE.txt)：**源码可见（source available），不是 OSI 认证的开源许可**；企业内部部署免费，商业预装、销售、付费分发须另行授权。第三方组件、独立子项目、旧版和单独声明的内容以其自身许可为准（例如 Flea 为 MIT、CPUI 为 Apache-2.0、Arch 包按其上游许可）。不得把 Mote 许可的附加限制施加到 GPL 或其他第三方代码上；发布前逐文件核对并保留第三方声明、NOTICE 与源码义务。完整边界与发布检查见 [授权边界](docs/licensing.md)。
