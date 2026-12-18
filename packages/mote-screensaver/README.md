# mote-screensaver

Mote Grid 空闲屏保动画：轻量 Wayland `wlr-layer-shell` 客户端，只用 CPUI 绘制纯色与矢量图形，不加载全屏位图，不依赖 WebView。

![Mote Grid idle screensaver](preview.png)

## 视觉

延续 Plymouth 启动画面、官网和核心设计页的 Mote Grid 语言：

- 纯色 `#101015` 画布、`#35353E` 1px 外框、Mint `#70D6BC` 角标与六边形 M 标识。
- 右上 Iris/当前强调色 3×3 网格标记，左下 `MOTE LINUX / IDLE` 标识与细线。
- Mote Display SC 大时钟（字体子集嵌入二进制，约 42 KB）。
- 11 个 Mote Grid 方格节点，一个强调色高亮节点逐格扫描；每 700 ms 前进一格。
- 系统启用“减弱动态”时停止扫描，只保留静态画面与分钟更新。
- 强调色读取 `$XDG_CONFIG_HOME/mote/appearance`；深色近黑底保持与启动/锁屏一致。

## 安全边界

- **不是认证界面**：不接收密码、不改 PAM、不冒充锁屏。真正的锁屏仍由 `swaylock` 完成。
- 会话由 `mote-idle` 读取 `$XDG_CONFIG_HOME/mote/screensaver` 后 `exec swayidle`：默认空闲 300 秒启动屏保，600 秒后先关闭屏保再执行 `mote-wallpaper lock`（`swaylock`）。
- 配置可通过 `mote-config` 修改：`screensaver.enabled=on|off`、`screensaver.timeout=30..86400`、`screensaver.lock_timeout=60..86400`（须大于 `timeout`）；改动在下次登录生效，关闭屏保不会关闭 `swaylock` 空闲锁屏。
- 任意键盘按下、鼠标移动/按键/滚轮会唤醒并关闭屏保；锁屏前的 `before-sleep` 也会先关闭屏保。
- 启动时一次性检查是否已有 `swaylock`/`gtklock`/`hyprlock` 进程，若有则不绘制，避免盖住真实锁屏。
- `mote-wallpaper lock` 在调用 `swaylock` 前会通知屏保退出；`swayidle` 的 `resume` 同样清理屏保。

## 轻量边界

- 只由 `swayidle` 按需启动；运行时一个进程，存在期间用 700 ms 的事件定时器推进扫描帧，不是常驻 daemon，不做状态轮询、网络或磁盘扫描。
- 每个输出创建一个覆盖层 surface/离屏缓冲；输入后立即退出并释放 Wayland 连接与共享内存池。
- 不引入 GTK/WebView/视频解码器；使用与 `mote-settings`、`mote-shell` 相同的 CPUI + SCTK 轻量栈。
- 真正的 PSS/CPU/首帧与多屏缩放必须在 Arch + Labwc 一次性 UEFI VM 中测量；当前只完成静态检查、本机渲染单元测试和预览图。

## 命令

```sh
mote-screensaver             # 在当前 Wayland 会话显示空闲屏保，输入或 stop 后退出
mote-screensaver stop        # 通知当前会话的屏保退出（幂等）
mote-screensaver --preview FILE.png  # 不连接 Wayland，渲染 1920×1080 预览
```

不要在已锁定的会话中手动启动；`mote-session-startup` 调用 `mote-idle`，由它读取配置并管理 `swayidle` 生命周期。

## 构建与测试

```sh
cd components/mote-screensaver
cargo test --locked
cargo check --target x86_64-unknown-linux-gnu
cargo run --locked -- --preview preview.png
```
