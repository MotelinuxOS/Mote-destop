# ADR 0008 · Mote 源锁、构建回执与可选源胶囊

- 状态：已实现（2026-12-18）：`mote.lock`、`scripts/mote-lock`、签名构建回执、已安装系统回执展示、确定性源胶囊与发布包装器；真实 Release 双镜像与 UEFI VM 验收待补
- 范围：跨仓库构建输入锁定、开发/发布两种解析模式、构建来源记录与历史源码获取
- 不改变：[ADR 0001](0001-arch-baseline.md)（不镜像 Arch、不自建服务器、不做 Arch 全仓快照）、[ADR 0006](0006-release-signing.md) 的离线清单签名、[ADR 0007](0007-local-build-sources.md) 的本地来源边界

## 1. 背景：裸固定 commit 的问题

此前 CI 在多个工作流里硬编码 `mote-catalog` 的 commit SHA。它与**快照**不同：

- **固定/锁**只记录“用哪个提交”，不保存内容；上游删库或不可达时无法取回；Git 自动归档的字节也不保证稳定。
- **快照**保存内容副本，保证历史可取，但存储与保留成本高；全量 Arch 快照违反 ADR 0001。
- 裸固定分散在多个工作流中，Catalog 更新后需要多处手动 bump；开发期容易过期（例如 pin 停留在旧提交，新功能不会进入桌面 CI 构建），发布重建又必须可追溯。

## 2. 决策

### 2.1 源锁 `mote.lock`

- 仓库根目录保留一个 `mote.lock`（版本 1，TOML），声明需要联动的跨仓库输入：`name`、`repository`、`ref`（40 位完整 commit SHA）、`tree_sha256`（基于 `git ls-tree -r --full-tree` 排序后计算的树摘要）、`path`（本地相对路径，默认 `../<name>`）。
- 当前输入为 `mote-catalog`（`repository = "MotelinuxOS/mote-catalog"`，当前锁定提交见文件）。`mote.lock` 不包含本仓库自己的提交，避免自引用；本仓库提交由构建回执记录。
- `scripts/mote-lock` 提供：
  - `verify [--frozen] [--json]`：校验 sibling 仓库。开发模式（默认）在 HEAD 漂移或工作树脏时报告状态但退出 0，但缺目录/缺锁定 commit/锁树摘要不符/结构错误仍退出非零；`--frozen` **发布模式**要求锁定 commit 可用、当前 HEAD 等于锁定 commit、树摘要匹配且工作树干净，否则退出非零。JSON 输出包含 `lock_sha256`、每个输入的 pinned/actual ref/树摘要与状态。
  - `update <name> --dir DIR [--repository ...] [--path ...] [--allow-dirty]`：从指定 git checkout 的 HEAD 更新/新增锁条目，原子写 `mote.lock`；源工作树脏时默认拒绝，必须显式 `--allow-dirty`（只锁定已提交 HEAD，未提交改动不进入锁）。
  - `diff [name]`：显示与锁的漂移状态；有漂移时输出 `git diff --stat <pinned>..<actual>`，同 commit 但脏树时给出提示。
  - `hash <dir> [ref]`：输出提交与树摘要，便于人工核对。
- 树摘要算法固定：`git ls-tree -r --full-tree <ref>` 逐行解析为 `mode type object path`，按 `path` 排序后以 `\n` 连接并做 SHA-256；不含时间戳与打包压缩差异。

### 2.2 冻结构建与前瞻探测

维护操作、联动判定和例外见[源锁维护手册](../mote-lock.md)。

| 场景 | Catalog 来源 | 校验 |
| --- | --- | --- |
| 前瞻兼容性探测（update-check，每次运行仅解析一次 main） | 跟随 `mote-catalog` 默认分支（`main`），在日志/步骤摘要记录实际 commit | `mote-lock verify` 可提示漂移，不阻断开发 |
| 包与镜像构建（packages 含 PR、iso 含手动和 tag） | 从 `mote.lock` 读取 `ref` 并检出该精确提交 | `mote-lock verify --frozen` 必须通过（commit + 树摘要 + 干净工作树） |

- 升级 Catalog：先在 `mote-catalog` 提交并推送；在桌面仓库运行 `scripts/mote-lock update mote-catalog --dir ../mote-catalog`，提交 `mote.lock`。发布工作流不再各自手写 Catalog SHA。
- 开发便利性与发布可复现性兼顾；任何发布产物都应记录实际两个仓库的 commit（见 2.3）。

### 2.3 构建回执（已实现）

