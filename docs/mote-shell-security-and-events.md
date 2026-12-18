# 原生顶栏分层、事件鲁棒性与攻击面（issue #3 配套设计）

> 状态：与 `components/mote-shell` 2026-12-18 实现同步的设计说明。覆盖用户级 tray/图标与系统级状态读取的边界、事件合并/最终状态校准、攻击面与剩余优化空间。实测数据见 [原生顶栏研究](mote-shell-native-bar-research.md) 与 [证据目录](evidence/session-metrics-preview-live/README.md)。

## 1. 分层模型（所有权与信任边界）

| 层 | 内容 | 归属/总线 | 顶栏的权限 | 规则 |
| --- | --- | --- | --- | --- |
| L0 内核/硬件 | `/sys/class/backlight`、`/sys/class/power_supply`、Wayland、输入设备 | 系统 | **只读** | 只读解析、校验范围；不直接写 sysfs；失败降级 |
| L1 系统服务 | BlueZ (`org.bluez`)、power-profiles-daemon (`net.hadess.PowerProfiles`)、systemd-logind、NetworkManager（若存在） | 系统总线 | 只读属性查询；变更走授权工具/标准接口 | 2 秒超时；只接受白名单枚举；不绕过 polkit；不启用第二套网络栈 |
| L2 用户会话服务 | PipeWire/WirePlumber、Fcitx5、Portal、polkit agent、labwc | 用户会话 / Wayland / 会话总线 | 只读状态 + 应用内显式动作 | 按需读取（控制中心打开/操作）；无周期轮询；工具缺失直接跳过 |
| L3 桌面 Shell UI | `mote-shell` 顶栏、tray watcher、tray items、图标/标题 | 用户会话总线（不可信用户数据） | 接收并显示 | 所有 item 数据视为不可信：限长、限尺寸、限数量、去控制字符、超时、缓存、合并 |
| L4 用户配置/策略 | `$XDG_CONFIG_HOME/mote/*`、`mote-config` CLI、provider 切换 | 用户文件 | 读写当前用户配置 | 文件是唯一事实来源；保留未知内容；写前备份/原子写；不建数据库/守护进程 |

顶栏进程不持有 root、不直接修改系统服务、不引入新的系统总线名字（除 `StatusNotifierWatcher` 属于会话总线标准名，且已有 watcher 时退让）。系统层读取只生成窄类型快照（`State`/`List`/`(percent, charging)`），不把原始 D-Bus 值或命令输出直接交给 UI/配置。

## 2. 事件鲁棒性：从“每个信号一次工作”到“合并 + 最终状态校准”

1. **初始/注册快照**：watcher 的 `RegisteredStatusNotifierItems` 变化（注册/注销）触发一次全量列表读取；每个 item 只读 `Status`、`Title`、`IconPixmap`。
2. **增量 item 更新**：`org.kde.StatusNotifierItem` 信号由独立 `MessageIterator` 接收，解析 header 的 `sender + path`，通过 `GetNameOwner` 把 bus name 映射到唯一 owner，再映射到单个 address；只重读该 address，不动其他 item。
3. **去重合并**：50ms 窗口内同一 address 的重复信号合并为一次 pending 更新；连续不同 item 的信号合并为一个批次；批次处理后只发送一次 `Notice::Tray`，且仅当列表实际变化时才唤醒 UI 重绘。
4. **静默最终状态校准**：最后一次 item 事件后 300ms 静默做一次全量 `load_items` 对账，修正漏信号/被动项/顺序/图标变化；若持续有信号导致无法静默，最迟 2 秒强制一次对账（`RECONCILE_MAX`）。
5. **所有者消失清理**：watcher 侧监听 `NameOwnerChanged`，bus name 消失时移除对应 item 并发出 `StatusNotifierItemUnregistered`；host 也清理。只做 `bus + '/'` 前缀匹配，避免 `:1.4` 误删 `:1.40`。
6. **错误隔离**：单个 item 读取失败/超时只跳过或保留旧值，不终止 tray 线程；watcher 线程退出发送 `Ended` 避免半死连接；日志只打印可选托盘不可用，不阻塞 UI。
7. **图标与文本边界**：图标只接受 1–64px、`w*h*4` 长度的 ARGB 数据，选最接近 24px 的候选；按 `address + 像素 hash` 缓存 `Bitmap`，item 消失回收；标题剥除控制字符并截断到 120 字符；最多展示 16 项；watcher 最多保存 64 项/8 host，超出返回 `LimitsExceeded`。
8. **空闲行为**：无周期定时器。面板只在整分钟时钟边界、用户操作、Wayland 事件、tray 变化或系统状态按需刷新时唤醒；控制中心打开/刷新才读系统状态，关闭即释放独立 Wayland 连接与渲染资源。

