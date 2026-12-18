# 发行镜像与用户更新（GitHub 主源 + GitCode 镜像）

> 状态：**部分落地**（2026-12-18）：GitCode 组织与公开仓库首次导入、`mote-releases` 已建立；自动 Pull 同步未开启且存在引用漂移，见 §2/§6。决策与理由见 [ADR 0005](decisions/0005-gitcode-mirror.md)；离线签名方案见 [ADR 0006](decisions/0006-release-signing.md)；各发行版镜像/更新做法与对照见 [发行版镜像与更新机制调研](distribution-mirror-research.md)。系统更新、签名和 `[mote]` 仓库约束仍以 [ADR 0001](decisions/0001-arch-baseline.md)、[ADR 0004](decisions/0004-update-ownership-and-wml-update.md)、[build-and-release.md](build-and-release.md) 为准。

## 1. 角色划分

| 角色 | 位置 | 说明 |
| --- | --- | --- |
| 主源与权威 | GitHub `MotelinuxOS` | 代码、PR/Issue、Actions 构建、签名、GitHub Release、撤回决定 |
| 只读源码镜像 | GitCode 同名/对应组织 | 仅公开仓库；分支/标签自动同步；只读，不接受 PR/Issue |
| 产物镜像 | GitCode Release 附件（及验证后的 raw/仓库） | ISO、`SHA256SUMS`、签名、清单的逐字节副本 |
| 包仓库主源 | GitHub Pages（`[mote]`，仅 Mote 包） | 按 ADR 0001；`SigLevel = Required DatabaseOptional` |
| 系统包源 | Arch 官方仓库与镜像 | 用户 `pacman -Syu`，不依赖 GitHub/GitCode |
| 信任根 | Mote 发布公钥（`mote-keyring`）与签名 | 镜像只提供可用性，不提供信任 |

## 2. 源码镜像

公开仓库当前清单：`mote-desktop`、`MotelinuxOS.github.io`、`mote-design`、`mote-catalog`、`mote-branding`、`mote-cursors`、`.github`。仅 `mote-ci` 私有、不镜像。

当前状态（2026-12-18 复核）：GitCode 组织 `MotelinuxOS` 已存在；上述 7 个公开仓库均已在 GitCode 建立并完成首次导入（`mote-desktop` 为后补；`mote-releases` 也已在 GitCode 建立，GitHub 同名仓库已创建）。`repo_remote_mirror` 查询显示**所有仓库 `mirroring_enabled=false`、`force=false`**，自动同步尚未开启。`scripts/mirror-verify.sh` 测得漂移：`mote-desktop`（GitHub `ca629345` / GitCode `68dbf42e`）、`mote-catalog`（`158d930f` / `c7c3ebc5`）、`mote-design`（`4d94eb0a` / `36b1772f`）、`MotelinuxOS.github.io`（`cccf8e8e` / `7727814d`）；`mote-branding`、`mote-cursors`、`.github` 一致。漂移需在开启 Pull 前重同步，或提供 `GITCODE_TOKEN` 走 Actions 推送。

### 方式 A（首选）：GitCode 原生 Pull 镜像

对每个公开仓库：

1. 在 GitCode 仓库「项目设置 → 仓库镜像 → Pull」核对地址为 `https://github.com/MotelinuxOS/<repo>.git`（导入时已写入），勾选启用与覆盖分叉分支（pull-f），并在“个人令牌”填入 **GitHub 个人访问令牌** 后保存。GitCode 的 Pull 页面要求该令牌；留空/无效/权限不足会提示“身份验证失败，请确认你的认证信息正确无误”。建议只授予最小只读权限（classic token 仅勾 `public_repo`，或 fine-grained token 仅对公开仓库授予 Contents: Read-only），设置短有效期并定期轮换；不要把令牌提交到仓库或发给第三方。
2. 仓库首页/README 标注：本仓库为 GitHub 的只读镜像，提交与问题请到 GitHub。
3. 每次发布后核对分支与标签引用（优先使用脚本 `scripts/mirror-verify.sh`，退出码非 0 表示不一致）：

