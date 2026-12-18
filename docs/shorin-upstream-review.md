# Shorin 仓库调研与 Mote 选型建议

日期：2026-12-18。范围：`SHORiN-KiWATA`（及 AUR 中 `shorin-*`、ShorinOS org 引用仓库）公开源码；仅做代码/许可/依赖审查与选型判断，未复制任何代码。结论均为**建议**，采用前需维护者确认。

## 1. 结论摘要

- **不把 `shorin-pac` 直接加入 Mote 默认发行版**：它是 fzf Bash TUI（约 4.8k 行），核心是 pacman + **AUR** + **Flatpak** 安装/卸载，并带 AI AUR 审查与 AI 残留清理；与 Mote 的“仅 Arch 官方仓库、默认不使用 AUR/Flatpak、无独立第三方源、`mote-software` 走原生 pacman/polkit”方向冲突，且为 GPL-3.0-or-later，复制代码会带入 GPL 义务。
- **借鉴其安全/交互设计，在 Mote 内按 Mote 许可独立实现**（首选）：
  1. 卸载后家目录残留清理：先卸载前收集包元数据/desktop/二进制名派生关键词，限定 `~/.config`、`~/.cache`、`~/.local/share/state` 等路径，硬性排除 `.ssh`/`.gnupg`/密钥环/顶层 `Documents` 等，先扫描（只读）再确认，删除前优先 `gio trash`，绝不越过家目录。可在 `mote-software` / 设置中心做成确定性规则实现，默认不依赖 AI。
  2. 事务预检/计划确认：先展示完整依赖变更、构建依赖（若未来有）与孤儿包清理，再由用户确认；与 `docs/system/operations.md` M1 对齐。
  3. 若未来增加“明确标注为第三方的可选来源”审查：可参考其证据包（PKGBUILD/.SRCINFO/提交历史）+ 固定规则定级 + 引用原文核验 + 默认放行仅低风险的设计；但 **AI 不应进入默认路径**，也不在首版支持 AUR。
- **其余 shorin 仓库**：多数适合作为**思路/可选组件候选**，不适合作为基础系统或默认桌面；复用代码前必须解决许可证（部分仓库无 LICENSE 文件）。

## 2. 逐仓库审查

| 仓库 | 许可（核实） | 内容/亮点 | 对 Mote 的建议 |
| --- | --- | --- | --- |
| `SHORiN-KiWATA/shorin-pac`（AUR `shorin-pac-git`） | GPL-3.0-or-later | fzf TUI；pacman/AUR/Flatpak 安装卸载；自建 AUR 依赖解析与 `makepkg` 构建（不依赖 paru/yay）；AUR AI 审查（证据包、引用核验、固定规则定级）；卸载残留扫描/清理（家目录边界、回收站、dry-run/scan）；`pac -u` 升级流程 | **不入默认发行版、不复制代码**；参考残留清理、计划预览、第三方来源风险审查设计，在 `mote-software`/设置/救援中用 Rust/CPUI 自研；保留“仅官方源”策略 |
| `SHORiN-KiWATA/shorin-contrib` | 仓库根未发现 LICENSE（克隆所见） | Arch 工具箱：`system/clean`（缓存/孤儿包/日志/回收站/缩略图/快照清理，支持 `--dry-run` 与确认）、`system/sysup`（官方源与 AUR 分开升级）、`pacman/checkallupdates`（fzf 更新检查+缓存）、`snapshot/quicksave|quickload`（snapper/Btrfs 快速存档恢复）、`system/procusage`、`others/media-info` 等 | **仅研究思路**；未授权不要复制代码。可借鉴 `clean` 的 dry-run/路径来源与安全确认、快照恢复交互（若 Mote 后续本地 Btrfs 恢复方案需要）、更新预检流程 |
| `SHORiN-KiWATA/screenrec-menu` | 仓库根未发现 LICENSE（克隆所见） | Wayland 录屏菜单：fuzzel/wofi/rofi/bemenu/fzf 入口；后端自动回退 gpu-screen-recorder → wl-screenrec → wf-recorder；选区高亮、GIF/WebP 导出、状态 JSON | 思路值得参考（截图/录屏的统一入口、后端回退、选区体验）；**许可证未明，先不采用代码**；Mote 当前只做截图，录屏可在 D 阶段用外部官方工具或 CPUI 重新实现 |
| `SHORiN-KiWATA/wl-longshot` | GPL-3.0 | Rust 滚动截图工具（Wayland） | 可作为后续**独立可选软件包**候选（GPL 分离），不进基础镜像；已有评估见 `screenshot-wl-longshot-assessment.md` |
| `SHORiN-KiWATA/cliphist-tui` | MIT | Rust 剪贴板历史 TUI（fzf + wl-clipboard + cliphist；图片/视频/PDF/文本预览） | 可选组件思路；Mote 尚无剪贴板历史，需先定义锁屏/隐私/会话清理规则（见 `docs/system/desktop.md`），不默认常驻 |
| `SHORiN-KiWATA/linuxqq-wayland-fix`、`linuxqq-clipsync` | MIT | QQ 在 Wayland 下的截屏/共享/剪贴板修复（C/Rust LD_PRELOAD/补丁类） | 仅当兼容性矩阵需要 QQ 时作为**可选兼容补丁**评估；不作为核心依赖，不随默认镜像分发 |
| `SHORiN-KiWATA/shorin-arch-setup` | AGPL-3.0 | 一键 Arch 桌面配置脚本 | **不复制代码**（AGPL 与项目授权/维护模式不匹配）；参考其硬件/字体/输入法默认项与检查清单 |
| `SHORiN-KiWATA/niri`（fork）、`shorin-niri` | niri GPL-3.0；配置仓库未见 LICENSE | Niri 滚动平铺合成器 fork（内置 screencast portal、grid、放大镜、SVG 光标、SHM screencast）；Niri 桌面配置 | Mote 已确定 Labwc，不换合成器；参考 portal/screencast、放大镜/无障碍与光标设置等能力清单，按需在 Labwc 侧实现 |
| `SHORiN-KiWATA/chwd` | GPL-3.0 | Arch 硬件检测与配置工具（上游为 CachyOS chwd 系） | 参考硬件检测/驱动选择清单；Mote 安装器的硬件适配可用官方工具/自有逻辑自研，不直接引入 |
| `SHORiN-KiWATA/Shorin-ArchLinux-Guide` | CC-BY-SA-4.0 | Arch 新手教程（安装、双系统、N 卡、桌面、输入法、游戏等） | 文档参考；不直接并入 Mote 文档（许可不同） |
| `ShorinOS/shorin-fcitx5-config`（AUR 提及） | 待核实 | Fcitx5 + Rime 配置 | 与 Mote 目标包中的 fcitx5 相关，值得另外核查许可后评估是否借鉴输入法默认配置 |
| 其他（`proton-wrapper`、`we-proton`、`wegame-launcher`、`key2touch`、`rime-llm-translator` 等） | 各异/部分未标注 | 游戏、输入法、无障碍等个人工具 | 不进入发行版基线；按用户需求作为可选候选逐项审查许可与安全 |

