# `mote-terminal` P3 独立源仓与旧/新组合构建（ADR 0012 P3 · 2026-12-19）

性质：P3 首个独立源输入验证；源仓只有终端源码/测试/许可，**没有发行配方、签名材料或发布权**；配方仍归 `mote-desktop`，P4 前旧路径仍是事实源。

## 源仓

- 仓库：`MotelinuxOS/mote-terminal`（public），分支 `main`，提交 `0aad349`。
- 内容：`terminal/{common,bash,zsh,fish,starship,completions,tests,...}`、只读预览/事务 CLI、静态补全、隔离测试与 mock PTY 基准、`MOTE-LICENSE.txt`/`LICENSE`、README。
- 无 `packages/` 配方、无签名密钥、无 CI 发布 workflow；不自动安装、不改变默认 meta/target/ISO 或用户配置。
- 测试可移植性：包专项检查只在旧组合检出包含 `packages/mote-terminal` 时运行；纯源仓检出跳过包阶段，源行为测试仍全部运行。

## 干净检出验证（一次性 Arch 构建机，非 root builder）

- 新源仓独立测试：`bash terminal/tests/bash-terminal`、`completions`、`config-transaction`、`zsh-terminal`、`fish-terminal`、`starship-terminal` 全部通过；无 `packages/` 时包专项步骤按预期跳过。
- 旧组合：`mote-desktop` 当前终端源 + 五个 Desktop 终端配方 + `scripts/build-packages.sh`，`MOTE_ONLY_PACKAGES="mote-terminal mote-bash-config mote-zsh-config mote-fish-config mote-starship-config"` 构建成功。
- 新组合：同一配方/构建脚本 + 从 `mote-terminal` 源仓取得的 `terminal/` 源码（干净目录覆盖），同一 `MOTE_ONLY_PACKAGES` 构建成功。
- 对照结果：
  - 五个包名/版本/架构清单完全一致；
  - 排除 `.PKGINFO`/`.BUILDINFO`/`.MTREE` 后，全部包内普通文件内容逐文件一致（`diff -r`）；
  - 包归档字节不同仅来自构建元数据/路径/时间戳（同一 `SOURCE_DATE_EPOCH` 下仍记录 `.BUILDINFO` 构建目录差异）；未发现源码/产物行为差异。
  - 五包仍不在 `mote-desktop` meta、target 或 ISO 默认闭包，用户未被强装。

## 边界与后续

- 本次只验证源仓与跨仓组合构建；`mote-desktop` 配方、源锁生产写入、仓库发布/签名与旧机升级路径尚未切换（P4/P5 门槛）。
- P2 v2 映射中已登记 `mote-terminal` 受审输入与消费者/测试规则；`source-lock-map.json`/`mote-lock` 仅影子/映射层，不改变 v1 生产锁。
- 回退：新组合随时切回 Desktop 旧源映射；旧源仍保留，未删除任何文件、未创建重复发布端、未改签名。
