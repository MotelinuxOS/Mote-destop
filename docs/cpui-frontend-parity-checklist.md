# Flea：CPUI 渐进迁移计划与行为验收清单

> 执行证据索引：`cpui-migration-evidence/README.md`（2026-12-18，M0 进行中）

**决策：保留 GPUI 正式版，另建 CPUI 原生前端。先证明真实浏览路径的启动和内存优势，再逐项补齐功能。** 本文是执行计划，不是已完成报告。当前从 M0 开始；未经确认不切默认、不删旧实现。

依据：`components/flea`（0.5.1，mote 分支，规划时 HEAD `b243081`，不代表工作树干净）。日期：2026-12-18。下文源码路径和命令均相对 `components/flea/`；本文位于外层仓库 `docs/`。

## A. 交给执行 AI 的入口

> 只领取一个未阻塞的任务。先读本文 A–E、§0、§1、对应验收节及 Flea 的 AGENTS.md。记录两个仓库的工作树状态，保护已有修改。先列范围、对照行为、失败用例和验证环境，再动代码。交付时按 E 回填证据。没有实测就写“未测”，不要因为编译通过而勾选行为。完成当前任务后停下交接。

- 用户实测反馈：CPUI 在文件管理器场景下启动明显快，内存“接近两位数”。尚缺单位、统计口径、进程范围、负载和原始记录。**不据此承诺低于 100 MiB，也不将历史 GPUI 数据当作 CPUI 数据。**
- 首要收益：从用户发起启动到看见正确文件并能用键盘操作的时间。不能用空白窗口、预热进程、延迟响应输入或少加载必要内容换数字。其次是全进程内存、空闲 CPU 与持续浏览体验。
- §1–10 是最终验收范围，不是实施顺序。§1 从第一天约束已实现的行为，不要求原型实现全部请求。未支持的入口必须明确标为未实现，不能返回假成功。
- 首次交接需要：CPUI 仓库或本地路径、固定版本、实测 demo 与构建命令、Linux/Wayland 测试机和原测数据。缺 SDK 时可做 M0 的 GPUI 基线和协议样本，不猜 API、不自行引入同名依赖。缺目标机时可做离线测试，不放行性能关。

## B. 迁移边界与代码归属

现状：根 Cargo workspace 的成员是 `crates/flea-gui`，默认构建根包。生产启动由 `src/gui/launch.rs` 分派。下面的新名称均为建议，非现有命令。

| 层 | 做什么 | 不做什么 |
|---|---|---|
| 现有后端、CLI、TUI、插件宿主 | 保持 `flea --backend` 子进程和 §1 合同；两前端各自启动独立会话 | 不把后端链接进 UI，不为 demo 修改协议 |
| 候选 `crates/flea-cpui` | 独立开发入口；CPUI 原生窗口、输入、焦点、可见区布局、绘制与资源释放 | 不依赖 `flea-gui`，不模拟 GPUI 的实体、事件和控件 API，不在一个进程启动两套 UI |
| 候选内部纯 Rust 模块 | 消息解码、listing 归属、选择、历史、动作语义；输入事件产生状态变化与待执行请求，可离线回放 | 不保存窗口句柄、框架类型或全目录行副本，不用定时器轮询 |
| 可选 `flea-frontend-core` | 同一逻辑有第二个真实消费者且回放测试稳定后，再按小块提取 | 不先拆整个 GPUI；不为共享而强迫旧前端改架构 |

每项功能先判定：**直接复用**无框架依赖的逻辑和测试；**剥离**混合代码里的状态转换并用旧行为作对照；**重做**绘制、布局、事件调度。记录来源文件与用例。若复用会拖入 GPUI 依赖，先保留行为样本，不搬整棵依赖树。

数据流：后端消息 → 校验请求与 listing → 更新有限的可见行缓存 → 只通知受影响视图。用户输入 → 语义动作 → 本地状态或协议请求。目录切换保留旧画面直到新批次完整；取消或过期结果不得污染新目录。只在可见区调度重活；隐藏页停止布局和输入，关闭后释放资源。用计数器验证请求数、缓存行数、失效范围和空闲唤醒，不假设框架自动做到。

## C. 分阶段任务（同一阶段也按编号逐项交付）

### M0｜锁定对照，不改生产代码

