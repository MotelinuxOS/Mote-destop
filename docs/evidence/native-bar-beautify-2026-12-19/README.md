# 自研 `mote-shell` 顶栏实测与详细美化（2026-12-19）

## 1. 为什么此前截图里的 BAR 是 Ironbar

此前 [GUI 离线安装与桌面实测](../gui-offline-install-desktop/README.md) 使用的 ISO 复用了 Arch 构建机上的**旧离线目标根（506 包）**，该目标根早于 `mote-shell`、`mote-cursors` 等自研包加入，安装后仍启动旧 `mote-bar`/Ironbar。当前仓库源码和 CI 已把 `mote-shell` 设为默认 provider（`mote-bar` 首选 `mote-shell`，缺失/崩溃才回退 Ironbar；`mote-config set bar.provider` 可切换），最新 `target-packages.x86_64` 也包含 `mote-shell`。

本次在**同一已安装 VM 磁盘**上实际换入更新后的自研 `mote-shell` 二进制并停止 Ironbar，验证了自研顶栏在已安装桌面的真实运行、视觉与资源占用；同时把新源码里的默认外观 seed、壁纸、字体与顶栏布局一起验证。

## 2. 本次源码改动（已写入仓库源码）

- `components/mote-shell/src/panel.rs`
  - 顶栏高度 40 → **42 逻辑像素**（符合 [Mote Grid 视觉合同](../../grid-desktop.md) 的 42px 基准），保留 `exclusive_zone` 与整分钟唤醒。
  - 面板容器使用 `bg_surface` 表面色 + 1px `ui.separator()` 底边线；左侧品牌锁定区（Mote logo + semibold 文本、ghost 按钮，窄屏只显示 logo）。
  - 品牌与工作区之间、状态区/控制中心之间加入 1px 垂直分隔线；工作区以带边框的紧凑组呈现（28px 高、2px 间距、active 用 accent primary、urgent 用 outline、不可激活时禁用）。
  - 中央时钟改为 muted 底色的紧凑徽标（Clock/Calendar 图标 + medium 字体，点击仍切换时间/日期，下一分钟才唤醒重绘）。
  - 右侧托盘保持事件驱动/上限计数；电池改为 small outline 控件（≤15% 使用 danger 变体，窄屏 icon-only）；Control Center 改为 small outline 控件（Settings 图标 + 文本 + ChevronDown，窄屏 icon-only），与左侧风格统一；demo 的 Preview/提示消息改为小徽标。
  - CPUI 预览快照同步：`components/mote-shell/tests/snapshots/macos/panel*.png`（新增 dark / dark-status 快照）。
- `packages/mote-session/appearance` + `PKGBUILD` + `mote-session-startup`
  - 安装 `/usr/share/mote/config/appearance`（`mode=dark`, `accent=iris`, `motion=normal`），首次会话由 `seed_user_config` 写入 `$XDG_CONFIG_HOME/mote/appearance`（已有用户配置不覆盖，可在设置里切换浅色/强调色）。
- `components/mote-style/README.md` 同步说明桌面首次默认 seed 深色鸢尾紫；`mote-shell` PKGBUILD pkgrel 3，`mote-session` pkgrel 6；`tests/desktop/session-scripts` 增加默认外观 seed/安装断言；`mote-shell` README 高度改 42。

## 3. 真实 VM 运行方法与截图

- 环境沿用 [GUI 安装实测](../gui-offline-install-desktop/README.md) 的已安装 VM 盘：macOS arm64、QEMU TCG、OVMF UEFI、2048 MiB、2 vCPU、无网络；另挂只读 payload CD（包含本地交叉编译的同源码 `mote-shell` release 二进制、`MoteDisplay-Regular.ttf` 与重新渲染的 Mote Grid 壁纸），以保证视觉素材完整。
- 在已安装桌面停止旧 `mote-bar`/Ironbar，设置用户外观 `mode=dark/accent=iris/motion=normal`，运行 `mote-shell --panel`；固定后重新渲染并替换 Mote Grid 壁纸（修复旧根左下角字符方块）。截图：
  - [01-native-bar-desktop.png](01-native-bar-desktop.png)：自研深色顶栏实际桌面（Mote logo/工作区 1、中央时钟徽标、右侧托盘图标与控件、底边毛发线、左下 `GRID / 01` 正常）。
  - [05-preview-dark.png](05-preview-dark.png)、[06-preview-dark-status.png](06-preview-dark-status.png)：CPUI 预览（含示例托盘/电池）；[07-preview-light.png](07-preview-light.png)、[08-preview-compact.png](08-preview-compact.png)：浅色与 420px 紧凑布局。
