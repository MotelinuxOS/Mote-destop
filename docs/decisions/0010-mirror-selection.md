# ADR 0010 · 镜像选择与最小切换路径（Arch 官方源；`[mote]` 国内镜像待验证）

状态：部分实现（2026-12-19）。补充 [ADR 0001](0001-arch-baseline.md)、[ADR 0004](0004-update-ownership-and-wml-update.md)、[ADR 0005](0005-gitcode-mirror.md) 与 [release-mirror.md](../release-mirror.md)；`[mote]` 国内镜像缺口跟踪见 [issue #2](https://github.com/MotelinuxOS/mote-desktop/issues/2)。

## 1. 边界

镜像分三层，不能混为一谈：

1. **Arch 官方包源**（`core`/`extra`）：使用 `/etc/pacman.d/mirrorlist`；候选可以是任何官方/公开 Arch 镜像（例如未来加入清华 TUNA 等，但必须验证 URL 与官方仓库同步状态）。这是本 ADR 首期实现的范围。
2. **Mote 自研包仓库 `[mote]`**：主源为 GitHub Pages（签名仓库）。国内候选（含 GitCode、清华等）必须满足 [issue #2](https://github.com/MotelinuxOS/mote-desktop/issues/2) 的静态托管、匿名下载、Range、配额与签名验证门槛；当前仍未批准国内镜像。
3. **源码/发行产物镜像**（GitCode 等）：只做只读源码或 Release 附件副本，不作为 pacman `Server =`，除非后续验证通过稳定基础 URL。

## 2. 决策

1. **不引入常驻镜像守护进程或定时轮询**。镜像选择只在两个明确时机发生：
   - **安装期**：安装器对候选 Arch 镜像做一次有超时的 HEAD 探测，按可达性和延迟排序，写入目标 `/etc/pacman.d/mirrorlist`；无网络或全部不可达时保留原候选顺序，绝不因镜像探测阻塞离线安装。
   - **已安装系统**：由用户显式执行一次性命令 `mote-system-config mirror select [--dry-run] [--json] [--root DIR]`（或未来设置中心按钮）；不后台重试。后续如要“网络切换时自动重排”，只能做可选的事件驱动 hook，不默认开启。
2. **候选数据驱动**：使用标准 pacman mirrorlist 语法（`Server = https://.../$repo/os/$arch`），新增清华等镜像只需更新候选数据文件，不改探测/写配置代码。安装器把 Live 的候选列表同时写入目标 `/usr/share/mote/config/mirror-candidates/arch.mirrorlist`（由 `mote-session` 包拥有，避开旧安装器曾创建的未归属旧路径，升级后清理旧默认文件）；已安装系统重新选择时优先读取该候选文件，缺失时退回当前 `/etc/pacman.d/mirrorlist`。
3. **写入仍用标准 Arch 文件**：选择结果写回 `/etc/pacman.d/mirrorlist`（保留镜像模板，按可达延迟排序，不可达候选保留在后作为回退），不引入新 daemon 协议。所有探测只做 HTTPS/HTTP `HEAD`，不登录、不上传用户数据；写入失败或全部不可达时保持原文件。
   - **CERNET 联合镜像站**：候选表与 Live 镜像表已加入 `https://mirrors.cernet.edu.cn/archlinux/$repo/os/$arch`（实测 `core.db`/`extra.db` 经 302 跳转到成员镜像后 200）。它与其他候选一样参与延迟排序；若在该网络下更快则排第一，若不可达则退到后面的回退候选，不采用单行硬编码覆盖全部回退。
   - **学校直连候选**：候选表与 Live 镜像表已加入 USTC `https://mirrors.ustc.edu.cn/archlinux/$repo/os/$arch` 与 NJU `https://mirror.nju.edu.cn/archlinux/$repo/os/$arch`（2026-12-19 实测安装器 HEAD 探测返回 200，Arch mirror status 为 active 且 completion_pct=1.0）。TUNA 当前 HEAD/GET 返回 403 且 status completion_pct≈0.83，暂不加入，待恢复后重新验证。
   - **reflector 防护**：Mote 基线不安装、不启用 reflector；若用户自行安装并启用了 `reflector.timer`/`reflector.service`，`--dry-run` 只输出警告；实际执行 `mote-system-config mirror select`（可达镜像 > 0）时会停止运行中的 reflector 服务并移除其 enable symlink，使 mirrorlist 由 Mote 选择器单一接管。`--root DIR` 救援模式只移除目标根中的 enable symlink，不操作未运行的服务。
   - 更新后推荐执行原生 `sudo pacman -Syu`（确需强制刷新损坏的同步数据库时再用 `-Syyu`）；不使用不带 `u` 的 `-Sy` 局部升级。
4. **`[mote]` 镜像接入**：只有在 issue #2 验证完成并批准后，才允许在 `[mote]` 段追加第二个 `Server =`（主源在前）。当前安装器 `validate_mote_repo_conf` 与 `mote-settings/src/repo.rs` 仍限制单 Server；扩展多条 Server 必须同步保留 `SigLevel = Required DatabaseOptional`，禁止 `Never`/`TrustAll` 作为发布方案，且签名校验始终由客户端执行，镜像仅提供可用性。
5. **回退与安全**：排序不改变签名要求；失败时保持原 mirrorlist 或回到原顺序。镜像内容与签名验证由 pacman 独立完成；本机制不下载包、不缓存包、不修改 pacman 缓存。

## 3. 实施与验收状态

- 已实现：安装器 `net::select_mirrorlist`（候选解析、探测延迟排序、无网络回退）与安装时写目标 mirrorlist/候选文件；`mote-system-config mirror select` 一次性显式重选（含 `--dry-run`/`--json`/`--root`）。
- 未实现/待验收：真实网络下多镜像延迟排序与 VM 离线/断网安装实测；事件驱动的网络切换 hook；`[mote]` 多 Server 段与国内镜像（阻塞于 issue #2）；清华等新候选的 URL/同步状态确认。
- 测试：Rust 单元测试覆盖候选解析、排序、无网络回退与写入逻辑；未实测不得宣称通过发布验收。