## 3. 攻击面与对应处理

| 场景/攻击面 | 影响 | 当前处理 | 待加强 |
| --- | --- | --- | --- |
| 恶意 tray 图标超大尺寸/畸形长度 | 内存暴涨/解析拒绝 | 1–64px + 长度校验；缓存回收；无 panic | 图标解码不支持的格式直接回退通用图标（已按长度过滤） |
| 大量 tray 注册项（>16/64） | 面板/ watcher 内存与信号放大 | 显示上限 16、watcher 上限 64、host 上限 8；清理消失 owner | 注册速率限制/审计日志 |
| 信号风暴（多应用同时变更多次） | 重复 D-Bus 读取、重绘、CPU 抖动 | 50ms 合并 + 单批次更新 + 无变化不重绘 + 2s 强制对账 | 针对单个 item 的更细速率限制；对连续风暴的退避 |
| item 服务挂起/超时 | tray 线程长时间阻塞 | D-Bus 方法 2 秒超时；失败跳过；单线程只影响 tray 更新不冻结 UI | 将全量/批量读取改为并行或 `GetAll` 单次属性调用并收紧超时 |
| 恶意 watcher 抢占 `org.kde.StatusNotifierWatcher` | 伪造 tray 内容 | 已有 watcher 时退让（符合标准，不争抢）；所有 item 仍按不可信数据处理 | 同用户恶意进程属于同信任域；未来可校验 watcher 来源/限制地址 |
| 非法 D-Bus 地址/路径/服务名 | 异常调用/前缀误删 | 拒绝控制字符、空白、超长；路径/名字基本语法检查；前缀匹配带 `/` | 用 zbus 的 `BusName`/`ObjectPath` 类型做严格校验 |
| 标题注入控制字符/超长 | UI 排版异常/内存 | 去控制字符、120 字符截断、空回退 address | 多语言截断按字素/宽度复核 |
| 恶意 tray 注册后消失/重名 | 残留幽灵项 | `NameOwnerChanged` 清理 + 每批 `cache.retain` | 主 watcher 信号丢失时靠静默对账修正 |
| 系统读取权限不足/服务缺失 | 控制中心卡顿或错误 | 只读失败返回 `None`/“Unavailable”；工具缺失不 fork；2 秒 D-Bus 超时；CLI 保留回退 | 电池/音量用更细粒度事件驱动；日志可诊断 |
| 系统写入越权 | 安全/权限边界破坏 | 写入全部走用户显式动作 + 现有工具/Linux 权限（brightnessctl、wpctl、bluetoothctl 等），面板永远不 root | 亮度/音量后续评估 logind/PipeWire 标准授权接口；保持最小权限 |
| 系统总线服务响应慢/被替换 | 控制中心刷新阻塞 | 2 秒连接/方法超时，失败回退；读取在后台线程 | 并行读取与取消超时；失败缓存（短 TTL，非轮询） |
| CLI 参数/输出解析 | 命令注入/误解析 | 无 shell；固定参数数组；设备 ID 严格 UUID/MAC 校验；输出白名单枚举 | 逐步用 D-Bus/文件替代 CLI |
| 重复顶栏/退出残留 | 双面板、资源泄漏 | 抽象 socket 单实例；`--panel` 重复启动报错；控制中心关闭释放资源；watcher 名字随进程退出释放 | provider 切换时的显式单实例仲裁 |
| 配置覆盖/损坏 | 用户设置丢失 | 配置文件单一事实来源；保留未知行/注释；备份；原子写；启动器偏好白名单 | 配置 schema 版本与迁移策略 |