- [ ] **M0.1 环境**：核对 CPUI 来源、许可、工具链、Wayland 支持和 demo；记录两端 revision、构建参数、可执行文件路径。查清原测是空壳还是真实目录，哪些工作尚未执行。
- [ ] **M0.2 基线**：按 D 测当前 GPUI 和可复现的 CPUI demo；列明功能差异。检查基准工具是否能识别候选窗口、进程树和退出；不支持则先设计独立适配，不改旧结果定义。
- [ ] **M0.3 行为样本**：用临时目录记录真实后端请求、响应及 GPUI 的可见结果。至少覆盖空目录、普通目录、无权限、首屏外选中、快速 A→B→C、异步 changed、旧 listing。脱敏后保留可重放输入和预期断言。
- **出口**：能复建对照、复跑样本，给出 D 的预算表和缺项。未锁定 CPUI 来源不得开始 M1。

### M1｜最小但真实的浏览路径（§1–4、§5 List、§10）

- [ ] **M1.1 独立窗口**：仅显式开发命令启动候选；保持默认构建和启动路径。验证新旧可独立运行、退出无残留；记录空壳开销，仅作诊断。
- [ ] **M1.2 只读会话**：连接真实后端，实现 list / window / quit、错误恢复、changed 和过期结果处理。回放 M0.3；断言成功首屏无需第二次往返，失败不死等 rows。
- [ ] **M1.3 可操作列表**：虚拟化 List、路径、空态与错误态、鼠标滚动、方向键选择、进入目录、返回并恢复选择。验证 10 万项下首屏工作量受窗口大小约束，无整表分配；快速切换不闪空、不串行号。
- [ ] **M1.4 性能决策**：按 D 对测，附同尺寸截图、首次输入证据和功能差异。若仅空壳快，分别测进程启动、字体/主题、后端首批、布局和呈现；一次只改一个变量再测。未通过则停在 M1，不铺开次要界面。
- **明确排除**：写操作、插件、预览、多视图、默认分派。M1 通过只批准继续试迁，不证明完整替换更快。

### M2｜日常只读使用（依赖 M1.4 通过）

- [ ] **M2.1** 路径栏、历史、侧栏、标签页、排序、过滤、搜索与多选；验证跨目录焦点、取消搜索、旧结果隔离、非 UTF-8 名称。见 §3–5。
- [ ] **M2.2** 生成键表、四套预设、输入法、无障碍、主题、语言与状态恢复。用临时 XDG 副本做旧→新→旧往返，检查未知字段与合并规则。见 §4、§8。
- [ ] **M2.3** Columns、Grid、Dual pane、分离标签；验证隐藏视图无持续工作，反复打开关闭后记录内存曲线。见 §2、§5。
- **出口**：同一套导航脚本跑两端，逐项列差异，复测 D；确认新增功能未把加载成本搬回首屏。

### M3｜写入与重负载（依赖 M2）

- [ ] **M3.1** 先做临时目录中的 rename、mkdir、trash、undo，再接批量操作、剪贴板、拖放、冲突、取消与进度。对照文件树和内容，覆盖 stale、权限失败、部分成功；未确认目标时禁止执行。见 §6。
- [ ] **M3.2** 缩略图、Quick Look、媒体与目录大小。验证快速滚动取消、关闭预览、缓存上限、失效回收；单报媒体峰值与回落，不能只报文本目录。见 §7。
- **出口**：无错写、无旧任务覆盖新视图，媒体和普通场景均复测。仅用一次性测试数据，不接用户真实文件。

### M4｜系统集成与候选发布（依赖 M3）

- [ ] **M4.1** 补齐 §5、§8、§9 剩余项，逐项核对 CLI、窗口 IPC、选择器、portal、插件、网络、设备和归档。烧写、解锁等先用模拟端或隔离设备；真实设备另需明确授权。模拟通过不能勾选真机验收。
- [ ] **M4.2** 按 §1–10 逐条映射旧测试→候选测试→实测证据。运行 §10 总闸，另列 GUI、平台与未运行项。用等价启动链、相同功能配置重测 D；不得拿精简原型结果做发布结论。
- [ ] **M4.3** 在隔离安装中演练显式选择候选与退回 GPUI，验证配置、会话、IPC、文件关联和退出；失败时先停止候选，保留日志及状态副本，再用旧入口验证。禁止自动重放写请求。
- **出口**：行为清单无未解释缺口、性能达标、回退已演练，提交切换建议供维护者确认。切默认与删除 GPUI 分两次独立决策；旧版仍交付期间保留其测试和构建。

