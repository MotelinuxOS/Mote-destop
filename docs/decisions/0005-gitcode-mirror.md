# ADR 0005 · GitHub 主源、GitCode 只读镜像与用户更新

- 状态：**部分落地**（2026-12-18）：GitCode 组织、公开仓库首次导入与 `mote-releases` 已建立；自动 Pull 同步尚未开启（`mirroring_enabled=false`），当前存在引用漂移，见 §2 与 [发行镜像操作手册](../release-mirror.md)。
- 范围：源码仓库镜像、发行产物（ISO / 校验和 / 签名 / `[mote]` 静态仓库）镜像、Mote Linux 用户的更新路径
- 不改变：[ADR 0001](0001-arch-baseline.md) 的原生 Arch 仓库与 `pacman -Syu`、无自建服务器、无独立系统更新渠道；[ADR 0003](0003-offline-install.md) 的默认离线安装；[ADR 0004](0004-update-ownership-and-wml-update.md) 的包所有权与 `[mote]` 仓库签名要求

## 1. 决策

1. **GitHub 是唯一主源与发布权威**。代码、PR/Issue、构建、签名、GitHub Release 与撤回决定都在 GitHub（`MotelinuxOS` 组织）。GitCode 不接收 PR/Issue，不做构建，不持有签名私钥，不能单独决定版本。
2. **GitCode 是单向只读镜像，只提供可用性**。镜像只做逐字节复制或 Git 提交镜像，不重新打包、不改写内容。任何镜像地址都不是信任根：下载物必须由客户端按发布时签发的 SHA-256 / 签名核验。
3. **源码镜像只覆盖公开仓库且按需开启**。当前公开仓库：`mote-desktop`（2026-12-18 已公开）、`MotelinuxOS.github.io`、`mote-design`、`mote-catalog`、`mote-branding`、`mote-cursors`、`.github`；仅 `mote-ci` 保持私有不镜像。镜像保留仓库内许可与声明，不改变 [Mote 自研内容许可](../../MOTE-LICENSE.txt) 或第三方许可。
4. **发行产物镜像与源码镜像分开**。公开分发仓库已建立为 `MotelinuxOS/mote-releases`（GitHub 与 GitCode 各一份）；`mote-desktop` 已公开并作为源码仓库纳入镜像，但用户产物仍发布在 `mote-releases`。GitCode 镜像同一发布标签下的附件，或按验证结果托管 `[mote]` 仓库。
5. **用户系统更新仍走 Arch 官方仓库**：`pacman -Syu` + 用户自己的 Arch `mirrorlist`（国内已有官方镜像，不依赖 GitHub/GitCode）。Mote 自研包随已配置的签名 `[mote]` 仓库在同一事务里更新；不新增常驻更新守护进程、定时器或独立更新渠道。
6. **`[mote]` 仓库主源按 ADR 0001 留在 GitHub Pages**（GitHub Releases/Pages 托管，仅含 Mote 包）。GitCode 能否镜像 `[mote]` 静态仓库取决于第 3 节的未验证项；验证通过前**不宣称** GitCode 提供 Mote 包更新源。
7. **同步失败不回滚主源**：GitHub Release 照常发布，但镜像状态必须如实标注未同步；页面和发布说明不展示未校验的镜像链接。

## 2. 已核实事实（GitCode，2026-12-18 查阅官方文档与官方社区）

- **仓库镜像**：GitCode 支持 Pull（GitHub/Gitee → GitCode）与 Push（GitCode → GitHub/Gitee），自动同步分支、标签和提交；每次提交触发，Push 会直接覆盖目标仓库；Pull 有「覆盖分叉分支（pull-f）」选项。官方建议双向场景下不要两端同时提交、间隔 30 分钟以上。
  来源：<https://docs.gitcode.com/docs/help/home/org_project/project_manage/project_settings/repository_mirroring/>
