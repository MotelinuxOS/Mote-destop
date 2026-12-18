# Mote 截图组件选型（按硬性目标重排，2026-12-18）

先对表 Mote README 的硬性目标（原文）：
- **功耗优先**：空闲时 CPU 占用趋近 0，常驻进程不得轮询（禁止定时器轮询状态），只用事件驱动。
- **内存优先**：不引入 Electron / 常驻 WebView / 重型 shell；界面用原生 Rust 或 GTK4；组件按需启动。
- **兼容性不降级**：集成只走 XDG 标准（xdg-desktop-portal、mimeapps、...）。
- **可验证**：每个常驻组件都要有实测基线。

CPUI 的核心理念（docs/design.md）同向：goals 第一条就是 low footprint —— no GPU context、空闲不画、只重绘变化的区域。**所以截图选型的核心不是功能多少，是：不新增常驻/轮询、依赖最小、按需启动。**

基线是 Arch（README/arch-package-manifest 的 2026-12-18 核实版本）。

## 最小基线（唯一必选）

| 层 | 选型 | 仓库 / 版本 | 说明 |
|---|---|---|---:|
| 截图核心 | **grim** | extra 1.5.0-2 | `zwlr-screencopy_v1`；全屏 `grim out.png`，区域 `grim -g "$(slurp)"` |
| 区域选择 | **slurp** | extra 1.5.0-2 | 交互选区，stdout 出 geometry |
| 剪贴板 | **wl-clipboard** (`wl-copy`) | extra 2.3.0-1 | 已在 Flea 依赖里 |

- 全是按需启动的一次性进程，跑完即退：**没有守护、不轮询、空闲零占用**。合「组件按需启动/常驻不得轮询」。
- 命令：`grim -g "$(slurp)" - | wl-copy` / `grim out.png`；依赖只有 libc/pixman/png/wayland 小库，不拉 GTK/Qt。
- 测试机（Linux Mint 27，grim 1.4.0）实测：`grim -g "0,0 400x300" out.png` 0.22s（含进程启动）、最大 RSS 4.8 MB、PNG 429 B；Installed-Size grim 53KB / slurp 65KB / wl-clipboard 150KB。Arch 版本 1.5 的数值以 D1 实测为准。

## 分层，不计入截图核心
- **xdg-desktop-portal-wlr**（extra 0.8.4-1，依赖 grim、slurp、pipewire）：只为「兼容性不降级」给应用 `org.freedesktop.portal.Screenshot`；D-Bus 激活，不是常驻截图程序，不轮询（见 docs/system-services.md）。不算截图主件。
- **长截图 wl-longshot**（pin `1d9ef89`，自编，release 1.9MB，Rust）：只在长截图 optional 候选；GPL-3.0、0.1.0。见 screenshot-wl-longshot-assessment.md。
- **不进基线**：swappy（GTK3 + font-awesome，拉一套 GTK 依赖，违背轻量）、flameshot（Qt）、spectacle（KDE）、xfce4-screenshooter（XFCE）、wayshot（未进 Arch 官方）、grabit/boltsnap/Hoarder（新、未进官方）。上一条把 swappy 放进「推荐组合」是层级错，撤回。
- **将来要标注**：不引 GTK 标注 App；按 CPUI 原生理念以后用 CPUI 写小标注窗（不在当前 M0–M4）。

## 已落地（2026-12-18 14:35）

- `packages/mote-session/mote-screenshot`：`mote-screenshot [region [geometry] | full]`。region 无 geometry 时 `slurp` 交互选区；`grim` 写 `$XDG_PICTURES_DIR/Screenshots/screenshot-YYYYmmdd-HHMMSS.png`（默认 ~/Pictures），然后 `wl-copy`；stdout 打文件路径。
- `packages/mote-session/rc.xml`：`Print` → `mote-screenshot region`；`W-Print` → `mote-screenshot full`。
- `packages/mote-session/menu.xml`：根菜单加 Screenshot 项。
- `packages/mote-session/PKGBUILD`：source/sha256 加 `mote-screenshot`，package() 安装到 `/usr/bin/mote-screenshot`。依赖 grim/slurp/wl-clipboard 原已在 depends。
- 未改 portal 配置（xdg-desktop-portal-wlr 已在 arch manifest/系统服务）。

## 验收（按 Mote 可验证硬目标）

按键→PNG 写入或 wl-copy 返回的延迟 p50/p95；进程峰值 PSS；空闲无进程/无轮询；多显示器/缩放；portal 冒烟（xdg-desktop-portal-wlr）。

## 测试（2026-12-18 实测）

`tests/desktop/screenshot-smoke.sh` 在测试机（Linux Mint 27，nested labwc 0.9.3 + wlroots，grim 1.4.0 / slurp 1.6.0 / wl-clipboard 2.2.1）跑通：

```
OK: mote-screenshot full/region/usage
```

覆盖：`full` 写出合法 PNG（签名 `89504e47…`）且剪贴板有 `image/png`；`region "0,0 320x200"` 写出 320×200；非法参数退出 2。脚本无 WAYLAND_DISPLAY 或缺工具时 SKIP（不误报）。Arch（grim 1.5.0 / slurp 1.5.0 / wl-clipboard 2.3.0）上仍需 D1 重跑。

**注意**：`wl-copy` 必须带 `--type image/png`，否则剪贴板里是文本 MIME，图像应用粘不出图——第一版漏了，已修。