## D. 性能实验与放行规则

**先填预算，再看候选结果。** 以下是建议实验设计，不是实测值。历史数字见 §2，仅供定位；不把 0.1 秒愿景、旧版本成绩或口述印象当硬门槛。

1. **固定条件**：同一 Linux/Wayland 主机、合成器、显示缩放、窗口大小、字体、主题、驱动、电源策略、release 优化、后端版本和目录快照。隔离 XDG，复制同一初始状态。关闭预热、确认无旧窗口。记录命令、机器配置、缓存处理和采样开销。
2. **分组**：空目录诊断固定成本；固定普通目录记录条目数与类型；10 万项测虚拟化；2,000 项媒体测重负载。冷缓存与暖缓存分表，暖缓存也要启动新进程。交替 A/B 顺序，每组建议每端至少 20 次，保留失败、超时和原始样本，报中位数与 p95。未控制缓存标为未知，不混报。涉及系统清缓存仅在获准的专用机执行。
3. **公平比较**：M1 直接入口对直接入口，记录双方启动环境差异；M4 从相同用户入口计时。主流对手可选 Thunar、Nemo，同机同负载，注明是否复用常驻进程；未测不作排名。先读 §10 和工具依赖，不在工作机盲跑特权基准。
4. **时间线**：统一单调时钟，从启动命令发出到合成器登记窗口、首次呈现正确内容、首个有效键盘动作产生可见选择变化，分别记录。脚本在内容呈现后立即发送同一按键，记录发送与反馈时刻；空目录改测路径栏聚焦。进程内部 render 返回不能代替呈现。无外部观测写未测。settled 沿用原工具定义，另跑无输入组避免探针干扰。
5. **资源**：按 §2 统计整组进程同一采样时刻的 PSS 总和峰值，另报 settled 后固定时点 PSS、到 settled 的 CPU 时间、静置 60 秒 CPU 与唤醒次数。注明采样间隔和漏采进程；partial PSS 单列。滚动、切目录、开关预览后记录峰值及回落，检查重复操作是否持续增长。

每个场景、缓存状态、版本各填一表；时间用 ms，PSS 用 MiB，CPU 时间用 s。差值为候选减对照，负值表示降低。

| 指标 | GPUI | CPUI | 差值 | 预先确认的预算 / 判定 |
|---|---|---|---|---|
| 首窗口 / 正确内容 / 可操作（各 p50、p95） | 待测 | 待测 | — | M0 填最小有效改善量与尾延迟容差 |
| settled / CPU 时间 | 待测 | 待测 | — | M0 填退化上限 |
| 全组峰值 / 稳态 PSS | 待测 | 待测 | — | M0 分场景填上限 |
| 空闲 CPU / 唤醒 / 滚动卡顿 | 待测 | 待测 | — | 禁止新增轮询；M0 固定卡顿判据 |

**决策**：M0 重复跑 GPUI 估计自然波动，由维护者确认主场景、阈值和容差。建议以普通目录冷启动可操作 p50 改善超过噪声为主，暖启动、10 万项、p95 和内存不得超预算。M1 暂缺媒体功能须注明，M3 起媒体必测。预算未定、样本不足、口径不齐或结果落在噪声内均为“待复测”；明确退化则暂停扩面，定位后复跑。功能错误不能用速度抵消。

## E. 交接格式与验收纪律

每次只更新对应任务和证据索引。大日志放独立结果目录并注明可访问路径，勿提交用户目录、凭据或私人文件名。任务完成不自动勾选整节；原条目包含多个行为时逐个列证据。阶段出口由接手者复核。

```text
任务编号 / 状态（未开始、进行中、阻塞、待复测、通过）：
基线与候选 revision / 环境 / 变更文件：
复用、剥离或重做的理由 / 保持不变的合同：
复现命令 / 输入样本 / 预期与实际 / 退出码：
对应 § 条目 / 自动测试 / 截图、日志、原始数据路径：
性能预算与结果 / 未测项及原因 / 已知差异：
回退步骤 / 下一任务 / 需要维护者决定的问题：
```

---

## 0. 先读这三条

