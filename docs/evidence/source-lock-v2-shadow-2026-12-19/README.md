# mote.lock v2 双读与影子报告夹具（ADR 0012 P2 · 2026-12-19）

性质：**P2 shadow 切片**。依据 [源锁 v2 设计](../../system/source-lock-v2.md) 的“先双读与夹具测试，再生成影子报告”顺序。**不切换生产写入、不修改现用 `mote.lock`、不建仓/迁仓/改签名。**

## 交付

- `scripts/mote-lock` 新增只读子命令：
  ```sh
  scripts/mote-lock --lock <v2.lock> shadow [--map FILE]
  ```
  - v1 `load_lock`、`verify`、`resolve`、`update`、`plan` 路径保持不变；现有 v1 测试不变并通过。
  - v2 解析：`version = 2`、必需 `name/repository/ref/tree_sha256`、可选 `group`；拒绝未知字段、`path` 字段、大小写折叠重名、重复来源、未审仓库映射、根自引用、符号链接别名、非法 SHA；路径仅由 name 派生 `../<name>`。
  - 影子报告：按输入排序的 pinned/actual ref 与树摘要、dirty、状态（ok/drift/dirty/missing_pinned_commit/lock_tree_mismatch/head_tree_mismatch/unsupported_pointer）、changed 路径、消费者/测试/人工评审影响、逐输入 decision、overall decision、lock 摘要、root 信息、`source_id`、`frozen` 标记、共享消费者与 `combined_test_required`。`--frozen` 要求根干净、lock 已提交、全部输入处于 pinned/ok。
  - 跨工具测试向量：`tests/vectors/source-lock-v2-identity.json`；均由 `tests/mote-lock-v2` 重新计算校验。
  - 受审映射表 `source-lock-map.json`（根目录，version 1；Catalog 根/软件中心、Branding、Cursors、Design、CI 文档/工作流）；未知路径进入 `manual-review`；`--map` 仅用于夹具评审；映射输入间循环会阻断并列出链路。
  - 影子模式自身要求根 checkout 干净且 lock 已提交；任何结构错误/脏输入/符号链接/子模块或 LFS 指针返回非零。子模块/LFS 只做拒绝检测，尚无独立锁定/离线取回策略。
- `scripts/build-receipt` 双读 v1/v2：v2 回执追加 `lock_version`、`root_repository`、`source_id`、`mapping_version` 与每个输入的 `actual_tree_sha256`；v1 既有字段保持兼容。
- 回归测试：`source-lock-map.json` 为默认映射文件（`mote-lock shadow` 缺少或损坏时失败）；`tests/mote-lock-v2`（已接入 `tests/mote-lock`，`bash tests/mote-lock` 通过）；`tests/source-capsule-v2` 与 `tests/source-capsule-restore`（已接入 `tests/source-capsule`，`bash tests/source-capsule` 通过）；`tests/build-receipt-v2`（已接入 `tests/build-receipt`，`bash tests/build-receipt` 通过）；身份向量见 `tests/vectors/source-lock-v2-identity.json`。

## 夹具覆盖（L01–L07）

| 用例 | 本次覆盖 |
| --- | --- |
| L01 v1 旧锁/候选算法/旧路径 | 现有 `tests/mote-lock` v1 全部保留并通过；v2 双读新增命令，不重写旧锁 |
| L02 v2 两个输入、枚举顺序变化 | 报告输入排序一致、决策一致；原始锁字节变化产生不同 `lock_sha256`/`source_id` |
| L03 缺提交、摘要不符、脏树、仓库身份错误、根自引用 | 均返回非零并指出具体输入/状态；非法仓库映射拒绝 |
| L04 更新 T 保留 C | T 标 `test-before-bump`，C 保持 `keep` + `locked-ref-unchanged` |
| L05 两仓同时改 API | **部分覆盖（兼容构建 NOT_RUN）**：两输入同时变更且共享消费者时报告 `shared_consumers` + `combined_test_required` 并判 `test-before-bump`；真实 API/跨仓编译兼容仍未测 |
| L06 未知路径、重命名、映射环 | 未知路径 `manual-review`；rename 通过 `--no-renames` 同时覆盖旧/新路径两端；夹具环被阻断并输出 `mote-x -> mote-y -> mote-x` |
| L07 主分支在任务间移动 | 输入 HEAD 移动后 `pinned_ref` 保持锁定值，`actual_ref`/status 报告 drift；不混入候选；干净 `--frozen` 通过，drift 时 `--frozen` 失败 |
| L08 源相同但工具链/包不同 | **部分覆盖**：`source_id`/`build_id`/`artifact_digest` 规范化算法与固定向量已发布并通过；真实工具链/包摘要接入构建与缓存仍为 **NOT_RUN** |
| L09 胶囊缺仓库/还原 | **夹具覆盖（真实发布候选还原 NOT_RUN）**：`build-source-capsule` v2 双读/多输入、树摘要核对、缺失 sibling/非法字段/未审仓库/LFS 指针拒绝与确定性输出由 `tests/source-capsule-v2` 验证；`restore-source-capsule` 核对锁摘要/必需仓库/INFO/校验和后原子还原、拒绝缺失仓库、sidecar 不匹配、路径逃逸与非空目标，由 `tests/source-capsule-restore` 验证；真实发布胶囊与真实多仓离线还原仍待候选验收 |
| L10 根仓移交与回退 | **NOT_RUN**：不授权根迁移；当前 root 信息为 Desktop 仓 |

## 限制与下一步

- 本切片只读 shadow，不提供 v2 写入/更新、不接 CI 发布、不替代 v1 冻结验证；`source_id` 仅影子字段，未发布跨工具测试向量前不得用于签名或放行。
- 下一步需按源锁 v2 顺序：固定测试向量 → 核对冻结检出/回执/胶囊 → 再考虑生产写入切换；首次切换不得与根迁仓、密钥轮换或改用户包名同批。