- CPUI 单测/预览快照：`cargo test --locked --offline -- --include-ignored`（13 passed / 2 ignored 含手动快照生成）；Linux 交叉编译 `cargo build --release --locked --offline --target x86_64-unknown-linux-gnu` 成功；`bash tests/desktop/session-scripts`、`bash tests/installer/static.sh` 通过。

## 4. 实测数据（同一已安装 VM、QEMU TCG 单样本）

所有比的左侧是同一盘此前 Ironbar 桌面（旧离线源、旧 Ironbar 配置），右侧是本次自研 `mote-shell` 顶栏（深色外观、最新壁纸/字体）。两者均为终端 foot 打开时的采样；PSS 为 `/proc/<pid>/smaps_rollup` 的 `Pss`，不可读 PSS 进程（如 labwc）未计入。

| 指标 | 旧 Ironbar | 自研 `mote-shell` | 变化 |
| --- | ---: | ---: | ---: |
| 顶栏进程 PSS | 222,392 KiB（217.18 MiB） | **16,188 KiB（15.81 MiB）** | **-206,204 KiB / -201.4 MiB** |
| 顶栏进程 RSS | 224,492 KiB（219.2 MiB） | **27,196 KiB（26.56 MiB）** | **-197,296 KiB / -192.7 MiB** |
| UID 1000 可读进程 PSS 总和 | 413,478 KiB（403.8 MiB） | **217,745 KiB（212.6 MiB）** | **-195,733 KiB / -191.1 MiB** |
| `MemAvailable` | 1,466,328 KiB（1431.96 MiB） | **1,576,308 KiB（1539.36 MiB）** | **+109,980 KiB / +107.4 MiB** |
| 空闲 60 秒 CPU（`vmstat 5 13`） | `us 0 / sy 2 / id 98` 典型（单样本 sy 4/id 94） | `us 0 / sy 0–1 / id 99–100`（多数 100） | 更低系统占用（单样本） |
| 上下文切换 (`cs`) | 约 54–70/s | 约 44–68/s | 略低 |
| 中断 (`in`) | 约 147–229/s | 约 122–145/s | 略低 |
| 内存 free / cache（60s 采样） | free ~587,716–587,728 KiB；cache ~1,037,340–1,037,384 KiB | free 752,112 KiB；cache 992,256 KiB | free +160.5 MiB（含进程释放） |
| Swap / 块 IO | 0 / 0 | 0 / 0 | 持平 |

原始截图：
- 内存/RSS：[02-native-bar-memory-rss.png](02-native-bar-memory-rss.png)（`MemTotal=1,999,076 KiB`，`MemAvailable=1,576,308 KiB`，`USER_PSS_KB=217,745`，`mote-shell` PID 1109 RSS=27,196 KiB）
- 顶栏 PSS：[03-native-bar-pss.png](03-native-bar-pss.png)（`PSS_KB=16188`, `PSS_MIB=15.8086`）
- 60 秒空闲 `vmstat`：[04-native-bar-vmstat-60s.png](04-native-bar-vmstat-60s.png)