- 0.4.0 起 shipped GUI 是 native GPUI（`crates/flea-gui`，由 `src/gui/` 启动），`FLEA_FRONTEND=qml` 被拒；`docs/architecture/README.md` 的 Frontend status note 说明 QML 段落只是历史依据（其中的测量数字仍有效，但代码不是现行实现）。→ `docs/architecture/README.md`
- 七条 load-bearing rules 是最高约束。→ `AGENTS.md#the-seven-load-bearing-rules`
- 四份合同是一切的地基：`docs/protocol.md`（后端 JSON-lines 协议）、`docs/cli-contract.md`（CLI 行为）、`docs/state-compat.md`（XDG 状态/配置文件格式）、`docs/ipc.md`（`flea ipc` / `--action` 窗口 IPC）。

## 1. 边界合同（P0，冻结后才动手）

- [ ] UI 只通过 `flea --backend` 的 stdin/stdout JSON-lines 子进程协议与后端通信，不改成库内调用。→ `docs/protocol.md`
- [ ] 协议的 5 条 Invariants 逐条照做：一行一个 JSON；成功 `list` 必跟一行 `rows`（哪怕 `first=0` 空数组），失败 `list` 只回一行 `error` 且没有 `rows`；错误是消息不是退出码，`--backend` 读到 `quit` 或 stdin 关闭都 exit 0；唯一一条没被请求的线是 `changed`（随时可能插进来）；每个行号只属于它读到的 `listing` 编号（旧编号的 `trash`/`transfer`/`link`/`paths`/`collisions`/`settags` 回 `stale`，`menuaction` 回 `ok:false`）。→ `docs/protocol.md#invariants`
- [ ] 请求族全部实现（照 `docs/protocol.md` 的 Requests 目录逐项对）：list/listpaths/locate/window/filter/sort/search*/jump/devs/meta/fsinfo/dirsize*/shebang/code/html/compare/settags/tagstates/thumb/thumbcancel/transfer/collisions/mergecollisions/link/linktarget/permissionsBatch/transfercancel/trash/trashbrowse/rename/bulkrename/duplicate/mkdir/pasteimage/flashimage/flashtargets/flash/flashcancel/flasheject/pdfcopy/officepdf/officesheets/undo/clipSet/clipGet/clipClear/clipWatch/plugins/pluginop/pluginruntime/pluginprogress/quit，以及 0.4.0 的 Jobs and Actions、AirDrop sends、Checked rclone sends、Contents search。→ `docs/protocol.md`（各节标题自明）
- [ ] 协议里已经明确的行为不重造：`list` 的 `first`/`select`/`by`/`desc`/`foldersFirst`/`groupByKind`/`hiddenLast`、`window` 窗口、`sort` 的四个 key（name/size/mtime/kind，`date` 是 `mtime` 别名，非法 key 按原句拒绝）、`search` 全套、`thumbed` 的字段等。→ `docs/protocol.md`
- [ ] `docs/cli-contract.md` 的每行 CLI 案例：argv、stdout、stderr、退出码（`--gui`、`--select`、`--pick`、`--tui`、`--backend`、`--ui-state`、`--prewarm`、`--launch-warm`、`--default`、`--picker`、`--update`、`--unlock` 等）一个都不能变。→ `docs/cli-contract.md`
- [ ] `flea ipc` 与 `flea --action` 的窗口 IPC 保留（脚本/测试靠它驱动窗口）。→ `docs/ipc.md`
- [ ] 插件协议 `docs/plugin-protocol.json` + `PLUGINS.md` + `--plugin-host` 子进程照旧。
- [ ] `flea --tui` 仍是同一协议的一个客户端，协议不能为 CPUI 改坏。
- [ ] 状态文件兼容：`ui.json` 的形状与合并规则、`stateVersion` 迁移、XDG 路径。→ `docs/state-compat.md`、`docs/architecture/the-state-file.md`

## 2. 启动 / 首窗口（「0.1 秒」目标）

