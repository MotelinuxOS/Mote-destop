# foot 终端实测（Arch headless VM）

状态：2026-12-18 · 一次性的 Arch VM（QEMU TCG，kernel `7.3.9-arch1-1`，`foot 1.28.0-2`，`labwc 0.20.3-2`，`grim 1.5.0-2`，`fcitx5 5.1.25-1`，`noto-fonts-cjk 20240730-1`，语言 `zh_CN.UTF-8`）。使用 Mote 默认 `foot.ini` 的副本，headless labwc + `WLR_RENDERER=pixman`。这是可复现的功能/相对性能烟雾结果，不是 HP t628 真机或 Arch 发布验收成绩。

原始输出：[foot-bench.log](foot-bench.log)。CJK 与 Sixel 截图：[cjk.png](cjk.png)、[sixel.png](sixel.png)；Kitty 测试截图为空白窗口 [kitty.png](kitty.png)，日志记录 `red_pixels=0`。

## 为什么截图里像传统窗口

`foot` 是上游 Wayland 原生终端，不是 Mote 自研的窗口组件，也不是 layer-shell 面板；它是普通 `xdg-shell` 客户端。headless `labwc` 自带窗口标题栏/边框，所以截图里是普通的 800×600 深色窗口（白色标题栏来自未安装 Mote labwc 主题的测试会话）。Mote 只通过 `packages/mote-session/foot.ini` 提供深色配色、字体、padding 和光标样式；没有修改 foot 的窗口形态。

## 结果

| 项目 | 结果 | 说明 |
| --- | --- | --- |
| 启动到命令可执行 | min 250.99 ms / p50 689.43 ms / max 880.52 ms（5 次） | `foot` 进程启动 → `sh -c` 写出 marker；**不是**合成器首帧/呈现延迟。QEMU TCG 下波动较大。 |
| 30 秒空闲 | foot PSS 峰值 12.11 MiB；CPU 0.0000 s；自愿/非自愿切换 0 / 0 | `/proc/<pid>/smaps_rollup` 与 `/proc/<pid>/stat`/`status` 采样；单进程，不是整机内存。 |
| PTY 流吞吐 | 8 MiB 完成 2028.991 ms，3.94 MiB/s | `cat` 写满 PTY 到 foot reader 完成；不是滚屏后全部呈现完成的证明；TCG + pixman 下仅供相对参考。 |
| 中文输出 | 通过（`cjk.png`） | 正确显示 `中文渲染测试：你好，Mote Linux。`；只做视觉烟雾，不做 OCR/缺字断言。 |
| fcitx5 拼音 | profile `keyboard-us+pinyin`，`Loaded addon pinyin`，profile 保持 | 只验证打包 profile 被 fcitx5 加载；headless 无异步按键注入，不测候选框/实际组合输入。 |
| Sixel | 通过（`sixel.png`） | 发送 32×32 纯红 Sixel 图像，截图红色像素 `1152`；foot 1.28.0 的 `sixel` 默认开启。 |
| Kitty graphics protocol | 未渲染（`red_pixels=0`） | 发送红色 Kitty APC 图像序列无响应；foot 只支持 Sixel，不支持 Kitty 图形协议。仓库 `components/flea/tools/flea-bench-tui/README.md` 也记录了这一点；需要 Kitty 图形的工具（如 yazi 缩略图）在 foot 下不可用。 |
| 包体 | Arch 包 8 个 depends、安装大小 812.19 KiB | 这是包元数据，不是运行时总占用；运行时空闲 PSS 见上。 |

## 复跑

脚本 `tests/desktop/foot-bench` 在已有 Wayland 会话中运行；没有 `WAYLAND_DISPLAY` 时会自动启动私有 headless labwc（`WLR_BACKENDS=headless`、`WLR_RENDERER=pixman`）并用完清理：

```bash
FOOT_CONFIG="$PWD/packages/mote-session/foot.ini" \
FCITX_PROFILE="$PWD/packages/mote-session/fcitx5-profile" \
LANG=zh_CN.UTF-8 tests/desktop/foot-bench \
  --duration 30 --runs 5 --payload-mb 8 --artifacts /tmp/foot-artifacts
```

脚本会输出 `foot_bench`、`startup`、`idle`、`stream`、`cjk`、`ime`、`sixel`、`kitty_graphics` 行；`--no-ime`、`--no-graphics` 可跳过对应环境检查。依赖：`foot`、`grim`、`labwc`（仅自动 headless）、`dbus-run-session` 与 `fcitx5`（IME 检查，可选）、`python3`（仅截图 PNG 像素扫描，可选）。

## 限制与下一步

- QEMU TCG + pixman 不能代表真机；正式成绩需要在 HP t628/Arch 目标系统上按 `docs/performance-budget.md` 的冷暖缓存、20 次采样和呈现时间口径复测。
- 启动项只测命令可执行时间；合成器首帧/呈现延迟、真实键盘输入延迟、滚动背压和完整滚屏呈现仍需用 Wayland 协议探针与真实输入注入补齐。
- 输入法只验证 profile/addon；需要真实物理会话或合成器按键注入后验证拼音组合、候选窗和选区提交。
- 若用户需要 Kitty graphics protocol 的终端预览（如 yazi 缩略图），应另行评估替代终端或配置适配，不能把 foot 当作支持 Kitty 协议。
