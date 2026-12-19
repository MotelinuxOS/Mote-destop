# GUI 离线安装与已安装桌面实测（2026-12-19）

> 性质：一次性 QEMU UEFI/TCG VM 的功能验收与单次数据采集；**不是正式性能成绩**。GUI 安装使用 `mote-installer` 图形向导，之后仅用安装盘冷启动并登录桌面，采集空闲内存/CPU 与磁盘占用。

## 1. 测试对象与环境

- 源码/ISO：提交 `93954db`（fallback initramfs 修复；本地重建 ISO 时使用同一修复）工作树，本地重建开发 ISO
  - ISO SHA-256：`abebea5582dcf7e9e408f37d4bb0d0c320c60a798073f64d99e34d37bf5fb466`，大小 4,043,681,792 B；`verify-iso.sh --offline-source` 通过（开发密钥 WARNING）
  - 离线源（复用 VM 旧目标根）：manifest SHA-256 `3280e2d927c482ebae92f3c4bf93fc3b792c62597de5a7c7b9f3f8e4e55c21a8`；`root.squashfs` SHA-256 `b15ae4f4ad25e3f382a3d0d2dcd5344b1cb712db7b7bedfae38c8a6dcedc5056`；506 包；**不含 `mote-shell`/`mote-cursors`**（旧目标根），桌面使用旧 Ironbar 配置。
- 宿主：macOS arm64、QEMU 11.1.4、x86_64 TCG（无 KVM/HVF）、OVMF UEFI（`--fresh-ovmf`）、2048 MiB 内存、2 vCPU
- 磁盘：`state-dir` 内全新 32 GiB qcow2；安装时 `--no-network`，VNC 仅绑定 `127.0.0.1`
- 交互：QMP 键盘注入（Tab 聚焦、Enter/Space 激活；本环境无绝对坐标 tablet，因此 GUI 验收也验证了键盘可达性）；QMP `screendump` 抓帧。

## 2. GUI 安装流程（截图）

Live 启动后自动进入 Mote 桌面并打开 `Mote 安装程序`，按 7 步向导完成：

1. **地区与输入**：保持默认（简体中文 / 上海 Asia/Shanghai / 美式键盘 US）。截图 [01-location.png](01-location.png)
2. **安装来源**：自动校验离线清单、签名与镜像摘要，显示“离线镜像可用”（2026.12.18 / x86_64 / root.squashfs / 1.6 GiB / 3.4 GiB）。截图 [02-source-verified.png](02-source-verified.png)
3. **软件选择**：默认推荐 `Foot` 与 `Thunar`，离线镜像均包含，未修改。核对页确认软件为 `Foot、Thunar`。
4. **目标磁盘**：选择探测到的空白整盘 `磁盘 · 32 GiB · /dev/vda`（GPT 预览：ESP FAT32 512 MiB + 根分区 ext4 31.5 GiB）。截图 [03-disk-selected.png](03-disk-selected.png)
5. **本地账户**：用户名 `mote`、计算机名 `mote`，输入并确认测试密码（界面仅显示掩码）。截图 [04-account.png](04-account.png)
6. **核对方案**：确认安装来源“离线镜像 · 2026.12.18”、软件、目标磁盘、UEFI/systemd-boot/ext4/ESP 512 MiB、用户/主机名，勾选“我已核对目标磁盘和安装方案”。截图 [05-review.png](05-review.png)
7. **安装**：
   - 点击“开始安装”后，图形界面启动特权执行器并完成 preflight，显示“可以写入”；点击“开始写入磁盘”（截图 [06-ready-to-write.png](06-ready-to-write.png)）。
   - 进度页依次显示 `deploy`、`configure`、`initramfs` 等阶段（[07-installing-deploy.png](07-installing-deploy.png)、[08-installing-configure.png](08-installing-configure.png)、[09-installing-initramfs.png](09-installing-initramfs.png)）。
   - 最终显示“安装完成：Mote Linux 已安装完成。”，提供“重启计算机/关闭窗口”按钮（[10-install-done.png](10-install-done.png)）。
   - 期间静置约 5 分钟后 Mote 屏保（Mote Grid 时钟）自动锁定屏幕；按键后返回安装窗口（[11-screensaver-idle.png](11-screensaver-idle.png)）。
- 说明：本次未对 GUI 写入路径做独立事件时间戳采集；相同后端执行器的直接串口验收实测为 `verified→done` 305.894 s（见 [rolling-update-v3](../rolling-update-v3/README.md)）。GUI 页面从 03:43 开始写入，至 03:49 窗口显示完成（含屏保遮挡与抓帧等待，不能当精确耗时）。
- 本轮发现的 UI 文案问题：第 2 步标题下的旧提示仍写“离线镜像安装待接入 D1 产物”；已在源码 `main.rs` 的 `STEP_HINTS` 修正，但**未进入本次已构建的 ISO**，需下次重建。