- [ ] 启动链：`flea --gui` → `src/gui/launch.rs` 设置子进程环境、结算共享视图状态、`thp::disable()` → exec `flea-gui`。→ `docs/architecture/the-first-window.md`
- [ ] 「`list` 无请求自答第一屏」（rule 3）：一次 `list` 回来配对的 `listed` + 初始 `rows`，不要拆成两个 round trip（原文：64 ms vs 4 ms）。`select` 指向 `first` 或之后的行时窗口以该行为中心（`Listing::first_start`）。→ `AGENTS.md` rule 3、`docs/protocol.md#list`
- [ ] prewarm 保持关闭，直到证明又安全又更快（rule 4）；`flea --prewarm` producer 在，但不接生产启动路径。→ `docs/architecture/prewarm.md`、`AGENTS.md` rule 4
- [ ] 每文件工作只做在 viewport 内（rule 1：图标、MIME、目录大小、缩略图都只碰可见行；10 万文件只 stat 初始窗口 350 条）。→ `AGENTS.md` rule 1
- [ ] 视图从 row count + 虚拟化可见切片渲染，绝不物化整张列表（rule 2）。→ `AGENTS.md` rule 2
- [ ] 非活跃视图不做活模型/布局/输入工作（rule 6）。→ `AGENTS.md` rule 6
- [ ] 「首帧不显示的东西不为首帧建」：启动单位预算、按需加载。→ `docs/architecture/the-first-window.md`
- [ ] 启动代码局部性：`crates/flea-gui/build.rs` + `startup-order.txt` 把启动路径的函数排进 `.text.flea.startup`（同 fixture PSS 39.1 vs 53.7 MiB）。→ `docs/architecture/the-first-window.md`
- [ ] 首窗口测量口径与基线（README 的脚注）：first window = 合成器登记窗口；settled = CPU 静 500ms；PSS = 窗口+helper+backend 的峰值；CPU = 到 settled 的 cgroup CPU。100,000 文件基线：首窗口 319 ms、settled 0.75 s、PSS 63.0 MiB、CPU 0.53 s（0.4.0 candidate, 2026-11-02）。→ `README.md`、`docs/bench/0.4.0-20261102.md`、`docs/benchmarks.md`
- [ ] THP：启动前 `thp::disable()`；`flea --open` 前 `thp::enable()` 还给被打开的程序。→ `docs/architecture/deliberate-corners.md#transparent-huge-pages`
- [ ] 窗口关闭 → 后端 quit；最后一个窗口关 Flea 就退出（`deliberate-corners.md` 的 "Flea ends when its last window closes..." 节）。
- [ ] 相关测量工具：`tools/flea-field-bench`、`tools/flea-startup-order`、`tools/flea-field-nav`。→ `docs/architecture/testing.md`

## 3. listing / 数据模型（后端已给，前端要按它的语义用）

- [ ] 两阶段 listing：phase 1 只 readdir 名字+d_type（DT_UNKNOWN 才 fstatat），phase 2 只对 `window` 的行 `stat_range()` 或 size/date 排序时 `stat_all()`；name/folders-first 只看 phase 1；size/mtime 排序才全量 stat；非法排序 key 按原句拒绝。→ `docs/architecture/two-phase-listing.md`
- [ ] listing swap：新 listing 的 rows 到之前，旧的已 settled listing 一直画在屏幕上，然后全部一 turn 落地；只保留「自己那次 list 的 listed 行」（按 path 字节相等）；hold 的四种结束方式照旧。→ `docs/architecture/the-listing-swap.md`
- [ ] 打开目录就被 inotify 盯着（单一 watch，当前 listing 的目录）→ 未请求的 `changed` 行；远端的 changed 不会来（gvfs 无 inotify）。→ `docs/architecture/the-open-directory-is-watched.md`
- [ ] listing 编号 / stale 拒绝 / `listing` 字段贯穿每个带 `rows` 的请求。→ `docs/protocol.md#invariants`、`docs/protocol.md#listing`
- [ ] listing arena 与内存归还：`why-the-listing-is-an-arena.md`、`the-listing-arena-returns-to-the-os.md`（glibc mmap threshold 的 ratchet 等，后端实现）。
- [ ] 非 UTF-8 文件名要原样携带（不能 lossy）。→ `docs/architecture/exact-names.md`
- [ ] mount 的 worker 语义。→ `docs/architecture/mount-workers.md`
- [ ] preview swap 的语义。→ `docs/architecture/the-preview-swap.md`
- [ ] 排序、过滤、搜索、tag 的语义按 protocol 各自的 request/response 节；搜索 0.4.0 起的内容搜索段也在 protocol.md。

## 4. 交互 / 键位 / 无障碍