## 4. 事件分层处理原则（用户级 vs 系统级）

- **用户级 tray/图标/标题**：事件频率高、数据不可信 → 采用“事件只做触发，状态快照为准”，批量合并 + 增量更新 + 静默/最长延迟全量校准；所有内存结构有硬上限；不让事件回调直接操纵系统。
- **系统级状态**：变化频率低、读取有权限/延迟成本 → 只在用户打开/操作控制中心时按需读取；优先直接只读 sysfs 或标准 D-Bus 属性；写入必须经授权路径；缺服务/缺权限表现为不可用而不是崩溃或提权。
- **系统→UI 单向快照**：系统读取结果经 `State` 白名单进入 UI；UI 动作经 `Action` 枚举再调用系统，不在渲染/绘制阶段读取系统状态（除整分钟顺带电池读取）。
- **配置与策略层**：用户配置和系统状态不混写；CLI 与 GUI 共用同一解析/校验/写入逻辑；不新增常驻更新服务。provider 选择属于用户配置 `$XDG_CONFIG_HOME/mote/bar`（白名单 `ironbar|mote-shell`），默认 `mote-shell`，原生 provider 不可用/崩溃自动回退 Ironbar，`mote-config bar.provider` 提供受控切换。

## 5. 剩余优化空间（按优先级）

1. **D-Bus 属性读取批量化/并行化**：`load_item` 已优先用一次 `Properties.GetAll` 取回 `Status/Title/IconPixmap`，任何属性缺失/类型不符时回退逐属性读取；下一步可做多 item 并行或分批超时，降低恶意/慢 item 对 tray 刷新的阻塞。
2. **watcher 重连与监督（已落地）**：托盘线程失败/事件流结束不再退出，按 500ms→1s→2s→4s→5s 封顶退避重试；每次重试先 `watcher::ensure()`（原 watcher 消失后可接管 `org.kde.StatusNotifierWatcher`），重连后全量加载覆盖旧快照；仅当 UI 通道关闭时线程停止。仍是事件/失败驱动，空闲无轮询。
3. **更细的速率控制**：为单个 address 设置更新配额/退避，防止单个恶意 app 高频残影影响其他 item；合并窗口后只在状态实际变化时读/画（已有 diff）。
4. **内存细节**：`SlotPool` 当前按 `W*H*4`（约 675 KiB）初始化，可改为按面板/弹层实际大小按需分配；`mote-shell` 基线已约 11.6–13.2 MiB PSS，远低于 Ironbar（约 143–208 MiB），但应持续保持不引入新常驻分配。
5. **DBusMenu/右键菜单（基础版已落地）**：右键先读 SNI `Menu` 路径，调用 `AboutToShow(0)` 与 `GetLayout(0,-1,[])`，解析为最多 64 节点、深度 3、标签 80 字符（去控制字符/助记符）的树，用 CPUI context menu 渲染（子菜单/复选项/分隔符；禁用项暂不显示）；点击发送 `com.canonical.dbusmenu.Event(id,"clicked",0,0)`；失败或无菜单时回退 `ContextMenu(0,0)`。菜单只在用户打开时拉取，不常驻；菜单服务调用有 2 秒超时。尚未验证真实第三方菜单与图标字段。
6. **打包与 provider（已落地）**：`mote-shell` 已进入 `mote-session`/`mote-desktop` 依赖并作为 `mote-bar` 默认 provider，Ironbar 作为自动回退与显式替代；systemd user unit 限定最小权限，不加常驻守护进程。
7. **真实环境复测**：在已安装 Mote/HP t628 上测 idle PSS、唤醒、首帧/延迟、多 tray 应用与 DBusMenu 互操作，补齐 16 项以上压力与长时间会话（锁屏/重登/切换）生命周期。