## 3. 与 Mote 原则的对照

- **官方仓库优先**：Mote 默认只用 Arch 官方 `core`/`extra` 与 Mote 自建已签名包；`shorin-pac` 的 AUR/Flatpak/AI 能力不进入默认路径。
- **极低资源/事件驱动**：`shorin-pac` 启动时拉取 AUR 列表/Flatpak 列表并做缓存与 fzf 交互，不适合默认常驻；Mote 软件中心按需启动、以本机 pacman 数据库为事实源。
- **安全边界**：残留清理必须家目录限域、拒绝符号链接/敏感目录、默认只扫描、删除走回收站；不允许 AI 输出直接触发删除或提权。
- **许可**：`shorin-pac` 为 GPL-3.0-or-later；Mote 自研代码按 `MOTE-LICENSE.txt`，两者不能混写。需要代码时只能作为独立 GPL 包发布并附源码，不得把 GPL 代码并入受限许可模块。

## 4. Mote 内实施进度（2026-12-18）

三项借鉴均按 Mote 许可在 `mote-catalog` 独立实现，未复制 `shorin-pac` 代码：

- **残留清理**（`software/src/leftover.rs`、`software/src/detail.rs`、`software/src/main.rs`）：卸载前用 `pacman -Ql` 收集包名/二进制/desktop ID 关键词；仅扫描家目录顶层与允许目录，拒绝符号链接、受保护目录和越界路径；卸载后展示候选，默认全部不勾选，确认后再次校验并仅用 `gio trash`。CLI 保留 `--leftover-scan <package>`。
- **事务预览与孤儿清理**（`src/lib.rs`、`software/src/detail.rs`、`software/src/main.rs`）：`preview_remove` 用 `pacman -R --recursive --print` 拆分目标包与可清理的孤儿依赖；卸载计划卡片展示孤儿列表，复选框默认不勾选，勾选后执行 `pacman -R --recursive --noconfirm`，不传 `-n` 以保留 `.pacsave`。
- **第三方来源风险提示**（`src/risk.rs`、`src/local.rs`、`src/main.rs`、`software/src/local_page.rs`）：纯固定规则（无模型、无网络、无执行）对 PKGBUILD 定级 `low`/`medium`/`high`，每条发现附规则名、行号与原文引用；已接入 `motectl local review/fetch-*` 的 JSON/文本输出与 GUI 本地来源审阅页。风险结果仅作提示，不替代 `--reviewed` 人工确认，也不改变“默认仅官方源”的策略。