- [ ] 键表由 `keys.toml`（~76 KB）生成，不手写；生成器与验证链照旧。→ `docs/architecture/the-key-table-is-generated.md`、`keys.toml`
- [ ] 四个预设的键位（Default / Vim / Mac / Windows）与 `?` 全键表、`,` 设置。→ `README.md#keyboard`、`PLUGINS.md#custom-keys-and-menu-action-keys`
- [ ] 模式（modes）：`--picker` / `--unlock` / `--default` / `--tui` 等模式的状态机。→ `docs/architecture/modes.md`
- [ ] 选择 / 光标 / Shift 扩选 / 多选 / 框选等交互。→ `crates/flea-gui/src/input/`、`.../navigation/`（源码）
- [ ] IME、文本缩放、locale 的镜像几何、无障碍（accessibility）。→ `crates/flea-gui/src/accessibility/`、`locale_geometry.rs`
- [ ] 拖放：拖到 Trash；拖过 workspace switch 仍存活；修饰键在起拖时读（同设备 move，跨设备 copy，Ctrl 强制 copy，Shift 强制 move，Ctrl+Shift link）。→ `docs/architecture/drag-to-trash.md`、`docs/architecture/a-drag-survives-a-workspace-switch.md`、`docs/appearance.md`
- [ ] 菜单/上下文菜单的行为（`menuaction` 的 identity 与删除见 protocol）。→ `docs/protocol.md#menuaction-identity-and-deletion`
- [ ] `docs/architecture/deliberate-corners.md` 里所有「deliberate corner」都算行为要求：例如 size 格式化要像 GLib 的 SI 一位小数（不是 Finder 也不是设计稿假设）、`No type-ahead, and trash is a pair`、`Finder's chords, Cmd read as Ctrl, beside the vim keys`、`Theme roles and sources`、`Plain text filenames`、`Icons in the row` 等（全文 ~280 KB，逐节过）。→ `docs/architecture/deliberate-corners.md`

## 5. 界面逐面（一个都不能漏）

- [ ] 四种视图：List、Columns、Grid、Dual pane；每文件夹记住视图。→ `README.md#views-and-quick-look`
- [ ] Tabs：新建/关闭/切换（`t` `w` `1..9`）、tab tear-off。
- [ ] 顶部路径栏 / 面包屑 / 历史 / 跳转（`:` `Ctrl+L`）、状态栏。
- [ ] Sidebar/rail：Home、places、Network、Devices、Trash、挂载点；auto-hide rail。
- [ ] Quick Look 预览（`Space`）：图片、PDF、文本、媒体、压缩包、3D 模型；preview quality。
- [ ] 搜索：ranks 搜索、`tag:red`、`/` 过滤列表、内容搜索。
- [ ] 对话框：rename、trash confirm、collisions、permissions、open with、properties、settings、about。
- [ ] Settings：General / Appearance / Plugins / About（含 Make Flea the default）。
- [ ] 空状态 / loading / waiting / error 状态（空状态文案的 exact OEM 值也要照抄：`deliberate-corners.md`）。
- [ ] 文件选择器 / portal 窗口（`docs/architecture/the-file-chooser-portal.md`）。
- [ ] 压缩/解压（archive）、网络共享（SMB/SFTP/FTPS/WebDAV/NFS/Dropbox/Taildrop/AirDrop/LocalSend）、设备（USB/加密盘解锁/锁）与镜像烧写（`docs/architecture/the-image-flasher.md`）。
- [ ] 插件 UI：菜单、文件夹 action、send target、shelf（`PLUGINS.md`）。
- [ ] `flea --open` / `--terminal` / `--unlock` / `--pick` 的窗口分派。
- [ ] 窗口 chrome、透明（background-alpha）、theme（Omarchy theme + 用户覆盖 + 桌面色 fallback）。
- [ ] 清单也可以拿 `crates/flea-gui/src/*/`（list columns grid dual tabs rail path preview quality state theme_gate window ...）当 feature-area 的目录。

## 6. 文件操作（写路径的细节最值钱）

- [ ] 写操作 + undo journal：一份跨所有窗口共享的 undo 历史（`$XDG_RUNTIME_DIR/flea/`）；`undo` 请求/`undone` 回包；redo 也要。→ `docs/architecture/write-operations-and-the-undo-journal.md`
- [ ] copy 的 staging：同目录隐藏 sibling、`O_TMPFILE`+`linkat`、sweep；重命名/冲突（collisions/mergecollisions）；`transfer` 的 progress/cancel。
- [ ] trash / trashbrowse / 还原；permanent delete 的边界（`deliberate-corners.md` 的 "A server-side replacement..." 节）。
- [ ] 改名（rename、bulkrename）、duplicate、mkdir、link、permissionsBatch。
- [ ] 失败、单飞 guard、超时、取消的行为：`deliberate-corners.md` 对应条（"A single-flight guard needs a deadline..." 等）。