- **无 Pages**：官方社区明确答复截至 2026 年暂不支持 Pages 静态托管，无排期计划（Issue #118，2026 年关闭；旧版 Pages 不再接受新申请，Issue #46）。
  来源：<https://gitcode.com/GitCode/GitCode-Docs/issues/118>、<https://gitcode.com/GitCode/GitCode-Docs/issues/46>
- **发行版（Release）**：支持标签 + 发行说明 + 附件上传下载；API 提供创建发行版（`POST /api/v5/repos/:owner/:repo/releases`）、获取附件上传地址（`GET .../releases/:tag/upload_url`，PUT 到返回的 OBS 地址）、下载附件（`GET .../releases/:tag/attach_files/:file_name/download`）。附件大小/总配额/带宽官方文档未写明。
  来源：<https://docs.gitcode.com/docs/help/home/org_project/project_manage/release_management/release_overview/>、<https://docs.gitcode.com/docs/apis/post-api-v-5-repos-owner-repo-releases/>、<https://docs.gitcode.com/docs/apis/get-api-v-5-repos-owner-repo-releases-tag-upload-url/>
- **raw 文件**：API `GET /api/v5/repos/:owner/:repo/raw/:path?ref=<branch|tag|commit>`；社区资料提到 `raw.gitcode.com` 原始直链。普通仓库文件推送限制社区资料为默认单文件 100 MB、网页上传 10–20 MB、命名空间存储约 5 GB（2024 年客服答复，可能已变化）。
  来源：<https://docs.gitcode.com/docs/apis/get-api-v-5-repos-owner-repo-raw-path/>
- **GitCode 流水线**存在（AtomGit Action），但本方案不把构建/签名放到 GitCode，只作为可选的触发检查。
- **本地实测（2026-12-18，匿名 curl，未登录）**：
  - `https://raw.gitcode.com/<owner>/<repo>/raw/<branch>/<path>` 返回原始字节（200，`text/plain`），无需登录；可作为 `[mote]` 镜像候选。
  - `https://gitcode.com/<owner>/<repo>/raw/<branch>/<path>` 返回 HTML 页面（200），不能作为 pacman `Server`。
  - `raw.gitcode.com` 对 `Range` 请求返回 200 全量、无 `Accept-Ranges` 头，不支持断点/分段下载。
  - `api.gitcode.com/api/v5/repos/.../raw/...` 匿名请求触发 429 限流；带令牌的 API 限流需另测。
  - 仓库镜像配置只有 GET 查询 API（`GET /api/v5/repos/:owner/:repo/repo_remote_mirror`），PUT/POST 实测 404，设置/开启 Pull 镜像需网页操作。
