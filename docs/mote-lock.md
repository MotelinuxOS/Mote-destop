# mote.lock 技术与维护手册

依据：[ADR 0008](decisions/0008-source-lock-and-build-receipt.md) · [交付一致性 U3](system/upgrade-delivery.md)。面向维护者和 Agent。锁定的是**经过选择的跨仓源码组合**，不是要求所有依赖同时升到最新，也不是已安装系统的更新清单。

## 1. 先区分五种输入

| 输入 | 事实来源 | 更新边界 |
| --- | --- | --- |
| Desktop 本身 | 构建所用 Git 提交 D | 不将 D 写回自己的锁；记录到回执 |
| Catalog | D 中的 mote.lock 指向 C | 整仓一个提交，不能只从 main 偷取某个文件 |
| Rust 依赖 | 各消费者 Cargo.toml、Cargo.lock、Git rev | 仅在相应依赖图变化时检查并更新相关锁，验证 --locked |
| ISO 包集合与发行包 | 目标清单、PKGBUILD、构建过滤、实际仓库数据库 | 版本、签名、依赖闭包分别核验，源码锁不替代包版本 |
| Arch、工具链、容器与镜像 | 构建时实际解析结果 | 记录实际版本和时间，不承诺不同日期逐字节相同 |

v1 中每项包含 name、repository、40 位提交 ref、tree_sha256、相对 path。树摘要是 Git 树条目摘要，不是下载归档摘要，也不包括未提交文件。锁文件摘要用于识别整个选择方案。源码胶囊用于历史取回；回执用于说明实际构建；二者都不能替代冻结检查。

## 2. 两条 CI 路径

- **冻结构建**：同一 D 的 packages（含 PR）和 iso（含手动、tag）共用 .github/actions/frozen-catalog。先用 TOML 解析器校验整个锁，再按 repository + ref 检出，映射到构建脚本实际读取的 ../mote-catalog，执行 verify --frozen。校验直接写文件，不经 tee 传递成功状态。失败即停，禁止自动改用 main。锁或检出逻辑单独变化也触发 packages。
- **前瞻探测**：update-check 每次运行只解析一次 Catalog main，将完整 SHA 传给依赖检查与构建冒烟。它回答“下一版能否兼容”，不修改锁、不发布，也不能证明当前锁可构建。不同运行可解析到不同提交。
- **本地开发**：build-packages.sh 读取真实 sibling 工作树，并不自动切换版本。不要在有未提交工作的目录强制切换；用独立干净目录复验。verify 非冻结模式允许漂移，不代表发布通过。

冻结通过仅证明校验时的 Catalog 提交、树摘要和 Git 工作树状态。它不比较两个任务的 Desktop SHA、忽略文件、Arch 版本或最终二进制。PR 合并后 D 变化需重新建立证据。

## 3. 联动判定表

先执行下节 plan。路径规则来自 scripts/build-packages.sh 复制输入的步骤；改复制规则时同步更新命令与测试。

| 场景 | 锁决策 | 必须复核 |
| --- | --- | --- |
| 仅 Desktop 界面或资源更新 | 保留 C | 实际交付包、版本与 ISO 是否包含 |
| Catalog 仅文档 | 一般保留 | 是否参与生成、许可或打包 |
| Catalog 的 software/ 或 packages/mote-software/ | 要交付时选新 C | 软件中心构建、版本、运行与回归；检查区间内其他变化 |
| Catalog 根 Cargo.toml、catalog.toml、src/ | 两个消费者联测后一起推进 | 安装器与软件中心使用同一 C；检查各自 Cargo.lock 和目录格式 |
| Desktop 新代码依赖未发布 Catalog API | 先提交可取回的 C，再同一 Desktop 变更提交代码和锁 | 老 D + 老 C 仍可取回，新 D + 新 C 冻结通过 |
| CPUI 或共享样式变化 | 不机械升级 Catalog | 枚举实际引用的 crate、rev 和锁；跨仓接口变化才联动 |
| 上游同时含目标修复和不兼容改动 | 不按文件混搭 | 获得独立可构建的兼容提交，或延后推进 |
| 已删除、重命名或新引入输入 | 删除与新增两端都审查 | 打包复制、路径、历史升级迁移与退役规则 |
| 只更新 Arch 或构建工具 | 不改 C 掩盖问题 | 对比工具链、包版本、镜像时间和失败步骤 |
| 旧 tag 重建、锁定对象不可达 | 保留历史选择 | 从已验证来源恢复原对象；无法取回则阻断，替代提交算新候选 |
| 新增第二个 sibling | 先扩展检出与验证，再提交新锁 | 当前 CI 明确拒绝不支持的布局；不得只校验第一项 |