## 7. 缩略图 / 预览 / 其它重活

- [ ] thumbnail 六个文档全过：`thumbnail-cache.md`、`thumbnailer-specs.md`、`thumbnail-sandbox.md`、`thumbnail-worker.md`、`thumbnail-pool.md`、`thumbnail-requests.md`、`thumbnail-trace.md`（缓存路径/写者、`.thumbnailer` spec 解析、bwrap+prlimit 沙箱、worker、有界可取消的 pool、请求策略、trace）。
- [ ] preview worker（`preview-worker.md`）、preview swap（`the-preview-swap.md`）、markdown figures（`markdown-figures.md`）。
- [ ] 「no sweep」：预览只读一个路径、不主动发 thumbnail 请求（`deliberate-corners.md` 的预览段）。
- [ ] 各种 image/video 格式的 thumbnailer 能力表与 fixture：`docs/architecture/fixtures.md`、`docs/bench/capability.md`。

## 8. 状态 / 外观 / 国际化

- [ ] `ui.json`（the state file）：多窗口共享、patch/merge 规则、`stateVersion` 迁移、`view.json` 旧版。→ `docs/architecture/the-state-file.md`、`docs/state-compat.md`
- [ ] 外观：`background-alpha`、`colors.toml`、desktop color fallback、drag modifiers。→ `docs/appearance.md`、`deliberate-corners.md#theme-roles-and-sources`
- [ ] 50 语言 / i18n catalogs、复数规则、MIME fallback。→ `i18n/`
- [ ] icon packs / per-item override。→ `docs/icon-packs.md`

## 9. 集成（非 UI 层但会打到 UI）

- [ ] 文件选择器 portal（`the-file-chooser-portal.md`）；Show in folder（`show-in-folder.md`）；Make Flea the default（`make-flea-the-default-in-settings--about.md`）；Updates（`updates.md`）；`flea-udisks` 卷助手（`volumes.md`）；legacy window upgrade（`legacy-window-upgrade.md`）；agent MCP（`agent-mcp.md`）。
- [ ] `docs/architecture/where-the-backend-binary-comes-from.md`、`where-the-ui-patterns-come-from.md`（后者是 QML 历史）。

## 10. 验收 / 测量（重写完拿什么证明它行）

- [ ] 唯一 headless 总闸：`./tests/run-all.sh`（读它自己的 `headless=` / `not_run` 清单，纪律在 `docs/architecture/testing.md`）。
- [ ] `tests/acceptance-matrix.sh`；`docs/development-checks.md`（clippy ratchet 等）。
- [ ] 基准方法：`docs/benchmarks.md`（fixture、settling 判据、测量 harness）；基线 `docs/bench/0.4.0-20261102.md`；`docs/bench/` 历史 CSV。
- [ ] rule 7：基准声明要诚实完整，包含媒体内存（2,000-entry media fixture 的 partial PSS 仍高于 Thunar/Nemo，是 open 项）。
- [ ] M0 建基线，M1 起逐阶段复测：首窗口 / settled / PSS / CPU，同机同 fixture 对照当前 GPUI；另列 0.4.0 历史基线（319ms / 0.75s / 63.0 MiB / 0.53s）。
- [ ] GPUI 专属的 gate（`tests/gpui-*`、`gpui_launcher`、`gpui_lint*`、`gpui-visual-scenes*` 等）在 GPUI 仍交付时保留；先区分框架检查与用户行为，为后者补齐 CPUI 等价测试，旧前端正式退役后才移除专属检查。

---

注意：`docs/architecture/README.md` 的 frontend status note 点名了哪些文档是 pre-0.4.0 QML 历史依据（`every-component-needs-a-qmldir-line.md`、`where-the-ui-patterns-come-from.md`、`how-the-list-renders.md`、`the-list-model.md`、以及 `file-budget.md`/`deliberate-corners.md` 里的 QML 引用）。读它们是为了测量结论，不是照 QML 的结构抄。
