# Mote 开发总进度与最终收口清单

> 更新：2026-12-19。用途：在多会话并行开发期间作为**唯一进度总表**，记录各工作线的文档、证据、代码状态、验证入口与剩余收口项。最终整合由负责镜像/收口的会话统一执行；并行的进行中改动不得互相覆盖或提前宣称完成。

## 0. 当前仓库快照

- 当前提交：`5738565`（工作区另有并行会话的大量未提交改动，约 131 个路径；这些改动包括安装器硬件/升级、许可迁移、存储 S1、终端/欢迎页等，尚未到最终收口状态）。
- 最新成功 ISO 工作流：`50471255642`（26m25s，commit `667d871`，开发未签名 artifact `mote-iso-unsigned`）；`50464128844` 也成功。注意它们不包含之后尚未提交的工作区改动。
- 当前测试基线（只读）：
  - `bash tests/desktop/session-scripts`：通过（含首登硬件诊断检查）。
  - `bash tests/installer/static.sh`：当前工作树失败于 `session does not select Mote Crystal cursor`（并行会话进行中的光标/会话改动，需要在收口时修复或完成后复测）。
  - `components/mote-installer` 的 storage/probe/boot/GUI 定向测试最近通过；全量安装器测试需在并行改动提交后重跑。

## 1. 工作线与文档索引

| 工作线 | 核心文档 | 代码/证据 | 当前状态与剩余 |
| --- | --- | --- | --- |
| 原生顶栏 `mote-shell` | [数据报告](mote-shell-data-report.md)、[研究](mote-shell-native-bar-research.md)、[分层与安全](mote-shell-security-and-events.md) | [证据目录](evidence/session-metrics-preview-live/README.md)、[组件 README](../components/mote-shell/README.md)、`packages/mote-shell`、`components/mote-shell` | 已实现默认 provider、Ironbar 回退、WATCHER/事件合并/限流/DBusMenu 基础、可选包；已进 ISO 构建与目标包。仍待真实 tray 应用、HP t628 真机与长时间会话验证 |
| 安装器存储 S1 | [installer-storage.md](system/installer-storage.md) | `components/mote-installer/src/storage.rs`、`probe.rs`、`main.rs`、`tests/installer/README.md` | S1a 纯模型、S1b 探测/预览、S1c 纯校验与分区观测已完成；执行器接入与 S1c 失败注入、S1d 同候选 ISO VM 验收待做 |
| 安装器硬件策略 H1–H3 | [installer-hardware.md](system/installer-hardware.md) | [H3 证据](evidence/hardware-policy-h3-2026-12-19/README.md)、[VM 证据](evidence/hardware-vm-2026-12-19/README.md)、`hardware/`、`deploy.rs`、`mote-hw-diag` | 代码/模拟测试在并行工作树；H04–H07、2GB VM 峰值内存、真机矩阵仍为 NOT_RUN/BLOCKED；新包/ISO 未发布 |
| 升级等价性 / 安装器 | [upgrade-parity.md](system/upgrade-parity.md)、[upgrade-config-records.md](system/upgrade-config-records.md)、[upgrade-delivery.md](system/upgrade-delivery.md)、[upgrade-validation.md](system/upgrade-validation.md) | [安装器技术报告](reports/installer-technical-report.md)、[测试数据](data/installer-test-data.md)、[GUI 安装](evidence/gui-offline-install-desktop/README.md)、[rolling-update-v3](evidence/rolling-update-v3/README.md)、`tests/installer/*` | 已有离线安装/冷启/升级 A/B 证据；工作区仍有大量安装器未提交改动；同候选最终验收、2GB `mkinitcpio` 内存门槛实测待补 |
| ADR 0012 / 仓库边界预行动 | [ADR 0012](decisions/0012-repository-boundaries.md)、[迁移执行单](system/repository-migration.md)、[源锁 v2](system/source-lock-v2.md)、[终端设计](system/terminal.md)、[包所有权](system/package-ownership.md) | [终端证据](evidence/terminal-bash-baseline-2026-12-19/README.md)、[欢迎包](evidence/welcome-arch-2026-12-19/README.md)、[源锁影子](evidence/source-lock-v2-shadow-2026-12-19/README.md)、[资产清单](evidence/asset-inventory-2026-12-19/README.md) | 提案/预行动进行中；不授权建仓或迁根；当前仍以 `mote.lock` v1 为准 |
| 镜像/发布 | [ADR 0005](decisions/0005-gitcode-mirror.md)、[release-mirror.md](release-mirror.md)、[build-and-release.md](build-and-release.md)、[ADR 0008](decisions/0008-source-lock-and-build-receipt.md)、[mote-lock.md](mote-lock.md) | 构建回执/源胶囊/证据 | 构建回执与源胶囊已接入 CI；GitCode Pull 镜像需网页操作，国内 `[mote]` 镜像仍缺（issue #2），签名发布流水线/正式 Release 待收口 |
| 许可边界 | [licensing.md](licensing.md) | `LICENSE`、各包 `MOTE-LICENSE.txt`、`MIT-legacy.txt`、SC 3/4 字体声明 | 非字体原创迁移到 MIT、字体/第三方边界已改在工作树；需统一提交并确保所有包 `license=` 与安装文件一致 |
| 配置/CLI/桌面 | [desktop-config-cli.md](desktop-config-cli.md)、[desktop-reuse-audit.md](desktop-reuse-audit.md)、[ADR 0011](decisions/0011-desktop-composability-and-config-ownership.md) | `components/mote-settings`、`components/mote-shell`、`packages/mote-session` | 已有 `mote-config` 键、provider、壁纸/屏保、`mote-session-control`；最终收口需补回归测试 |
| 用户指南与验收 | [用户文档](user/README.md)、[验收表](system/acceptance.md)、[light-runtime.md](system/light-runtime.md)、[performance-budget.md](performance-budget.md) | 各证据目录 | 用户文档已有初稿；验收表/性能预算仍需按最终候选回填证据，不把未测写通过 |