扩展现有已签名的离线 `manifest.json`（ADR 0006）或新增签名文件 `build-receipt.json`，记录：`mote.lock` 哈希及其内容、本仓库 commit、实际解析到的 sibling commit/树摘要、Arch mirror 同步时间与输入包版本、构建工具版本（archiso/mkinitcpio/rust 等）、输出 SHA-256、签名公钥指纹。ISO 与已安装系统保留回执，供 `mote info`/设置中心展示和第三方核验；Mote 不镜像 Arch 全仓，因此声明“可追溯构建”，不承诺跨 Arch 更新时间点逐字节相同。

### 2.4 可选源胶囊（已实现）

发布时可只对 Mote 自有仓库的锁定 commit 生成确定性源码归档/git bundle（不含 Arch 包，体积小），作为 Release 附件并同步镜像；它只快照 Mote 层，用于上游仓库不可达时恢复构建源码。Arch 官方包仍由官方镜像与 pacman 提供，不纳入源胶囊。

## 3. 边界与删除成本

- 只增加一个小型文本锁、一个只读/本地校验脚本和后续的小型签名 JSON；无常驻服务、无服务器、无新运行时依赖（脚本需 Python 3.11+ `tomllib`）。
- 删除 `mote.lock`、`scripts/mote-lock` 与回执/胶囊不影响 `catalog.toml` 白名单、安装器、pacman 数据库或已安装系统；只是失去跨仓可追溯性。
- 许可：锁与回执属于 Mote 原创文档/工具，按 MOTE-LICENSE 1.0；其中引用的第三方 commit/许可仍按上游各自许可保留（见 [授权边界](../licensing.md)）。

## 4. 实现状态与验收

已实现（2026-12-18）：
- `mote.lock`（当前锁定 `mote-catalog`）、`scripts/mote-lock resolve|plan|verify|update|diff|hash`、`tests/mote-lock` 独立测试、发布工作流 `iso.yml` 从 `mote.lock` 读 Catalog ref 并运行 `verify --frozen` 且上传 `dist/mote-lock.json`、仅 update-check 跟随 `main` 并记录 commit；
- 独立签名构建回执 `build-receipt.json`：`scripts/build-receipt` 生成，包含版本、`SOURCE_DATE_EPOCH`、manifest 摘要/镜像摘要/包数/内核、桌面与 Catalog commit、`mote.lock` 摘要及 pinned/actual 输入、构建工具版本、签名 key id/指纹；`build-offline-source.sh` 用与 manifest 相同的发布/开发 key 签名为 `build-receipt.json.sig` 并就地 `gpgv` 验签；`build-iso.sh` 把回执与签名放进 Live ISO `/opt/mote/source/`；`verify-iso.sh --offline-source` 验签并核对 `manifest_sha256`；`iso.yml` 上传回执 artifact；`tests/build-receipt` 测试字段与摘要。

- 已安装系统回执：安装器离线部署时把 Live ISO `/opt/mote/source/build-receipt.json`、`.sig` 复制到目标系统 `/usr/share/mote/`；不再把 Live-only 离线公钥环写入目标（旧安装遗留的 `/usr/share/mote/offline-keyring.gpg` 由 `mote-session.install` 升级清理）；`mote-config build-receipt [--json]` 使用 `mote-keyring` 包拥有的二进制公钥环 `/usr/share/pacman/keyrings/mote-receipt.gpg` 通过 `gpgv` 验签并输出 kind/version/epoch/desktop/catalog commit，集成测试覆盖字段与验签状态；未签名的开发构建回执显示未通过正式公钥验签。
- 可选源胶囊：`scripts/build-source-capsule` 在临时目录用 `git archive` 打包本仓库提交树 + `mote.lock` 各输入锁定提交的提交树（只含已提交内容，不含未提交工作树、Arch 包或未跟踪的嵌套仓库），输出确定性 `.tar.gz`（mtime=0、固定 `SOURCE_DATE_EPOCH`、uid/gid=0、PAX 格式、`CAPSULE/INFO.txt` 记录版本/commit/树摘要/lock 摘要）及 `.sha256`；`scripts/publish-source-capsule --tag TAG [--upload]` 负责构建/校验和/可选附带构建回执的 GitHub + GitCode Release 上传并调用 `mirror-verify.sh` 回拉比对；`tests/source-capsule` 验证确定性、校验和、发布包装器干跑与内容；`iso.yml` 构建并上传胶囊与校验和 artifact。

未实现：真实发布 tag 上的胶囊/回执双镜像上传实测（需 `gh`/`gitcode` 凭据与已建 Release）、一次性 UEFI VM 实测。

验收（后续补齐）：`--frozen` 通过/漂移/脏树/树摘要不符/缺 commit 五种状态；同锁重建与回执验签；源胶囊恢复；撤回与旧版本审计。
