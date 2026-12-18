# ADR 0004 · 更新所有权、Mote 软件仓库与 WML Update 边界

状态：提案（2026-12-18）。记录维护者关于用 `yxxbc/wmlUpdate` 做更新与软件商店/仓库/AUR 共存的思路，并固定到可验证边界；不改变 [ADR 0001](0001-arch-baseline.md) 的原生 `pacman`/滚动更新决策。

## 背景

- 维护者计划在自研组件中复用 [yxxbc/wmlUpdate](https://github.com/yxxbc/wmlUpdate)（Go SDK / CLI / sidecar，Apache-2.0）做更新检查与交付。
- `mote-software` 软件中心会安装/卸载软件，`catalog.toml` 的 `source` 区分 `core` / `extra` / `mote`；后续可能涉及已安装系统的 `[mote]` 静态仓库与用户自行选择的 AUR/第三方来源。
- 相关约束：[架构总览](../distribution-architecture.md)、[构建与发布](../build-and-release.md)、[系统运维 M1/M2](../system/operations.md)、[更新源笔记](../update-source-design-notes.md)。

## 决策

1. **包所有权唯一**：凡由 `pacman` 管理的文件（官方 `core`/`extra`、签名的 `[mote]` 仓库，以及用户显式构建并安装的 AUR/本地包），软件中心或任何更新库不得直接覆盖。安装、卸载、依赖、冲突与回滚以 pacman 数据库为唯一事实来源。
2. **系统更新**：整机仍只走原生 `pacman -Syu`（官方镜像 + 已配置的 `[mote]` 仓库在同一事务）。禁止先 `pacman -Sy` 再局部升级造成部分升级；不设常驻更新守护进程、定时器或独立系统更新渠道。
3. **wmlUpdate 的使用边界**：
   - 只作只读 `Check`/计划/界面提示，或用于非 pacman 管理的独立组件；无守护进程，由宿主显式触发。
   - 对 pacman 管理的 Mote 组件设置 `install.update_policy = "managed"`（或 `auto` 并依赖其 `pacman -Qo` 归属查询；据 wmlUpdate 文档，`yay`/`paru`/Pamac 安装的 ALPM 包也报告为 `pacman`）。命中归属后只提示由原生管理器更新，不得回退到 WML 覆盖安装。
   - **不把 WUAP v1 适配器用于整机升级**：该协议按单应用/作用域 `discover → plan → apply`，计划只接受目标及带 `required_by` 的 `upgrade`/`install`，拒绝 `remove`/`downgrade`/`replace`/未归因变更，且 v1 明确不做全系统批量升级、不隐式刷新索引、不自行提权。Arch 需要整套 `-Syu` 语义；如未来实现单包适配器，必须重新评审并与完整升级语义兼容。
   - 若未来确有非打包组件的自更新，使用 HTTPS + SHA-256 + Ed25519 分离签名 manifest，显式 Check/Apply；它与 pacman 的 PGP 仓库签名分开核对，不可混用。引入 wmlUpdate 前核对 Apache-2.0 与 Mote 许可、署名和分发义务。
4. **软件中心（`mote-software`）**：保持原生 pacman 前端，不维护第二套包数据库。只接受 `catalog.toml` 白名单中的目录 ID 与包名/来源（`core`/`extra`/`mote`）；安装 `pkexec /usr/bin/pacman -S --noconfirm --needed <repo/pkg...>`，卸载 `pacman -R --noconfirm <packages...>`；不执行 `-Sy`、不改写 `pacman.conf`、不调用 AUR helper，不拼接用户输入为命令；`pending` 条目不安装，仓库不可用/离线时显示原因且不假装成功。
5. **仓库来源与环境条件**：
   - Live 的 `file:///opt/mote/repo/x86_64` 仅用于 Live，不写入目标系统；目标默认只用官方仓库；预览/发布构建可通过构建期 `MOTE_REPO_URL` 注入目标 `[mote]` 配置（默认 `Required DatabaseOptional`，安装器会初始化目标 pacman keyring 并导入 ISO 携带的 `mote-keyring.asc` 本地签名，见 [first-experience](../system/first-experience.md)）。
   - 启用 `[mote]` 时使用 `repo-add --sign` 签包与数据库、`SigLevel = Required DatabaseOptional`；公钥当前由 ISO 的 `mote-keyring.asc` 在安装时导入目标 keyring 并本地签名（独立 `mote-keyring` 包后续补齐）；发布流程禁用 `Never`/`TrustAll`；旧索引与关联包保持可取以支持回退。
   - 离线/弱网：保留上次成功结果并标注过期时间；离线下可查看已装与卸载本地包，安装/更新须依赖可用仓库或显式离线介质；不后台重试。
   - AUR/Flatpak/第三方源不默认启用；AUR 是源码 PKGBUILD 而非二进制仓库，安装后在 pacman 数据库中以本地包存在但无官方更新源保证，需要非特权构建、人工审阅 PKGBUILD 与显式授权；不得静默替代官方或 `[mote]` 仓库。
   - 版本语义：pacman 使用 `epoch:pkgver-pkgrel`，不是 SemVer；若未来实现版本比较，必须单独解析并保留 epoch，不得把 pacman 状态伪造进 WML 状态文件。
   - 权限：GUI 保持非特权，系统授权统一经 `pkexec`/polkit；WML 适配器描述 `requires_privilege` 而不自行提权，主机负责确认与用户可见的变更展示。
6. **验收**：依赖 `mote-catalog/tests/check.sh` 的静态约束（来源白名单、仅调用 pacman、无 `-Sy`、无 AUR helper）；在一次性 UEFI VM 中按 [operations.md](../system/operations.md) M2 与 [build-and-release.md](../build-and-release.md) 的升级/故障矩阵验证离线、断网、签名错误、空间不足、升级中断、取消授权与重试；未实测不得写通过。
