# P4 首个配方交接试点：`mote-bash-config`（ADR 0012 P4 · 2026-12-19）

性质：**隔离测试端配方试点**。旧 Desktop 配方仍是唯一正式发布端；新 `mote-packages` 仓无签名密钥、无 Pages 写权限、无发布 workflow；未切换 `[mote]` 源或用户安装路径。

## 交付

- 新仓 `MotelinuxOS/mote-packages`（public，提交 `226d5dc`）：
  - `packages/mote-bash-config/PKGBUILD` 与许可（仅 `url` 指向 mote-packages；其余内容/依赖/版本/文件安装规则与 Desktop 配方一致）；
  - 说明 README；本地 `vykar/` 准备材料不在本次提交/仓库边界内，未被覆盖。
- 源输入：`MotelinuxOS/mote-terminal`（提交 `0aad349`）；构建时在临时工作目录合并 clean `terminal/` 源码与配方后 `makepkg --cleanbuild --nodeps -f`，不联网、不签名。

## Arch 构建机隔离验证（非 root builder）

- 旧组合（Desktop 配方 + Desktop 源码）与测试端组合（mote-packages 配方 + mote-terminal 干净源）均构建出 `mote-bash-config 0.1.0-2-any`：
  - 旧包 SHA-256 `d335cff64c7641673246b83f709d60b50436e6cd0afae632a1c305f56e00d9bd`
  - 新端同版包 SHA-256 `d3c931c4c8f3145b2d57328046930102fa21edf9c80161371376a6d17fdf8cce`
- 对照：包内普通文件列表/内容（排除 `.PKGINFO`/`.BUILDINFO`/`.MTREE`）`diff -r` 完全一致；`.PKGINFO` 唯一差异为 `url` 从 `MotelinuxOS/mote-desktop` 改为 `MotelinuxOS/mote-packages`（预期归属差异，已记录）。
- 升级路径夹具：仅在临时副本将新端 `pkgrel` 设为 3，构建 `mote-bash-config-0.1.0-3-any`（SHA-256 `dbf12c30f95360d4297fbb188312262f9450e27ddaa211d2e8bee810ba9d3d5d`）；先安装旧 `mote-terminal 0.1.0-4` + `mote-bash-config 0.1.0-2`，再 `pacman -U` 升级到 `0.1.0-3`，确认文件存在、`pacman -Q` 显示 `0.1.0-3`，随后卸载清理全部通过；测试端包无残留。

## 交接状态与剩余门槛

- 本试点只证明新端配方可在干净源/隔离环境构建、与旧端产物等价、能构建可直升的修复候选；**未冻结旧端写权限、未启用新端签名/发布、未改 `[mote]` 仓库、未改 `mote.lock` 生产输入**。
- 正式 P4 切换前仍需：记录最后成功签名数据库/产物、确保同一候选无双发布端、在新端建立不持有正式签名材料的测试构建与发布审批流程，之后按授权单独切换签名/发布职责；已发布错误包需前向修复。
- 回退：丢弃新端配方/构建并继续使用旧 Desktop 配方；不删除旧源，不覆盖用户配置。
