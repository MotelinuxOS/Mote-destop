# 截图候选：wl-longshot 评估（2026-12-18）

仓库：https://github.com/SHORiN-KiWATA/wl-longshot
试用 revision：`1d9ef89766b6242b1c4bf01020010be246ab0a68`（main，2026-10-24）。

## 是什么

“A simple scrolling screenshot tool for Wayland compositors”——**滚动长截图**工具，不是通用截图件的替代。
Rust，约 5.5k 行（`src/main.rs` 2816 + `src/capture.rs` 2428 + `wl-longshot-menu` 225），另有图片/wayland 依赖。

- 两种后端：`frame`（默认；自己用 `zwlr_screencopy_manager_v1` 按 15fps 连拍，按列匹配拼接）、`grim`（调 `grim`/`slurp`）。
- 交互：`zwlr_layer_shell_v1` 画选框/预览；`--control stdin|menu`；默认 `--copy` 用 `wl-copy`；`--edit` 用 satty。
- 外部命令依赖：`slurp`（不装直接报 `failed to start slurp: No such file or directory`）、`grim`、`wl-clipboard`；menu 模式还会找 fuzzel/rofi/wofi。

## 在 Mote 测试机上的实测（labwc）

- `cargo build --release`：3m37s → 1,917,536 B，sha256 `6fdcbcdd…4cf0`。
- 在 nested `labwc 0.9.3`（WLR_BACKENDS=x11, WLR_RENDERER=pixman）下用 `-g "0,0 400x300" --no-preview --no-copy -o ...` 成功：`frames=1 stitched=1 height=300`，PNG 135,192 B。`zwlr_screencopy_manager_v1` / `zwlr_layer_shell_v1`（边框默认开）在 labwc 上可用。
- 未测：内存/CPU/空闲（它不常驻，按需启动）；`--preview` 的 layer-shell 预览路径未跑。

## 对 Mote 硬目标的适配

- 闲置功耗：**无常驻进程、无轮询**，按需启动，成功后退出——符合“常驻进程不得轮询”。活动时按 15fps 连拍+拼接，CPU 是短时峰值，要实测但不能算空闲开销。
- 内存：Rust 单文件程序，release 1.9 MB；没有 `webview`/Electron。未测 PSS。
- 兼容性：只用 **wlroots 私有协议**（`zwlr_screencopy_manager_v1` / `zwlr_layer_shell_v1`），不是 XDG portal 标准——labwc 可用，但绑 wlroots；如果 Mote 以后换合成器就不可用。与“集成只走 XDG 标准”的硬性目标有出入，需明确它是 shell-level 工具还是集成。
- **许可：GPL-3.0**（仓库 LICENSE；Cargo.toml 没写 license 字段）。作为独立程序调用/打包可以；若把源码并进 Mote 或改后分发，衍生作品要 GPL-3.0。
- 成熟度：0.1.0，2026-04-06 建，48 commits，8 star，0 fork，0 issue，实际单作者，README 自述 “Google Gemini: Completed the main logic and core code”；单元测试 10 个都在 main.rs（capture.rs 0）。**试验级，建议 pin 到 1d9ef89 或 vendor**，不要当唯一截图件。

## 建议

- **普通截图/区域截图：直接 `grim` + `slurp` 就够**（Debian 13 有包，成熟；wl-longshot 的 grim 后端也是调它们）。
- **滚动长截图：wl-longshot 可以当候选**（labwc 上已跑通），等截图层真的要选型时再走同 M0 的“锁来源 + 基线 + 行为样本”流程。可以先作为可选组件，不把它的 GPL 源码并进 Mote。
- 与 flea CPUI 迁移（M0–M4）无关，不要混进当前阶段；也不要为它改 Mote 的硬性目标。