- **本地实测（2026-12-18，GitCode CLI，已登录账号 `Xynrin`）**：
  - 已创建 GitCode 组织 `MotelinuxOS`、公开分发仓库 `MotelinuxOS/mote-releases`，以及公开源码镜像仓库（`mote-catalog`、`mote-branding`、`mote-design`、`mote-cursors`、`MotelinuxOS.github.io`、`.github`；随后新增 `mote-desktop`）。
  - 源码仓库经 `import_url` 从 GitHub 首次导入；`repo_remote_mirror` 显示 `url` 指向 GitHub，但**所有仓库 `mirroring_enabled=false`、`force=false`**，自动 Pull 同步未开启。
  - 复核时存在引用漂移（`scripts/mirror-verify.sh` 实测）：`mote-desktop` GitHub `ca629345` vs GitCode `68dbf42e`；`mote-catalog` GitHub `158d930f` vs GitCode `c7c3ebc5`；`mote-design` GitHub `4d94eb0a` vs GitCode `36b1772f`；`MotelinuxOS.github.io` GitHub `cccf8e8e` vs GitCode `7727814d`；其余（`mote-branding`、`mote-cursors`、`.github`）一致。开启自动 Pull 前需要先手动重同步或通过 Actions 推送修复漂移。
  - 提供 `scripts/mirror-verify.sh` 对比 GitHub/GitCode 分支与标签引用；发布时可用 `--tag/--file` 校验 Release 附件 SHA-256。
  - `raw.gitcode.com/<owner>/<repo>/raw/<ref>/<path>` 对新建的 `MotelinuxOS` 仓库返回 403「暂不支持预览」（新建的非导入仓库同样如此）；同一仓库 contents API 给出的 `/blobs/<sha>/<path>` 可匿名 200 读取原始字节（`application/octet-stream`），但 URL 绑定 blob SHA，不能作为会变更的 `[mote]` 仓库 `Server`。
  - Release 附件流程已用临时测试发布验证：创建发布（`--target` 可自动建 tag）与上传成功；匿名下载 `https://gitcode.com/<owner>/<repo>/releases/download/<tag>/<file>` 302 到 `file-cdn.gitcode.com` 后 200，带 `Accept-Ranges: bytes`，`Range` 返回 206。
  - GitCode 不存在 `/releases/latest/download/<file>` 重定向（返回 HTML），Release 附件也不支持子目录路径；单个 Release 的附件是平铺文件名且 URL 含固定 tag。因此 Release 附件适合 ISO、`SHA256SUMS`、签名等按版本发布的文件，不能直接作为 pacman `[mote]` 仓库的稳定基础 URL。
  - 测试发布与标签已清理（CLI `release delete` 曾报 API 405，网页删除提示；以最终列表/查看确认为准）。

## 3. 镜像与用户更新的落地方式

### 3.1 源码镜像

- 首选 GitCode 原生 **Pull 镜像**（公开仓库，GitHub → GitCode），开启覆盖分叉分支，保证镜像恒等于 GitHub；镜像仓库声明只读，不接受直接提交。
- 若原生 Pull 镜像不可用或不稳定，退回到 GitHub Actions 推送到 GitCode（令牌只存 GitHub Actions Secrets 受保护环境，不入库）。
- 每次同步后核对 Git 引用（分支与标签的 commit SHA）与 GitHub 一致；不一致视为同步失败并记录。
- 私有仓库不镜像；后续若公开，先核对历史中无凭据/私密材料再纳入。

### 3.2 发行产物镜像

- 发布流程仍按 `docs/build-and-release.md`：GitHub Actions 在受保护 Tag 环境构建、签名、验证（`scripts/verify-iso.sh` + 签名核验），创建 GitHub Release 并附产物（ISO、`SHA256SUMS`、`.sig`、包清单、离线源 `manifest.json`、构建日志）。
- 随后把同字节产物上传到 GitCode Release 附件并**回拉校验**：SHA-256 与签名必须与 GitHub 原件一致。GitCode 侧不重新构建、不改名、不覆盖既有发布附件。
- 撤回/已知问题：以 GitHub 为主发布撤回说明，GitCode 镜像同步说明；已安装用户的继续操作指引按 `docs/system/acceptance.md` §4 处理，删除网页不等于用户系统回滚。

### 3.3 `[mote]` 静态仓库镜像（待验证）

GitCode 无 Pages，无法直接复制 GitHub Pages 的静态仓库形态。可选承载方式与验证门槛：

| 候选 | 可行性 | 进入前必须验证 |
| --- | --- | --- |
| 专用公开仓库的 raw 文件（`raw.gitcode.com` 或 raw API） | 稳定基础 URL，可放 `mote.db` 与小包 | 匿名可下载、pacman 能直接读取（无登录跳转/HTML 包装）、支持分段/断点、单文件与仓库配额、超时与错误行为 |
| Release 附件 | 已有 API，适合大文件（ISO） | 是否存在稳定 `latest` 下载地址；附件 URL 不随标签变化；否则只用于 ISO/离线包下载，不能作 pacman `Server` |
| 暂不镜像 `[mote]` | 默认 | 用户经主源或离线介质更新；页面如实标注未提供镜像 |

