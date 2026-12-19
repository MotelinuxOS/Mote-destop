# Mote Shell · Panel & Control Center

默认只打开控制中心。原生 CPUI 顶栏现在是 Mote 的默认 `panel` provider，Ironbar 保留为自动回退与手动替代；实现分析与原生化改进点见 [Mote 自有原生顶栏研究](../../docs/mote-shell-native-bar-research.md)。

默认 provider：`mote-bar.service` 默认启动 `mote-shell --panel`；缺失或反复崩溃时回退 Ironbar。需要显式指定时运行 `mote-config set bar.provider=mote-shell|ironbar`（写入 `$XDG_CONFIG_HOME/mote/bar`），再执行 `mote-session-control apply` 重启当前 bar。CPUI 与 cpui-test 使用同一 0.4.0 源码提交 ac063fe8，依赖由 Cargo.lock 固定。未修改 Flea 或会话启动配置。

- 预览：`cargo run --locked -- --preview`。非 Linux 默认也是预览，控件只改变进程内示例值。
- Arch 实机：`cargo run --locked`。用户操作会影响当前会话。Esc 退出。预览图见 [macOS 测试渲染](tests/snapshots/macos/control.png)。
- 测试：`cargo test --locked`；macOS 图像复核：`cargo test --locked -- --include-ignored`。Linux 类型检查不能代替 Labwc 实测。

真实顶栏和控制中心在启动时读取相邻 [mote-style](../mote-style/README.md) 的共享配置，已运行的顶栏需重启才生效。预览不读取用户偏好。

## 原生顶栏

![宽屏](tests/snapshots/macos/panel.png)
![紧凑](tests/snapshots/macos/panel-small.png)

| 命令 | 行为 |
| --- | --- |
| `cargo run --locked -- --panel --preview` | 窗口预览，工作区、日期和时间为示例；点击 Mote 只显示提示，右侧打开独立控制中心预览 |
| `cargo run --release --locked -- --panel` | Linux 上启动真实 Layer Shell 顶栏；非 Linux 自动使用预览 |
| `cargo run --locked -- --popup --preview` | Linux 上单独验证控制中心弹层，不改设备 |

**Linux 试用**：选用一次性 Labwc 会话，不与已有顶栏同时占用上边缘。前台运行 --panel，不写用户配置。退出用启动终端的 Ctrl+C；若手动停止过旧面板，再用原方式启动它。本程序不会禁用、安装或移除其他面板。

- 单个输出、42 逻辑像素高、顶部预留空间，不抢键盘。面板和按需打开的控制中心在同一进程中，控制中心关闭时释放其独立 Wayland 连接及绘制资源。
- 左侧 Mote 每次点击都按环境变量 MOTE_LAUNCHER → Mote 设置写入的 `$XDG_CONFIG_HOME/mote/launcher`（只识别 fuzzel、mote-launcher）→ 自动选择的顺序处理。自动时优先调用 fuzzel，找不到时才回退 mote-launcher；可用 `MOTE_LAUNCHER=mote-launcher` 显式固定选择；用 `MOTE_LAUNCHER=wofi` 指定其他可执行文件（不解析 shell 参数，需参数时使用自己的启动脚本）。不自动安装依赖。
- 工作区来自 ext-workspace-v1，合成器不支持时隐藏。按协议上报顺序编号，不区分输出组。按激活能力决定是否允许切换，收到 done 后更新。
- 时钟按本地时间显示，下一分钟边界才请求重绘；点击切换日期。无后台时间查询命令。
- 托盘接入并按需提供 `org.kde.StatusNotifierWatcher`（已有 watcher 时退让）。最多读取 16 项，按可用宽度展示；支持 IconPixmap、左键 Activate、右键 DBusMenu、item 信号增量更新与 watcher 退避重连，缺图用通用图标；没有 watcher 时仍可用其他功能。
- 顶栏只支持一个进程实例。默认切换后仍建议在 HP t628 真机复测 PSS、功耗、首帧与第三方托盘菜单互操作。

**面板真机验收**：验证顶边留白、重复启动、合成器工作区增删及激活、fuzzel 启动和取消、托盘注册/退出、点击收起控制中心，检查关闭后是否释放内存。记录相同 Labwc 会话下与 Ironbar 的空闲 CPU、PSS、唤醒和首次打开延迟；托盘依赖进程纳入两端统计。

## 系统接口

打开、刷新和操作后才读取。工作线程结束唤醒 CPUI；没有周期轮询。使用 coreutils 的 timeout，连接操作限时 11 秒，其他工具调用限时 3 秒，必要时再给 1 秒退出。无需 sudo。不可读取时禁用，不安装依赖、不替换系统服务。

| 控件 | 外部工具 | 边界 |
|---|---|---|
| 亮度 | brightnessctl | backlight 类，写入最低 5% |
| 音量和静音 | wpctl | 默认输出，写入最高 100% |
| 无线开关 | nmcli | 仅 NetworkManager；纯 iwd 会话暂不可用 |
| 蓝牙开关 | bluetoothctl | 默认适配器；连接/断开已配对设备，不发起新配对 |
| 电源 | powerprofilesctl | 不支持的模式可能被拒绝，按回读结果显示 |

## Wayland 弹层与面板（实验）

在 Arch + Labwc 上先运行 `cargo run --locked -- --popup --preview`。默认打开普通窗口；不支持 Layer Shell 时去掉 --popup。普通 macOS 预览不创建 Wayland 连接。

- `--popup` 直接使用 SCTK Layer Shell，CPUI Offscreen 绘制到共享内存。右上锚定，不申请独占空间。输出由合成器决定，当前按整数倍缩放，不保证多屏与面板同屏。键盘 OnDemand：获得焦点后失焦退出；未获得焦点时可再次执行相同命令收起。设备页 Esc 返回，首页 Esc 关闭。仅支持基础导航键，不支持文本输入。
- 同一 Wayland 会话再次执行相同模式会请求关闭已有弹层，预览与实机独立。工作线程通过 calloop 唤醒，空闲无状态轮询。退出窗口不撤销已经提交的系统操作。
- 目标机用 `cargo build --release --locked`，把 release 二进制安装到面板能查找到的 PATH。把 [Ironbar 示例](integration/ironbar.json) 的 end 数组项追加到用户配置，不覆盖原文件。可先给 on_click 末尾追加 --preview 测试。另有 [桌面入口](integration/mote-control.desktop)。本目录不自动更改会话、不注册系统服务。
- Devices 仅按需枚举已保存的 NetworkManager Wi-Fi 配置与 BlueZ 已配对设备，不扫描附近设备、不接收密码。Wi-Fi 名称是配置名称。仅使用 UUID 或蓝牙地址向工具传参，不拼接 shell 命令。操作后回读验证；系统变更用 Refresh 查看。见[设备页预览](tests/snapshots/macos/devices.png)。
- 默认 systemd-networkd / iwd 环境没有 NetworkManager 时 Wi-Fi 项不可用，勿为了测试同时启用两套网络管理器。不得将此版本替换成默认网络前端。

## 真机验收清单（尚未执行）

1. 在独立 Arch 会话启动 Ironbar，验证右侧按钮打开、二次点击收起、失焦后重新打开和 Esc；比较 1×、2× 与混合缩放，切换输出。检查进程退出与空闲 CPU、PSS。
2. 先以预览模式试拖滑块和设备页；接着在授权测试机器上验证缺失服务、拒绝权限、断联与超时。网络切换只能在本地操作，不能影响远程会话。
3. 复核纯 iwd 下不可用提示。直接 iwd 支持、外部变更订阅、分数缩放和同屏选择尚待开发。