## 5.1 极端输入下的资源硬上限

目标：无论外部输入多混乱，面板内存/工作量有可预测上界；不靠无限缓冲或长时间延迟堆积，而是**限流 + 丢弃 + 最终状态对账**，并记录被限流的攻击速率。

| 维度 | 硬上限/策略 |
| --- | --- |
| 事件通道 | `sync_channel(64)`；队列满时 item 事件 `try_send` 丢弃，watcher 事件阻塞送达；不无限堆积 |
| 信号限流 | 每个 1 秒窗口最多放行 200 条 item 信号；超出直接丢弃（不进入 pending、不解析 header 之后的工作）；首次丢弃及窗口切换时输出 `tray signal rate limit`/`allowed/s dropped/s` 记录（stderr/systemd journal，每秒最多一条，不写盘风暴） |
| 合并/对账 | 50ms 合并窗口（最多 20 次 flush/s）；每批最多更新 4 个 address；300ms 静默对账，最长 2s 强制全量对账（16 项以内） |
| 单次 flush 工作量 | 最多 4 个 `GetAll`（每项 1 次 D-Bus 往返，2 秒连接/方法超时）；全量对账最多 16 个 `GetAll` |
| 列表规模 | watcher 保存最多 64 item、8 host；面板显示/缓存最多 16 item；地址 ≤512 字节、标题 ≤120 字符 |
| 图标内存 | 只接受 1–64px、长度匹配的 ARGB；每项最多 16 KiB 原始像素，16 项缓存上限约 256 KiB（Bitmap 额外开销另计） |
| 菜单 | 仅在打开时读取：≤64 节点、深度 3、标签 ≤80 字符；2 秒超时；不常驻菜单树 |
| 面板自身 | 单顶栏进程 + 按需控制中心连接；空闲仅整分钟时钟 wake；实测 11.6–13.2 MiB PSS、1–2 tick/60s（旧预览 VM） |

说明：D-Bus 守护进程仍会把消息送到本进程，信号线程对每条消息只做 O(1) 计数/限流判断（限流检查仍在解析 header 之前）；超限后不再产生额外的对象分配/属性读取/UI 重绘。CPU 上界与输入消息的到达率线性相关但无内存增长，且 UI 线程不被慢 item 或信号风暴阻塞。

## 6. 场景验证清单

- [x] 旧预览 Live：原生面板空载 PSS ~11.58 MiB、60s 仅 1–2 tick；见 [native-panel.md](evidence/session-metrics-preview-live/native-panel.md)。
- [x] 自带 watcher + 单 item 注册/生命周期清理；见 [native-watcher.md](evidence/session-metrics-preview-live/native-watcher.md)、[tray-lifecycle.md](evidence/session-metrics-preview-live/tray-lifecycle.md)。
- [x] 16 项上限、退出清理、15 项同时 `NewTitle` 合并前后对比；见 [tray-stress.md](evidence/session-metrics-preview-live/tray-stress.md)。
- [x] 3000 次 `NewTitle` 极端风暴：未限流 PSS 约 12.85 MiB / CPU 1040ms；加入 200/s 限流后日志记录 `200 allowed/s, 2800 dropped/s`，CPU 约 330ms、PSS 约 12.74 MiB、无崩溃/残留；见 [tray-burst.md](evidence/session-metrics-preview-live/tray-burst.md) 与 [tray-rate-limit.md](evidence/session-metrics-preview-live/tray-rate-limit.md)。
- [ ] 真实 tray 应用（Fcitx5/网络/音量/聊天类）的图标更新、Passive 状态、右键 DBusMenu。
- [ ] 恶意/慢 item 的超时隔离与 watcher 替换恢复。
- [ ] 已安装 Mote + HP t628 正式 PSS/唤醒/功耗与长时间运行。
