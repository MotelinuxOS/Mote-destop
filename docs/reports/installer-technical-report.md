# Mote 安装器技术报告（开发阶段）

- 日期：2026-12-19
- 范围：`components/mote-installer`、离线系统源构建、ISO 打包与测试验收；不包含桌面会话/应用性能的正式成绩。
- 仓库：`MotelinuxOS/mote-desktop`（原 `Mote-destop`，2026-12-18 改名）；配套 `MotelinuxOS/mote-catalog`。
- 结论先行：**安装器的安全性、离线路径和可测试性已实现并做了本地/Arch VM 构建与 Live 启动验证；安装过程的耗时、CPU、内存与端到端写入性能尚未做正式测量，不能宣称性能已优化或达到预算。**
- 原始数据见 [安装器测试数据](../data/installer-test-data.md)，性能预算与测量口径见 [performance-budget.md](../performance-budget.md)。

## 1. 本轮完成的能力

| 能力 | 状态 | 说明 |
| --- | --- | --- |
| 离线来源绑定 | 已实现、有单测 | 计划 schema v3 绑定 `backend`、`session_id`、`source`（清单 SHA-256、格式版本、镜像版本/架构、镜像文件名/摘要/大小、展开大小）；旧 schema、未知字段、后端与 source 组合非法均拒绝。 |
| 离线清单/签名/镜像校验 | 已实现、有单测 | `manifest.json` 解析与字段白名单；签名回调（生产用 `gpgv` + `/usr/share/mote/offline-keyring.gpg`）；镜像流式 SHA-256 与大小校验；容量估算 = 展开量 + 10% 开销 + 512 MiB ESP + 2 GiB 更新余量。 |
| 写前零写入事务 | 已实现、有单测 | `source::verify_source_with`、`transaction::prepare/execute` 用伪设备与计数伪写入器覆盖损坏镜像、错误签名、旧计划、改来源、设备变化、容量不足、会话重放，写入器调用次数均为 0。 |
| 离线部署 | 已实现，待真实安装验收 | 执行器 `preflight`/写前复核后使用 `unsquashfs` 展开已验证镜像；在线 `pacstrap` 仅保留为显式高级模式，不静默回退。 |
| 多盘安全边界 | 已实现提示、有单测 | 只允许写入所选的一块空白整盘；已有系统/数据/已挂载/有分区/有签名/只读/未知磁盘列为不可选并显示原因。检测到多块空白候选盘或存在非空盘时提示：其他盘只读不变，不支持一次格式化多块、全部抹除或与现有发行版并存。 |
| 来源/构建/签名 | 已实现、已构建验证 | `scripts/build-offline-source.sh` 生成干净目标根 SquashFS 与签名清单；`build-iso.sh` 暂存到 Live `/opt/mote/source/` 与 `/usr/share/mote/offline-keyring.gpg`；支持 `MOTE_REUSE_OFFLINE_SOURCE=1` 复用已校验产物（仅构建期）。 |
| 包构建问题修复 | 已验证 | Rust 包加入 `options=('!lto')`（解决 `-flto=auto` 导致 `ring` 链接缺符号）；`mote-session` 的 foot/fuzzel 默认配置改到 `/etc/skel`/`/usr/share/mote/config/`，避免与官方包 `/etc/xdg` 所有权冲突；补齐 `mote-keyring`、`mote-screensaver` 等包。 |

## 2. 隔离与安全设计要点

- GUI 无特权，只负责生成计划、异步校验来源/探测磁盘；特权写入只在独立 `mote-installer-exec` 中发生。
- 密码与 `GO`/`CANCEL` 仅通过 stdin 受保护通道传输并清零，不进入参数、环境、计划文件或日志。
- 计划文件 `0600`、`O_NOFOLLOW`，执行器检查所有者；写前重新探测磁盘身份、容量、挂载、UEFI 与来源，任何变化撤销确认。
- 首次写入后禁止普通取消，不自动重试分区/写入；错误事件区分 `writable=false/true` 与恢复边界。
- 离线目标根保留 pacman 本地数据库；目标配置写入官方仓库（存在 `[mote]` 配置时导入并本地签名 Mote 仓库公钥）、locale/keymap/hostname、独立 `/etc/machine-id`、greetd/systemd-boot 与网络服务。
- 多盘拓扑：首版不提供“多盘同时安装/批量格式化/双启动”自动流程；这是产品范围决策，不是遗漏。若后续支持，需新增 ADR、逐盘意图模型、备份确认和恢复用例。

## 3. 本轮构建与验收结果