## 3. 安装后冷启动与桌面体验

- 停止 Live 虚拟机后仅保留安装盘冷启动（不挂 ISO、新 OVMF vars、`--no-network`、2048 MiB / 2 vCPU TCG）。
- 启动约 134.1 s 后抓帧已显示 `tuigreet` 登录界面（这是第一次抓帧确认时间，非精确首帧时间）：[12-installed-login.png](12-installed-login.png)。
- 用 `mote` / 测试密码经键盘登录进入 Mote 桌面：[13-installed-desktop.png](13-installed-desktop.png)。Wayland/fcitx5 诊断通知正常出现。
- 使用体验：
  - `W-Return` 打开终端（foot）：[14-terminal.png](14-terminal.png)。
  - `W-space` 打开启动器（fuzzel），搜索 `mote` 显示“Mote 设置 / Mote 软件中心”：[15-launcher-mote.png](15-launcher-mote.png)。
  - 启动“Mote 设置”窗口成功显示默认应用页：[16-settings.png](16-settings.png)。
- 视觉限制：该旧目标根底部左角仍显示字符方块（旧 session/Ironbar 配置遗留）；最新 `target-packages.x86_64` 已包含 `mote-shell` 等新包，需要重建离线源后复测。

## 4. 已安装桌面的内存、CPU、占用数据

采集状态：登录后桌面稳定运行；终端 foot 与 bash 用于输入命令（计入原始 PSS，阅读时需扣除测量工具开销）；随后又打开了启动器与 Mote 设置（以下空闲 CPU 采样在设置打开前完成）。

### 4.1 内存

| 指标 | 实测值 | 截图 |
| --- | --- | --- |
| Guest 总内存 | 1,999,076 KiB（约 1,952 MiB；QEMU 分配 2048 MiB） | [19-metrics-meminfo.png](19-metrics-meminfo.png) |
| `MemFree` | 587,800 KiB（约 574 MiB） | 同上 |
| `MemAvailable` | 1,466,328 KiB（约 1,431.96 MiB） | 同上 |
| `free -m` | total 1952 / used 520 / free 574 / shared 21 / buff-cache 1027 / available 1432 MiB；Swap 0 | [20-metrics-pss-total-disk.png](20-metrics-pss-total-disk.png) |
| 可读进程 PSS 总和（全部） | 413,585 KiB ≈ **403.9 MiB**（因权限不可读的进程未计入） | 同上 |
| UID 1000 可读进程 PSS 总和 | 413,478 KiB ≈ **403.8 MiB**（包含测量用 foot 30.7 + bash 1.4 MiB） | [21-metrics-user-pss-counts.png](21-metrics-user-pss-counts.png) |

**PSS Top（可读进程，KiB → MiB）** — 完整截图 [18-metrics-pss-top.png](18-metrics-pss-top.png)：

| 进程 | PSS (KiB) | 约 MiB | 备注 |
| --- | ---: | ---: | --- |
| ironbar | 222,392 | 217.18 | 旧顶栏，占可读 PSS 总和约 54% |
| fcitx5 | 69,518 | 67.89 | 输入法 |
| foot | 31,428 | 30.69 | 测量用终端 |
| Xwayland | 17,682 | 17.27 | |
| xdg-desktop-portal | 11,076 | 10.82 | |
| mako | 11,059 | 10.80 | 通知 |
| polkit-gnome-authentication-agent | 10,894 | 10.64 | |
| wireplumber | 9,222 | 9.01 | |
| xdg-desktop-portal（第二实例） | 6,741 | 6.58 | backends（portal/GTK/WLR） |
| pipewire | 4,343 | 4.24 | |
| swaybg | 4,195 | 4.10 | |
| pipewire-pulse | 2,452 | 2.39 | |
| xdg-document-portal | 1,835 | 1.79 | |
| bash | 1,419 | 1.39 | 测量 shell |
| at-spi2-registryd | 1,200 | 1.17 | |
| mote-bar | 1,168 | 1.14 | 旧会话监督脚本 |
| at-spi-bus-launcher | 1,157 | 1.13 | |

