# 系统性能指标与基准测试方法

状态：D0 提案 · 2026-12-18。**本文只有目标、方法、预算框架和待填表项；没有任何实测数字。** 实测从 D1 开始；之前不得在发布说明或渲染中把目标写成已达成成绩。

产品优先级：极快启动（系统与应用）→ 极低内存 → 空闲近零 CPU → 极低功耗 → 流畅统一交互 → 兼容性 → 可靠更新与恢复。性能优化必须服从安全、可靠性和基本功能；“0.1 秒启动到 UI”是产品方向/长期目标，不是首轮硬门槛（沿用 [CPUI 专项计划 D 节](cpui-frontend-parity-checklist.md#d-性能实验与放行规则) 的纪律）。

## 1. 环境固定与记录（每次测试必填）

每次运行或跨版本比较必须记录并固定：

- 硬件：CPU/内存/GPU/存储型号、固件版本、外接显示器/分辨率/刷新率、电源模式（AC/电池）；
- 软件：Arch 上游同步时间（镜像快照日期）、`uname -a`、`pacman -Q` 全量清单、`pacman -Qqe` 显式清单、Mesa/内核/驱动、archiso/内核版本、Mote 包版本；
- 系统配置：内核 cmdline、systemd 启用单元及应用服务（system/user）、Labwc `rc.xml`、字体、主题、缩放、locale、时区、用户配置目录快照；
- 测试数据：目录 fixtures 生成脚本与校验和（空目录、固定普通目录、100,000 空文件、2,000 多媒体文件；fixtures 规则参考 Flea `docs/benchmarks.md`，但不得把 Flea 历史数据当作 Mote 数据）；
- 缓存状态：**冷缓存**与**暖缓存**分开记录。冷缓存定义：重启后未访问目标文件/二进制（不能依赖未授权地清宿主机 page cache；清缓存仅在授权的专用测试机执行）；暖缓存：同一镜像/机器上已跑过一次同负载后再次启动新进程。
- 运行顺序：A/B 交替，组内至少 20 次（应用场景）或 10 次（整机冷启动）；保留失败、超时、崩盘样本，不得剔除后只报成功样本。

虚拟机与真机分开报告：
- **QEMU 虚拟机**：用于构建、安装、功能验收和相对性能检查；不得把虚拟机启动秒数/功耗外推为真机结果。
- **真机**：启动时长、功耗与空闲 CPU 的正式成绩只在目标机型上报告；首次机型清单由维护者确认后冻结。

### 1.1 维护者指定的最低标准参考机（2026-12-18 SSH 只读探测）

| 项目 | 实测记录 |
| --- | --- |
| 整机 | HP t628 Thin Client（HP） |
| CPU | Intel Celeron J1900 @ 1.99GHz，4 核，x86_64 |
| GPU / 显示 | Intel Atom Z36xxx/Z37xxx 核显；HDMI 1920×1080 |
| 内存 / 交换 | MemTotal 3,424,836 kB（约 3.27 GiB，标称 4GB）；探测时 Cinnamon + Firefox 会话 MemAvailable 1,179,416 kB（约 1.13 GiB，非空载基准）；Swap 2,097,148 kB |
| 磁盘 | `/dev/sda3` 根分区 15G（已用 85%）；`/home` 在 `/dev/sdb1` 110G（已用 6%） |
| 网络 / 电源 | 有线 `enp2s0`；无电池（`/sys/class/power_supply` 为空），AC 供电 |
| 当前系统（探测时） | Linux Mint 27（Ubuntu base、apt，非 Arch），内核 7.0.0-48-generic，Cinnamon 6.8.7 X11 + LightDM，zh_CN.UTF-8 + fcitx5 |
| 已装相关组件 | labwc 0.9.3、fuzzel 1.12.0、foot 1.25.0、mako、fastfetch 2.57.1；未安装 ironbar、pacman；Wayland 会话含 `labwc.desktop` |

用途与限制：该机是维护者指定的桌面最低标准硬件门槛（J1900 / 4GB / 1080p / 核显），Mote 桌面必须在此级别可日用；当前系统为 Linux Mint，不是 Arch 目标环境，上述数据只能作为硬件与外围体验基线，不能产生正式 Arch 性能成绩。正式成绩需在一次性环境以 Arch/Mote 构建复测，并按 §1 完整记录环境。

### 1.2 最低标准参考机隔离 Labwc 首轮空载基线（2026-12-18，非 Arch，仅外围参考）

在 HP t628 上用临时 `XDG_RUNTIME_DIR`/`XDG_CONFIG_HOME`/`HOME` 启动隔离的 headless Labwc 会话（`WLR_BACKENDS=headless`、`WLR_RENDERER=pixman`、无用户配置，不触碰原有 Cinnamon 会话）。PSS 取 `/proc/<pid>/smaps_rollup` 的 `Pss`（0.5 s 采样，单位 MiB）；CPU 取 `/proc/<pid>/stat` 的 `utime+stime` 差值（10 ms tick）；上下文切换取 `/proc/<pid>/status` 差值。各组件在同一会话中**依次**启动测量，未同时叠加。

| 组件（Mint 实测版本） | 场景 | 窗口 | PSS 中位 / 峰值 | CPU（窗口内） | 自愿/非自愿切换 |
| --- | --- | --- | --- | --- | --- |
| labwc 0.9.3 | 空会话 | 60.44 s | 20.07 / 20.07 MiB | 0.0000 s（tick 分辨率内 0） | 0 / 0 |
| foot 1.25.0 | `foot -e sleep 120` 一个窗口 | 30.14 s | 10.39 / 10.39 MiB | 0.0000 s | 0 / 0 |
| fuzzel 1.12.0 | 空启动器弹层 idle | 30.15 s | 8.34 / 8.34 MiB | 0.0000 s | 0 / 0 |
| mako | 独立 dbus-run-session 中 idle | 30.09 s | 1.76 / 1.76 MiB | 0.0000 s | 0 / 0 |

说明与限制：单个组件 PSS 不能相加当作整机内存；本机未安装 Ironbar、Thunar、`mote-shell`/`mote-launcher`/`mote-settings`/`mote-software`，因此没有自研 vs 上游对照；首帧/首次操作延迟、多组件叠加、挂载真实面板后的内存与唤醒仍待测。此表只证明参考机上的上游最小栈空载占用，不是 Arch/Mote 正式成绩。

### 1.3 Arch VM foot 1.28.0 初步实测（2026-12-18，QEMU TCG / headless labwc，非正式成绩）

一次性的 Arch VM（`foot 1.28.0-2`、`labwc 0.20.3-2`、`grim 1.5.0-2`、`fcitx5 5.1.25-1`、`noto-fonts-cjk 20240730-1`，kernel `7.3.9-arch1-1`，语言 `zh_CN.UTF-8`），使用 Mote `foot.ini` 副本，headless labwc + `WLR_RENDERER=pixman`。脚本 `tests/desktop/foot-bench`，原始日志与截图：[evidence/foot-terminal](evidence/foot-terminal/README.md)。

| 项目 | 结果 | 口径/限制 |
| --- | --- | --- |
| 启动到命令可执行 | p50 689.43 ms（min 250.99 / max 880.52，5 次） | foot 启动 → `sh -c` 写 marker；不是合成器首帧延迟 |
| 30 秒空闲 | foot PSS 峰值 12.11 MiB；CPU 0.0000 s；上下文切换 0 / 0 | 单进程 `/proc/<pid>` 采样，不是整机内存 |
| PTY 流吞吐 | 8 MiB 用 2028.991 ms，3.94 MiB/s | `cat` 写满 PTY 到 foot reader 完成；TCG/pixman 下仅作相对参考 |
| 中文/CJK | 视觉烟雾通过（`cjk.png`） | 无 OCR/缺字断言；fcitx5 profile 加载 `pinyin` addon，无按键注入 |
| 终端图形协议 | Sixel 通过（红色像素 1152）；Kitty graphics 未渲染（0） | foot 仅支持 Sixel，不支持 Kitty 图形协议；需要 Kitty 图形的工具需单独选型 |

限制：QEMU TCG、headless/pixman 与未加载 Mote 主题的测试会话不能产生正式性能或 UI 成绩；不能替代 HP t628/Arch 真机的 20 次冷/暖缓存采样、合成器首帧探针和真实输入法测试。

## 2. 指标定义与测量方法

### 2.1 系统冷启动

阶段定义（每段使用时间戳，单调时钟；对外报告到 ms）：
1. **固件 → 内核加载**：可用 UEFI/固件日志或串口 `dmesg` 首个时间戳；真机可用外部计时（如串口/示波/高速相机，按可行工具注明）。
2. **内核 → 用户空间交接**：`dmesg` 中 init 切换标记；与 initramfs 相关阶段单列。
3. **用户空间 → 登录提示可用**：`systemd-analyze time` 的 userspace 时间与 `greetd`/`tuigreet` 实际出现可交互登录界面的外部时间分别报告，不混为一个数。
4. **登录凭据 → 桌面可操作**：从提交凭据（或自动登录触发）到 Labwc 首帧 + 面板就绪 + 可响应快捷键并出现可操作效果的时长；需外部观测（脚本/协议）+ 截图证据，不能只靠内部日志“自以为就绪”。

可复现命令（Arch 系统内）：
```bash
systemd-analyze time
systemd-analyze critical-chain
journalctl -b -o short-monotonic
```
冷启动每版本至少 10 次，报中位数和 p95；保留每次原始时间戳。

### 2.2 应用启动（以 Flea、foot、fuzzel 为基线场景）

统一场景：固定窗口尺寸、字体、主题、Locale、显示缩放；同一 XDG 配置副本；确认无旧实例；启动前加载同一目录 fixture。

每次记录三段（单调时钟，ms）：
- **窗口登记**：发出启动命令 → 合成器登记窗口（可由 Labwc/Wayland 调试日志或协议观测；与 Flea 定义的 first window 对齐）；
- **首帧正确内容**：窗口登记 → 首帧含正确内容提交（`wl_surface.commit`/呈现）——空白窗口不算；
- **首次可操作反馈**：脚本在画面呈现后立即发送固定按键序列，测量到选择/状态变化的时间；空目录改测路径栏聚焦。进程内部 render 返回不能替代外部呈现证据。

至少 20 次/场景/缓存状态，冷暖分表，报 p50/p95；失败与超时保留。Flea 对照严格按 `cpui-frontend-parity-checklist.md` 与 Flea `docs/benchmarks.md` 的口径，不自行改定义。

### 2.3 内存

- **空载内存（idle）**：桌面会话稳定后静置 60 秒，取整机 `MemAvailable`（`/proc/meminfo`）和桌面会话进程树的 **PSS 总和**（遍历会话/用户 cgroup 或进程树，读取 `/proc/<pid>/smaps_rollup` 的 `Pss`；采样间隔 200 ms，记录峰值和静置终值）。
- **峰值内存**：工作负载期间（打开 100,000 项目录、媒体预览等）同法采样峰值，并记录回落值（操作结束后 10 秒）。
- **报告口径**：以 PSS/USS 为主，RSS 仅作参考；必须注明采样方式、缺失进程或权限导致漏采的进程（partial PSS 单列）。**不把不同进程 PSS 相加当作真实物理内存绝对值**，仅作一致口径的相对比较；整机可用内存看 `MemAvailable`。系统可用内存与应用 PSS 不相加。
- 记录命令示例：
  ```bash
  grep -E 'MemTotal|MemFree|MemAvailable' /proc/meminfo
  smaps_rollup=/proc/<pid>/smaps_rollup   # 读取 Pss/Pss_Anon/Pss_File/Pss_Shmem
  ```

### 2.3.1 桌面会话内存目标与测量范围（2026-12-18，issue #3）

- **测量范围**：Ironbar、Fcitx5、Portal、音频服务、权限代理与桌面 Shell 的实际内存、唤醒次数和生命周期（登录/重登/锁屏/切换会话/退出），按 §2.3 口径记录整组进程 PSS 总和与整机 `MemAvailable`，不得只测单进程或把不同进程 PSS 相加当物理内存绝对值。
- **目标性质**：不牺牲正常桌面功能时，稳定控制在 300–400 MiB 已经是很有意义的目标；200 MiB 只作为极简配置的探索目标，**不是当前产品承诺**。数值须经 D1 实测并在 §3 冻结后写入预算列，之前不得对外写成成绩。
- **验证要求**：同时记录各组件是否存在重复常驻/重复启动、生命周期归属和空闲唤醒来源；不能靠关闭必要 Portal/输入法/权限代理换取内存数字。
- **首轮 VM 证据**：见 [旧预览 Live ISO 初测](evidence/session-metrics-preview-live/README.md)（带安装程序、QEMU TCG、5 个进程 PSS 不可读；仅初步，不是正式成绩，不能据此判定达到 300–400 MiB）。

### 2.4 空闲 CPU、唤醒与轮询检查

- 会话完全稳定后，静置 60 秒，用同一采样窗口记录：
  - 用户会话/系统 cgroup 的 CPU 时间差（`/sys/fs/cgroup/.../cpu.stat` 的 `usage_usec` 或 `systemd-cgtop`），换算为占总 CPU% 与绝对秒；
  - 进程树上下文切换/唤醒次数（`/proc/<pid>/status` 的 `voluntary_ctxt_switches`/`nonvoluntary_ctxt_switches`；可用 `perf stat -e sched:sched_wakeup` 时另报，需注明工具与权限）；
  - 无输入组：不做任何键鼠操作，避免探针自身唤醒污染。
- **静态审查**：检查所有已启用 system/user 单元、timer、cron、脚本中的轮询循环；不允许新增长周期或短周期轮询（事件驱动替代：inotify、netlink、D-Bus 信号、Wayland 事件、systemd socket/D-Bus 激活）。
- 门槛形式：**空闲 60 秒内无周期性唤醒尖峰、无 timer 轮询**；数值预算在 D1 实测后冻结（见 §3）。

### 2.5 功耗

- 功耗（瓦特）只在真机 + 可靠测量仪器（USB/AC 功率计或经校准的 RAPL 读数，注明方法）条件下报告；
- **CPU 占用率不代表功耗**，虚拟机不报告功耗结论；
- 记录相同负载下 AC 空闲 60 秒、待机/透明（如适用）、典型浏览/播放视频场景；注明屏幕亮度、刷新率、Wi-Fi/蓝牙状态、电源模式；
- 无仪器时写“未测”，不得估算成实测值。

### 2.6 原版 Arch 更新后的兼容性与性能回归

滚动更新是 Mote 的更新方式；每次 Arch 上游变化后按以下流程验证（在一次性 VM 克隆中先做）：

1. 记录更新前 `pacman -Q` 与 `systemd` 单元状态；
2. 克隆 VM 磁盘，运行 `pacman -Syu`（只使用官方仓库），记录升级日志、`pacman -Q` 差异、内核/固件/Mesa/glibc/systemd 变化、`.pacnew`/`.pacsave` 文件；
3. 重启验证：UEFI 引导、greetd/tuigreet 登录、Labwc 会话、面板/启动器/终端/Flea 启动、portal（文件选择/截图）、音频、XWayland、中文输入法（如已纳入）；
4. 复测 §2.1–2.5 中受影响的指标并与上一通过版本对比；
5. 失败处理：记录最小复现、上游包版本与 bug 链接；必要时在升级前暂留旧缓存包用于手动降级（`pacman -U /var/cache/pacman/pkg/...`），通过救援 ISO 进入 `arch-chroot` 修复；
6. 证据归档：升级前后包清单、日志、失败截图/串口日志、结论。

## 3. 预算表（D1 实测后冻结）

下表为**待填预算表**，不是成绩。D0 只固定列、定义与放行规则；D1 在固定环境测出基线并经维护者确认后，把上限/容差填入“预算/判定”列。所有数值都要带单位、样本量、p50/p95 和噪声估计。

| 指标 | 最小系统 A（无桌面） | Labwc 桌面 B | 桌面 + Flea(GPUI) C | CPUI 候选 D | 预算 / 判定（D1 后冻结） |
| --- | --- | --- | --- | --- | --- |
| 冷启动：固件→登录提示（p50/p95，ms，真机） | 待测 | 待测 | — | — | 待定 |
| 冷启动：用户空间→登录提示（ms） | 待测 | 待测 | — | — | 待定 |
| 登录→桌面可操作（p50/p95，ms） | — | 待测 | 待测 | 待测 | 待定 |
| 空载整机 `MemAvailable`（MiB） | 待测 | 待测 | 待测 | 待测 | 待定 |
| 会话进程树 PSS 总和：峰值 / 静置终值（MiB） | 待测 | 待测 | 待测 | 待测 | 待定 |
| 60 秒空闲 CPU 时间（秒 / 占单核%）、唤醒次数 | 待测 | 待测 | 待测 | 待测 | 待定；硬性：无轮询、无定时尖峰 |
| 应用启动：窗口登记 / 首帧正确内容 / 首操作反馈（p50/p95，ms） | — | foot/fuzzel 待测 | Flea(GPUI) 待测 | CPUI 待测 | 待定 |
| 媒体负载峰值/回落 PSS（MiB，2,000 媒体 + 100,000 文本） | — | — | 待测 | 待测 | 待定 |
| 真机空闲功耗 / 典型负载功耗（W） | — | 待测（需仪器） | 待测 | 待测 | 待定；无仪器写未测 |

放行规则（D0 可先确认的部分）：
- 同一版本同环境重复测量的自然波动先用重复跑估计（建议 10 次整机冷启动、20 次应用场景；报告噪声 MAD/区间，不混用单次值）。
- 新版本/候选对上一通过版本：**p50 改善必须超过噪声才可宣称提升；任何指标超出已冻结预算或 p95 尾延迟超容差，判为退化，暂停扩展并定位后复测。** 功能错误不能用速度抵消。
- 一次只改一个变量（内核/桌面/应用/组件分开测）；条件不可对齐时只报告整套组合的差异，不把归因推给单个组件。
- 预算未填、样本不足、口径不齐或落在噪声内一律标“待复测”，不写“通过”。

## 4. 基准工具与文件落位（规划）

- `scripts/measure-session`（2026-12-18 新增，只读采样脚本）：以桌面用户身份在会话稳定后运行 `scripts/measure-session --duration 60 --interval 5 --out <dir>`，读取 `/proc` 输出 `memory.tsv`（`MemAvailable`、目标组件 PSS 总和与当前用户全部进程 PSS）、`processes.tsv`（各组件 pid/ppid/comm/PSS/RSS/上下文切换/CPU ticks/starttime）与 `summary.txt`（峰值/静置 PSS、重复 comm、窗口内唤醒/CPU 增量）；用于 issue #3。锁屏/重登/切换用户前后各跑一次或对比 `processes.tsv` 的 PID/starttime 检查重复常驻与生命周期；`tests/desktop/session-metrics` 用伪造 `/proc` 校验解析与汇总，不依赖 root 或目标机。
- `bench/`：固定负载定义、fixtures 生成/校验脚本、采样脚本（单调时钟、PSS、CPU cgroup、Wayland/合成器窗口事件探测）、结果 JSON/CSV 格式；原始大日志放制品存储并在结果目录留路径。
- 复用 Flea 的 `docs/benchmarks.md` / `tools/flea-field-*` 的方法学而非数值；Flea 相关测试由 Flea 团队维护。
- `tests/desktop/`：功能烟雾测试（登录→面板→启动器→终端→Flea→portal→音频→注销再登录）；`tests/upgrade/`：Arch 滚动更新回归与故障注入。
- CI 限制：GitHub Actions 托管 runner 若无 KVM，仅运行静态校验/容器检查；完整 VM 基准在支持 KVM 的机器执行并附环境记录（当前开发机为 macOS，已有一台局域网 Linux Mint 主机 HP t628 可做外围验证，但不是 Arch 目标环境，不能产生正式 Arch 成绩；详见 §1.1）。

## 5. 未验证项

- 尚未在 Arch 上运行任何测量；以上所有“待测”均为未测。
- 最低标准参考机已定为 HP t628（见 §1.1）；功耗测量仪器、正式成绩目标机型的冻结清单与维护者可投入的重复测试预算未确定。
- 登录→桌面可操作的外部观测方法需在 D1 实现并验证其误差（避免内部日志假阳性）。

## 6. CachyOS：仅对照测试，不改变发行基线

**建议，未实测**：Arch 官方 linux 是 A 组，linux-cachyos 为可选 B 组。保留原生 pacman 更新路径，不默认添加第三方仓库、替换系统包或修改调度器。内核和用户态重编译是不同变量：[CachyOS 内核说明](https://wiki.cachyos.org/features/kernel/) 与 [优化软件源说明](https://wiki.cachyos.org/features/optimized_repos/)。上游工作负载的提升不能直接当作 Mote 桌面收益。

1. 先记录 A/A 噪声和发布预算。在隔离测试机上保留可独立启动的原内核、模块和引导项；确认签名、来源、硬件适配、磁盘空间和恢复路径。不在开发机或用户机器上自动换内核。
2. 仅切换内核及配套模块，记录版本、构建配置和驱动差异。若需替换其他用户态依赖，单列为整栈实验，不归因到内核。保持同一 Mote 构建、用户态、CPU 电源模式、桌面服务、温度条件及负载。按 §1 交替启动与重复采样。
3. 空闲和持续编译负载下分别测：按快捷键到 Launcher 接受首个字符、打开控制中心到首个控件响应、Flea 正确目录可操作时间。报告 p50/p95、失败率、编译完成时间、整机空闲功耗、唤醒次数、PSS 与休眠恢复结果。按负载场景分表，不用吞吐量替代交互延迟。
4. 主指标建议为负载下启动器响应 p95。只有改善大于基线波动且通过预设阈值、没有超预算的功耗或稳定性退化，才考虑可选性能配置。先验证内核升级、外部模块重建和切回官方内核。没有可靠实测则继续官方默认。
5. 如需评估 CPU 指令集编译，先限定在 Mote 自研包并固定内核；保留通用 x86_64 构建。不把 x86-64-v3/v4 或特定微架构优化设为通用镜像最低要求。

## 2026-12-19 · ISO 与登录路径候选（局部实测，非整机成绩）

本节为 D0 目标以外的开发记录。旧样本为 dist/rolling-update-v2 下的 2026.12.18 ISO：4,081,565,696 B；tar 目录中 airootfs.sfs 为 3,536,674,816 B，Live initramfs 为 250,006,755 B。离线 root.squashfs 在 Live 文件系统内，不得重复相加。对应新 ISO 尚未构建。

- 离线目标：仅在干净构建根打包前排除 initramfs-linux.img 和 initramfs-linux-fallback.img。安装器 exec.rs 已在转移到 ESP 前清除暂存 initramfs，随后执行 mkinitcpio -P 并验证两项。保留 Live initramfs、vmlinuz、微码、预设及驱动。日志中的删除字节是压缩前输入量，不等于 ISO 节省量。
- Live：移除另一套 archinstall 的直接选包，保留 arch-install-scripts 与自研安装器，显式保留验收所需 Python。Live 菜单倒计时 10 → 5 秒；不修改已安装系统的 3 秒菜单和恢复项。
- 登录：mote-session 复用会话 UID，XDG 已配置路径不重复调用 mkdir，去空白用 shell 参数展开。保留缺失目录重建、用户映射及输入法和锁屏服务。随 mote-session 新包升级后下次登录生效，无额外迁移。
- 局部 A/B：Darwin arm64，运行 `python3 tests/desktop/userdirs-bench c8aed7e`。同一临时 HOME、9 个含空格和中文的目录、各预热后交替 20 次，每次启动 /bin/sh 执行 init --quiet。旧版中位 65.14 ms（63.22–70.08），候选 20.53 ms（19.79–22.37）。只测已配置目录，不代表首次初始化、Linux 登录、冷启动、PSS 或空闲 CPU。

### 复测与否决条件

1. 固定 D/C、工具链与 Arch 包快照，分别应用与撤销优化补丁；记录实际差异、CI iso-bytes.txt、目标压缩前清理量及最终 ISO 字节数。包集合不同须列差异，不能把新增功能占用算作压缩回退。
2. 一次性 UEFI VM 断网检查 Live 选择与救援、默认安装、拔盘冷启动、正常和 fallback 启动、图形登录、输入法、锁屏及联网完整升级。任一关键能力异常即阻断。
3. 分别记录固件到菜单、菜单等待、内核到登录、登录到面板可交互。每组交替 10 次冷启动，保存 systemd-analyze time 与 critical-chain，不能以菜单缩短代替系统提速。
4. 登录稳定后运行 `scripts/measure-session --duration 60 --interval 5 --out ./session-metrics`，对比组件 PSS、MemAvailable、CPU 时间、上下文切换；异常样本保留。以上整机项目均 NOT_RUN；未取得证据前不以关闭网络、锁屏、输入法或音频换取指标。