| 项目 | 结果 | 证据 |
| --- | --- | --- |
| 当前源码单元测试 | 53 个库测试 + 8 个 GUI/状态测试通过，1 个手动快照测试忽略；macOS 主机 `cargo test --offline --locked --lib --bins` | [数据文档](../data/installer-test-data.md) §1 |
| 静态/桌面脚本检查 | `tests/installer/static.sh`、`tests/desktop/session-scripts` 通过 | 同上 |
| Linux 交叉编译 | `x86_64-unknown-linux-gnu` release 两二进制编译通过（linker `x86_64-linux-gnu-gcc`） | 同上 |
| Arch 包构建 | 本轮在 Arch QEMU TCG VM 构建了 branding/desktop/installer/launcher/plymouth/screensaver/session/settings/software/keyring 包 | 数据文档 §2 |
| 离线源 | `root.squashfs` 1,770,561,536 B；展开 3,667,952,623 B；100,766 文件；506 包；清单 35,119 B；开发密钥签名 | 数据文档 §3 |
| ISO | `mote-2026.12.18-x86_64.iso` 4,082,356,224 B；`verify-iso.sh --offline-source` 通过 | 数据文档 §3 |
| QEMU 新 ISO 启动 | UEFI + OVMF，一次性 32 GiB 空白虚拟盘、`--no-network`；Live 画面抓取成功；截图 [evidence/d1-live-new-iso.png](../evidence/d1-live-new-iso.png) | 数据文档 §4 |
| 顶栏图标修复 | Live/目标镜像加入 `ttf-nerd-fonts-symbols`；安装器桌面项改 `org.motelinux.Installer.desktop`，匹配窗口 app_id，附图标别名 | 数据文档 §4 |

注意：本轮 ISO 为开发构建（`MOTE_UNSIGNED_DEV=1`，内嵌临时开发密钥，含 `DEV_UNSIGNED` 标记），不可发布。当前 ISO 中的 `mote-installer` 包生成于多盘提示代码合入之前；需要重新打包并重建 ISO 后才能认为该 UI 变更进入验收产物。

## 4. 安装性能：已优化与未验证

**已做的结构性优化（不是实测性能提升声明）**

- 默认路径改为本地离线镜像，安装不依赖网络下载与 `pacman -Sp` 解析；在线 `pacstrap` 仅显式选择。
- GUI 对离线来源校验、磁盘只读探测、在线镜像检查使用后台线程并唤醒重绘，避免阻塞 UI 主循环。
- 离线部署直接从已验证 SquashFS 展开（`unsquashfs`），不复制 Live overlay/运行中的根。
- 构建期支持复用已构建离线源，避免重复生成同一镜像；这只改善开发构建时间，不影响安装器运行。

**尚未做性能结论的项**

按照 [performance-budget.md](../performance-budget.md)，以下必须单独基准后才能写数字：

| 指标 | 状态 | 需要采集 |
| --- | --- | --- |
| 离线安装总耗时（确认→可重启） | 未测 | 新 VM 空白 32 GiB 盘，记录 W1–W5 各阶段时间戳、总耗时、失败样本 |
| 来源校验耗时（GUI/执行器 preflight/写前复核） | 未测 | 分别记录三次镜像摘要校验的耗时；考虑是否需要优化重复读取而不削弱安全边界 |
| SquashFS 展开吞吐与目标盘写入 | 未测 | 同一 VM/盘配置下记录压缩镜像 1.65 GiB / 展开 3.42 GiB 的耗时、CPU、I/O |
| 安装器内存/CPU | 未测 | `mote-installer-exec` 的 PSS/CPU 峰值、磁盘缓存影响 |
| 安装后首次启动/冷启动 | 未测 | 拔 ISO 冷启动到 greetd/tuigreet 与桌面可操作 |
| 安装后 `pacman -Syu` 耗时与空间 | 未测 | 官方 Arch 升级事务 + Mote `[mote]` 仓库升级；记录 ESP/根空间变化 |

**结论**：安装器还没有安装运行时的性能基线，也没有达到或冻结任何性能预算；不能用本轮构建耗时（QEMU TCG 下仅供构建参考）替代安装性能。需要按数据文档 §5 的采集清单在一次性 UEFI VM（优先 KVM/真机授权环境）采集样本后，再决定是否优化。

## 5. 待完成发布门槛

1. 重新构建最新 `mote-installer` 包（包含多盘提示）并重建开发/签名 ISO，重新运行 `verify-iso.sh --offline-source`。
2. 一次性 UEFI VM 真正完成离线安装：断网 → 确认 → 写入 → 拔 ISO 冷启动 → 登录 → `installed-system-check.sh` → 重启第二次。
3. 写前拒绝/取消/损坏源/错误签名/旧 schema/设备变化/热插拔的全部真实 VM 变体，使用 `tests/installer/vm-disk-guard.sh` 证明目标盘摘要不变。
4. W1–W5 中断与写入失败恢复边界、`writable` 标志、不自动重试的行为验证。
5. 按 §4 采集安装性能数据，填写 `performance-budget.md` 的预算表；在此之前发布说明不得宣称安装速度。
6. 正式发布前使用真实保护环境中的 `MOTE_SIGN_KEY`，不得使用开发密钥；完成 CI 的 `iso.yml`/`repo.yml` 实际运行与签名验证。