在验证通过前，`[mote]` 只保留主源地址；验证通过后再以多条 `Server =` 加入镜像（主源在前），`SigLevel = Required DatabaseOptional` 不变，公钥仍经 `mote-keyring` 分发。

### 3.4 用户更新路径

- **系统包**：用户 `pacman -Syu` 走自己的 Arch `mirrorlist`，不依赖 GitHub/GitCode。
- **Mote 包**：启用签名 `[mote]` 仓库后，随同一 `pacman -Syu` 事务更新；禁止 `-Sy` 局部升级；离线或镜像不可达时保留旧状态并标注过期，不后台重试。
- **ISO/安装介质**：官网和发布说明提供 GitHub 主源与（验证过的）GitCode 镜像两个入口，均附 SHA-256 与签名；用户下载后必须自行核验再使用。发布说明区分 ISO 版本与滚动包版本，说明哪些改动需新介质、哪些通过更新获取。

## 4. 验收与记录

新增验收项（并入 `docs/system/acceptance.md` 的发布门槛，未实测不得写通过）：

1. 源码镜像：GitHub → GitCode 的分支/标签 SHA 一致；GitCode 侧无额外提交或凭据。
2. 产物镜像：从 GitCode 下载的 ISO/包/清单与 GitHub 原件 SHA-256 一致；签名在客户端用发布公钥验证通过。
3. 用户更新：一次性 UEFI VM 中禁用 GitHub，从仅镜像源配置 `[mote]` 完成一次旧构建到候选的 `pacman -Syu` 并重启（对应 M02）；若 `[mote]` 镜像未验证则不执行此项并记为 BLOCKED/NOT_RUN。
4. 故障：镜像返回错误/篡改/旧索引时 pacman 拒绝或回退，不降级签名要求；镜像同步中断不产生半更新状态。
5. 撤回：撤回说明与镜像状态一致，无默认入口继续指向撤回版本。

每次发布记录：候选号、GitHub 提交/标签、产物 SHA-256、主源与镜像地址、同步与回拉校验结果、未通过项与负责人。

## 5. 待确认与需要提供的条件

1. GitCode 组织/命名空间（是否已有 `MotelinuxOS` 或需新建）与管理员账号；是否已完成实名/企业认证。
2. GitCode 访问令牌：具备仓库写入、Release 与附件上传权限；只存 GitHub Actions Secrets 的受保护发布环境（建议名 `GITCODE_TOKEN`），不入库、不放 GitCode。
3. 分发仓库 `MotelinuxOS/mote-releases` 已在 GitHub 与 GitCode 建立；是否同时承载 `[mote]` 静态仓库镜像待 GitCode 承载方式验证。
4. 向 GitCode 确认：Release 附件单文件/单仓库大小上限与总配额、匿名下载与带宽限制、raw 直链的匿名访问与限流、是否允许作为发行版软件仓库镜像；若有限制，确定替代承载（例如仅镜像 ISO，`[mote]` 保留主源）。
5. 镜像方式选择：GitCode 网页 Pull 镜像已有部分开启（`mote-desktop`/`mote-catalog`/`mote-branding`/`mote-cursors`/`MotelinuxOS.github.io` 为 enabled=true；`mote-design`、`.github` 仍为 enabled=false）。GitCode 在开启后需有新提交触发同步；当前 `mote-desktop`/`mote-catalog`/`mote-design`/`MotelinuxOS.github.io` 仍与 GitHub 有引用漂移，需补齐开关并触发重同步。也可提供 `GITCODE_TOKEN` 走 GitHub Actions 推送。
6. `mote-desktop` 已公开并已在 GitCode 创建镜像仓库；`mote-ci` 仍保持私有不镜像。
7. 官网是否增加 GitCode 镜像入口与更新说明（`mote-site`）。