## 2. 最终收口顺序（本会话负责）

1. **冻结并行改动**：确认各会话提交/停止，禁止覆盖进行中文件；检查 `git status` 无未提交业务改动，清理临时/被删除证据前确认是移动还是误删。
2. **修复当前静态门禁**：`tests/installer/static.sh` 的 `session does not select Mote Crystal cursor`（或其他并行引入的回归），随后全量跑：
   - `tests/installer/static.sh`、`tests/desktop/session-scripts`
   - `components/mote-installer`、`mote-settings`、`mote-shell` 的 `cargo test --locked --offline`
   - `tests/mote-lock`、`tests/build-receipt`、`tests/source-capsule`、`tests/desktop/session-metrics`
3. **版本与依赖收口**：核对各包 `pkgrel`、`PKGBUILD` 校验和、`target-packages.x86_64`、CI `MOTE_ONLY_PACKAGES`、`mote.lock` 与构建回执/源胶囊；让 `mote-shell`、硬件、许可、升级改动进入同一候选。
4. **构建真实 Arch 候选**：触发 ISO 工作流，确认 packages/ISO/validate/回执/胶囊全部成功；如需 2GB VM 内存实测，先用 2048 MiB 一次性 VM 跑串行/并行 `mkinitcpio` 峰值采样再决定并行阈值。
5. **一次性 UEFI VM 与真机验收**：GUI 离线安装、拔 ISO 冷启动、登录、桌面、升级 `pacman -Syu`、回退 Ironbar、硬件诊断/存储 S1 场景；HP t628 只做授权真机验证，证据回填各报告。
6. **发布前一致性**：许可文件与包 `license=`、`[mote]` 仓库签名与 release notes、GitCode 镜像/`mote-releases`、用户升级说明；更新 `docs/mote-shell-data-report.md`、`docs/reports/installer-technical-report.md`、`docs/data/installer-test-data.md` 与验收表，所有未测项明确标 NOT_RUN/BLOCKED。

## 3. 交接约定

- 新的会话改动应先提交到独立提交（或明确告知本会话），不要把未验证的 WIP 混进最终候选；发现版本/文档引用不一致时以本表对应工作线为准并在收口时统一。
- 任何“已完成/已优化/可发布”的表述必须有当前候选的测试或 VM/真机证据；测试记录保留原始输出与命令。
- 本表在每次合并/验证后更新，保持“文档—证据—代码—测试—剩余缺口”一一对应。