- 不可读 PSS 的进程未计入（例如 `labwc`：`ps` RSS 83,380 KiB，约 81.4 MiB；以及系统 root 服务）；PSS 总和只是同口径相对值，不等同于整机物理内存。
- 减去测量用 foot+bash（约 32.1 MiB）后，其余可读桌面 PSS ≈371.7 MiB；其中 Ironbar 仍占 217.2 MiB。
- RSS Top 参考截图 [17-metrics-rss-top.png](17-metrics-rss-top.png)：ironbar 224,492 KiB、fcitx5 85,356、labwc 83,380、foot 59,592、Xwayland 36,440、polkit-gnome 32,696、xdg-desktop-portal 32,464、mako 28,380、portal 22,696、wireplumber 22,348、systemd-journal 17,600 等（RSS 含共享页，不可相加当物理占用）。

### 4.2 空闲 CPU / 唤醒（60 秒，`vmstat 5 13`）

截图 [22-metrics-vmstat-60s.png](22-metrics-vmstat-60s.png)。初始行是自启动以来的汇总（us 3 / sy 4 / id 92）；其后 12 个 5 秒窗口：

| 指标 | 观测值 |
| --- | --- |
| CPU 分布 | 典型 `us 0% / sy 2% / id 98%`；一个样本 `sy 4% / id 94%`（可能与本机 QMP 抓帧时间重叠）；`wa 0% / st 0% / gu 0%` |
| 可运行/阻塞进程 | `r` 大多数 0（一个样本 1），`b` 均为 0 |
| 中断 (`in`) | 约 147–229 次/秒（多数 150–165） |
| 上下文切换 (`cs`) | 约 54–70 次/秒（多数 57–65） |
| 交换 / 块 IO | `si=so=0`、`bi=bo=0`（所有采样） |
| 空闲内存 / Cache | free ≈587,716–587,728 KiB；buff 15,144 KiB；cache ≈1,037,340–1,037,384 KiB，60 秒内基本稳定 |
| 屏保 | 约 300 s 无输入进入 Mote Grid 屏保时钟；按键可唤醒 |

### 4.3 磁盘占用

截图 [20-metrics-pss-total-disk.png](20-metrics-pss-total-disk.png)：

| 挂载点 | 设备 | 大小 | 已用 | 可用 | 使用率 |
| --- | --- | ---: | ---: | ---: | ---: |
| `/` | `/dev/vda2` ext4 | 31 GiB | 3.6 GiB | 26 GiB | 13% |
| `/boot` | `/dev/vda1` FAT32 ESP | 511 MiB | 269 MiB | 243 MiB | 53% |

ESP 使用率较高是因为安装了 default + fallback 两个 initramfs（含 microcode/Plymouth）与 systemd-boot 文件；是当前固定 512 MiB ESP 的基线占用。

## 5. 与既有数据的对照与限制

- 旧预览 Live 会话数据（[session-metrics-preview-live/README.md](../session-metrics-preview-live/README.md)，3072 MiB / 旧 ISO / 带安装程序）中 Ironbar PSS 约 190.25 MiB、可读用户进程 PSS 319.71 MiB；本次已安装桌面（2048 MiB、旧目标根、无安装程序、带测量终端与更多 portal 进程）Ironbar 约 217.18 MiB、可读 PSS 约 403.8 MiB。两者环境/负载不同，只能作观察，不能直接当 A/B 性能损耗。
- 既有原生 `mote-shell --panel` 预览数据（[native-panel.md](../session-metrics-preview-live/native-panel.md)、[native-watcher.md](../session-metrics-preview-live/native-watcher.md)）PSS 约 11.6–12.5 MiB，对比 Ironbar 约 190–208 MiB；但本次安装的旧离线源**不含 `mote-shell`**，尚未在已安装桌面验证原生顶栏的完整功能/内存。需要重建当前 `target-packages.x86_64` 离线源后复测。
- **后续更新（2026-12-19）**：已在该已安装 VM 盘上换入更新后的自研 `mote-shell`（并做视觉美化/深色默认外观 seed），实测 `mote-shell` PSS 15.81 MiB（原 Ironbar 217.18 MiB）、UID 1000 可读 PSS 212.6 MiB（原 403.8 MiB）、`MemAvailable` 1539.36 MiB（原 1431.96 MiB）、60s 空闲约 99–100% idle；详见 [自研顶栏实测与美化](../native-bar-beautify-2026-12-19/README.md)。
- 本数据是单次 QEMU TCG 样本，非真机；未做多轮 p50/p95、功耗、USB/真实 NVMe 或 HP t628 参考机测试；R02 性能预算仍未冻结。
- 仅有可读 PSS 的进程计入总和；labwc 等进程 PSS 不可读（RSS 83.4 MiB 供参考）。
- GUI 验收用键盘导航完成（Tab/Enter/Space），未使用鼠标逐页点击；未运行 `installed-system-check.sh`；仅完成安装→冷启动→登录→桌面/终端的链路与上述采样。