```bash
scripts/mirror-verify.sh
# 或逐个仓库：
for repo in mote-desktop mote-catalog mote-branding mote-design mote-cursors MotelinuxOS.github.io .github; do
    gh_sha=$(git ls-remote "https://github.com/MotelinuxOS/$repo.git" refs/heads/main | cut -f1)
    gc_sha=$(git ls-remote "https://gitcode.com/MotelinuxOS/$repo.git" refs/heads/main | cut -f1)
    [ "$gh_sha" = "$gc_sha" ] || echo "MIRROR DRIFT: $repo github=$gh_sha gitcode=$gc_sha"
done
```

### 方式 B（备选）：GitHub Actions 推送

原生 Pull 镜像不可用或需要统一控制时，曾评估在 GitHub Actions 中用 `GITCODE_TOKEN` 推送到 GitCode；2026-12-18 实测被平台拒绝：以镜像方式导入的仓库推送返回 403 `CH.00905403: This operation is not allowed because the repository is an image repository`（只有非镜像的 `.github` 仓库可推送）。因此 **必须** 在 GitCode 网页逐仓库开启 Pull 镜像并覆盖分叉分支；不要把 `GITCODE_TOKEN` 用作镜像推送。

### 本地从 GitCode 镜像构建

GitCode 镜像只读、不运行 GitHub Actions；需要本地构建时，从 GitHub 或 GitCode 任一侧克隆两个仓库并保持同级目录（`build-packages.sh` 需要 `../mote-catalog`）：

```bash
mkdir mote && cd mote
git clone https://gitcode.com/MotelinuxOS/mote-desktop.git
git clone https://gitcode.com/MotelinuxOS/mote-catalog.git
cd mote-desktop && scripts/build-packages.sh && MOTE_UNSIGNED_DEV=1 scripts/build-iso.sh
```

GitCode 只作为字节一致的只读副本；提交仍走 GitHub。

## 3. 发行产物同步

### 3.1 发布前（GitHub）

1. Tag 发布只允许从受保护环境触发；签名私钥只在 GitHub Actions Secrets / 离线介质。
2. 构建、签名并按 `scripts/verify-iso.sh` 验证产物；签名校验失败或 `MOTE_UNSIGNED_DEV=1` 的产物不得进入公开渠道。
3. 创建 GitHub Release，附：ISO、`SHA256SUMS`、签名（`.sig`）、离线源 `manifest.json` 与校验、构建回执 `build-receipt.json`/`.sig`、源胶囊 `mote-sources-<version>.tar.gz` 与 `.sha256`（可用 `scripts/publish-source-capsule --tag <tag> --upload --receipt dist/offline-source/build-receipt.json` 上传双端并回拉校验）、版本说明、许可与已知问题。

### 3.2 同步到 GitCode

已用临时测试发布验证的 CLI 流程（2026-12-18）：

```bash
# 1. 创建同名标签的发布（--target 可自动建 tag）
gitcode release create <tag> -R MotelinuxOS/mote-releases --target main \
  --title "<title>" --notes-file <notes.md>
# 2. 上传产物（保持原名、原字节，不改写、不二次压缩）
gitcode release upload <tag> <files...> -R MotelinuxOS/mote-releases
```

匿名下载地址格式：`https://gitcode.com/MotelinuxOS/mote-releases/releases/download/<tag>/<file>`，会 302 到 `file-cdn.gitcode.com` 带签名地址；实测支持 `Range`/206、`Accept-Ranges: bytes`。注意：

1. 文件保持原名、原字节，不改写、不二次压缩；标签对应 GitHub 发布提交。
2. 上传完成后再从 GitCode 下载附件，逐个核对 SHA-256 与签名（使用发布公钥），不一致即标记镜像失败、不对外展示镜像链接。
3. 不存在 `/releases/latest/download/<file>` 重定向，附件路径不支持子目录；因此发布说明与下载页必须写完整版本化链接。
4. 记录同步结果：标签、文件名、SHA-256、GitCode 下载地址、校验时间。
5. 测试发布确认：`gitcode release delete` 调用 API 返回 405，GitCode 不支持通过 API 删除发布；撤回/清理需在网页操作（删除标签后发布列表同步消失，按实际确认）。

### 3.3 撤回与替换

- 新版用新标签发布；**不覆盖旧标签附件**。
- 撤回时先更新 GitHub 发布说明与撤回公告，再同步 GitCode 说明；涉及签名密钥泄漏时按 `docs/system/operations.md` M2 暂停发布、公告指纹并重建信任。
- 删除网页 ≠ 已安装用户回滚；已安装系统按 `docs/system/acceptance.md` §4 给出处置步骤。