旧 Ironbar 基线见 [GUI 离线安装与桌面实测 §4](../gui-offline-install-desktop/README.md#4-已安装桌面的内存cpu占用数据)，对应原始截图：[17-metrics-rss-top.png](../gui-offline-install-desktop/17-metrics-rss-top.png)、[18-metrics-pss-top.png](../gui-offline-install-desktop/18-metrics-pss-top.png)、[20-metrics-pss-total-disk.png](../gui-offline-install-desktop/20-metrics-pss-total-disk.png)、[22-metrics-vmstat-60s.png](../gui-offline-install-desktop/22-metrics-vmstat-60s.png)。

## 5. 冷启动与纯桌面（不启动软件）数据

- 环境：同一已安装盘，自研 `mote-shell` 通过用户 `mote-bar.service` override 随会话自动启动；仅磁盘、无 ISO、新 OVMF vars、无网络、2048 MiB / 2 vCPU QEMU TCG、`--fresh-ovmf` 等价条件。
- **开机时间（墙钟，QMP 抓帧轮询）**：
  - QEMU 启动 → `tuigreet` 登录界面出现：**29.34 s**（1 s 轮询；`12-coldboot-login.png`）
  - 提交登录凭据 → 桌面可操作（壁纸+自研栏出现）：**7.99 s**（约 0.7 s 轮询；含认证与会话启动）
  - 系统内部 `systemd-analyze time`：**2.054 s (kernel) + 3.454 s (initrd) + 11.850 s (userspace) = 17.359 s**；`graphical.target reached after 11.845 s in userspace`（不含 OVMF 固件耗时）。QEMU TCG 数字只作 VM 参考。
- **纯桌面内存（无终端、无应用；脚本在终端退出后静置 8 s 采样；含测量 sh 约 1.4 MiB）**：

| 指标 | 数值 |
| --- | ---: |
| `MemTotal` | 1,999,076 KiB（1952.2 MiB） |
| `MemFree` | 1,145,916 KiB（1119.1 MiB） |
| `MemAvailable` | **1,609,420 KiB（1571.70 MiB）** |
| `free -m` | total 1952 / used 380 / free 1119 / shared 18 / buff-cache 615 / available 1571 |
| Swap | 0 |
| UID 1000 可读进程 PSS 总和 | **190,059 KiB（185.60 MiB）**（含测量 sh 1,434 KiB；不可读的 labwc 等未计入） |
| `mote-shell --panel` PSS / RSS | **15,517 KiB（15.15 MiB）** / **22,880 KiB（22.34 MiB）** |

  可读 PSS Top（截图可见部分）：mako 20,737、xdg-desktop-portal 11,988、polkit-gnome 11,942、wireplumber 9,696、xdg-desktop-portal 7,207、pipewire 4,377、swaybg 4,318、pipewire-pulse 2,380、xdg-document-portal 2,002、xdg-desktop-portal 1,553、sh 1,434、at-spi2-registryd 1,231、at-spi-bus-launcher 1,211、xdg-permission-store 1,206、dbus-broker 734/503/478 KiB。`ps` RSS 参考：fcitx5 85,616、labwc 80,592、mako 40,036、Xwayland 36,604、mote-shell 22,880、polkit-gnome 32,812、portal 32,356 等 KiB。终端滚动覆盖了 PSS 列表最上方若干行（总数 190,059 KiB 已包含全部可读进程）。

- **空闲 60 秒（无终端，`vmstat 5 13` 12 个 5 s 样本）**：典型 `us 0 / sy 1 / id 99`（首行启动汇总 us3/sy5/id92）；`r` 多数 0（一个样本 1），`b` 0；中断约 43–55/s，上下文切换约 37–54/s；swap/块 IO 全 0；free 约 1,139,936–1,146,044 KiB，buff ~14,568 KiB，cache 约 619,412–619,440 KiB。
- 截图：[09-idle-noapps-meminfo.png](09-idle-noapps-meminfo.png)、[10-idle-noapps-pss.png](10-idle-noapps-pss.png)、[11-idle-noapps-boot-vmstat.png](11-idle-noapps-boot-vmstat.png)、[12-coldboot-login.png](12-coldboot-login.png)、[13-autostart-desktop.png](13-autostart-desktop.png)；原始时间 `boot-timing.txt`。

## 6. 限制与后续

- 本次通过已安装 VM 磁盘 + 只读 payload CD 验证自研二进制与视觉；**尚未**用当前最新 `target-packages.x86_64` 重建离线源/ISO 复测“默认 provider + 首次登录 seed 深色”完整安装链路。
- 旧离线根仍缺少最新 `mote-session`/`mote-cursors`/`mote-branding` 等包；payload 中手动复制了字体/壁纸并重启 Ironbar 之外的旧组件。完整最新 ISO 重测仍需执行。
- 数据是单次 QEMU TCG 2048 MiB 样本，不是正式性能预算；未做真机、20 次 p50/p95、功耗、125%/150%/200% 缩放、多屏与电池/音量真实硬件验证。
- 本次未做鼠标点击测试（通过键盘与控制中心预览/快照验证）；Control Center 弹层交互仍待后续在完整 ISO 复测。