同一 C 覆盖整个仓库。所谓“只联动软件中心”指影响与测试范围，不意味着安装器可取另一个 C。跨仓改动优先采用先兼容旧接口、再切消费者、最后删除旧接口的顺序。

## 4. 操作流程（在 mote-desktop 根目录）

```sh
scripts/mote-lock resolve mote-catalog --catalog-ci
scripts/mote-lock plan
scripts/mote-lock diff
git -C ../mote-catalog status --short
```

plan 是只读 JSON 报告，不联网，比较锁定提交与本地 HEAD 的净差异，不是远程 main 检查。changed 不含脏树内容；consumers 是路径推断，不是编译结果。退出 0 表示生成报告，**不是同意更新**。按优先级解释：

1. blocked-dirty：先隔离或由作者提交工作；不能以 --allow-dirty 作为发布路径。
2. manual-review：未知路径逐项归属，包括发布脚本；不能把空消费者列表当无影响。
3. test-before-bump：列出需联测的包，核查依赖与版本后决定是否引入。
4. keep：默认保留。即使仅改工作流，也要独立复核发布行为。

确认候选 C 已推送、可从 CI 读取且目录干净后，才在独立候选工作树运行：

```sh
scripts/mote-lock update mote-catalog --dir ../mote-catalog
git diff -- mote.lock
scripts/mote-lock verify --frozen --json
bash tests/mote-lock
bash tests/build-receipt
bash tests/source-capsule
bash tests/installer/upgrade-parity.sh
```

update 锁的是指定目录当时的 HEAD，不验证远端可达性。逐项比对预审 SHA 与实际写入值；若期间 HEAD 变化重新评审。不要用全量 cargo update 消除一次局部冲突。交付内容变化还需核对相应 pkgver/pkgrel、仓库发布与旧机升级，不能只提交锁。

## 5. 交叉验证与仍未闭合的链路

| 冻结 | 前瞻 | 排查起点 |
| --- | --- | --- |
| 通过 | 通过 | 只说明各自用例通过；按交付需要决定是否提锁 |
| 通过 | 失败 | 保留当前组合，比较候选差异和环境，定位下一版兼容问题 |
| 失败 | 通过 | 先复现冻结失败；检查 D 是否偷用了新接口，不自动追 main |
| 失败 | 失败 | 先排查共同环境、Arch 和工具链，再检查两个 C 的差异 |

## 6. 统一候选：源码对门禁（工作流已改，真实发布未验收）

1. 先将 Catalog 的工作流及待交付改动提交为 C，推送供 CI 获取。不要提前打发布标签。
2. 在干净 Desktop 工作树用该 C 更新锁，连同本次工具和工作流提交为 D。运行 packages 与 iso，核对两个构建的 Desktop 提交、锁摘要及实际 Catalog SHA。
3. 审核 D 后在 Catalog 的受保护 release 环境设置变量 `MOTE_DESKTOP_SHA` 为 D 的完整 40 位小写 SHA。使用正好指向 C 的标签或 main 触发，不能用更新后的其他提交替代。新候选必须重新审批变量。不得把未经审核的外部代码送入签名环境。
4. repo.yml 先检出两个独立同级工作树，检查实际提交、锁布局和冻结结果，再导入签名材料。缺变量、旧工具不支持或 C 已漂移都应终止。未配置变量前发布会被阻断。
5. 对比 packages-inputs、ISO 中的 mote-lock.json 与 signed-repo-inputs/candidate.json。仅接受成功任务且 ok=true；candidate_id = SHA256(UTF-8(D + ":" + lock_sha256))，不含换行。忽略各 runner 的绝对路径。ID 是源码组合标识，不是签名或包内容摘要；目前未自动跨任务下载比较。仍须单独核对包版本、签名、实际工具链与产物摘要。

另需对照 ISO 的 MOTE_ONLY_PACKAGES 与目标清单、实际包来源。packages 全量构建成功不代表 ISO 子集完整。回退时恢复经过验证的组合并重跑冻结检查；已发布到用户的故障包需要更高版本修复，不能仅回退 Git 锁。