### 3.4 验证脚本

已实现 `scripts/mirror-verify.sh`：

```bash
scripts/mirror-verify.sh                      # 对比 GitHub/GitCode 分支与标签引用
scripts/mirror-verify.sh --tag <tag> --file <iso> --file SHA256SUMS  # 对比 Release 附件 SHA-256
scripts/mirror-verify.sh --tag <tag> --file mote-sources-<version>.tar.gz --file mote-sources-<version>.tar.gz.sha256 --file build-receipt.json --file build-receipt.json.sig  # 校验源胶囊与回执
```

输出每行 `仓库/文件名 | 结果(OK/DRIFT/MISSING/FAIL) | 详情`；任一不一致退出码非 0，CI/发布记录据此判镜像未同步。

## 4. `[mote]` 仓库镜像的验证门槛

GitCode 无 Pages（见 ADR 0005 §2）。在以下项目实测通过前，`[mote]` 只保留 GitHub Pages 主源：

- [x] 匿名可读取原始字节：`raw.gitcode.com/<owner>/<repo>/blobs/<sha>/<path>` 返回 200 `application/octet-stream`；但 `raw.gitcode.com/.../raw/<ref>/<path>` 对新建的 `MotelinuxOS` 仓库返回 403「暂不支持预览」，`gitcode.com/.../raw/...` 返回 HTML。
- [ ] 稳定基础 URL 可被 pacman 配为 `Server =`：当前 GitCode 无 Pages、Release 附件路径不支持目录且无 `latest` 重定向、raw 分支路径 403、blobs 路径绑定 SHA → **均不满足**，需等待 GitCode 放开 raw 或改用其他托管设施。
- [ ] 断点/分段下载：Release 附件实测支持 `Range`/206；`raw.gitcode.com` 不支持分段。
- [ ] 单文件大小、仓库/组织配额、带宽与限流满足包增长（匿名 API 已见 429；Release 附件大文件配额未测）。
- [ ] VM 内禁用 GitHub 后，`pacman -Syu` 从镜像完成一次完整升级并重启（M02）。
- [ ] 篡改镜像字节或换旧索引时 pacman 因签名校验拒绝，不回退到 `TrustAll`/`Never`。

## 5. 用户侧配置与说明（待 `[mote]` 镜像验证后启用）

系统包继续使用用户自己的 Arch `mirrorlist`。启用 `[mote]` 时使用签名仓库与公钥：

```ini
[mote]
SigLevel = Required DatabaseOptional
Server = https://<主源地址>/x86_64
# 仅在镜像验证通过后追加，主源在前：
# Server = https://<GitCode 镜像地址>/x86_64
```

安装介质下载页同时给出 GitHub Release 与验证过的 GitCode Release 入口，并提供 SHA-256 与签名核验步骤。所有下载物在使用前必须由用户核验；不要求、也不建议用户关闭签名校验。

## 6. 当前阻塞项与需要的条件

已完成：GitCode 组织 `MotelinuxOS`、7 个公开源码仓库（含后补的 `mote-desktop`）首次导入、GitHub/GitCode 的 `MotelinuxOS/mote-releases`、Release 附件上传/匿名下载流程验证、`scripts/mirror-verify.sh` 镜像校验脚本。

仍需要：

1. **开启 Pull 自动镜像并修复漂移**：GitCode 无公开设置 API，需要在网页对公开仓库逐个开启「项目设置 → 仓库镜像 → Pull」并打开覆盖分叉分支，先处理 `mote-desktop`/`mote-catalog`/`mote-design`/`MotelinuxOS.github.io` 的当前漂移；或提供 `GITCODE_TOKEN` 存 GitHub Actions Secret，改走 Actions 推送镜像。
2. **GitHub 发布流水线接入**：当前 `iso.yml` 仅产出 unsigned dev artifact；需先完成签名发布 job，再在其后调用 `gitcode release create/upload`、回拉校验（可用 `scripts/mirror-verify.sh --tag ...`）并记录结果。
3. **GitCode 确认/实测**：Release 附件单文件与总配额（真实 ISO 大小）、匿名下载限流、raw 分支路径为何 403「暂不支持预览」；`[mote]` 仓库镜像需另行解决承载方式（目前保留 GitHub Pages 主源）。
4. `mote-desktop` 已按确认公开并加入镜像；`mote-ci` 保持私有不镜像。
