# 美化收尾验证（2026-12-19）

方式：下载 `packages` 工作流 run `50374817143`（提交 `6a985c2`，含 `mote-branding 0.1.0-4`、`mote-cursors 0.1.0-1`、`mote-session 0.1.0-3`、`mote-shell 0.1.0-2`、`mote-desktop 0.1.0-4`）的 `mote-repo-unsigned` 37MB artifact，在已有的一次性已安装 VM 盘上通过本地 HTTP 源执行 `pacman -U`，重启并重新登录验证；没有重新下载新 ISO。新 ISO 工作流 run `50374819183` 已成功构建。

## 结果

![升级美化包并执行 fontconfig/icon cache 钩子](11-upgrade.png)

重启后的桌面（Mote Grid 壁纸左下角已正常渲染 `GRID / 01`，不再出现缺字方块；光标为 Mote-Crystal）：

![美化后的桌面](13-beauty-desktop.png)

终端验证：

![环境变量、字体匹配、GTK 图标主题与文件](14-verify.png)

确认输出：

- `CURSOR=Mote-Crystal/24`
- `fc-match 'Mote Display'` → `MoteDisplay-Regular.ttf: "Mote Display" "Regular"`
- `fc-match 'Noto Sans CJK SC'` → `NotoSansCJK-Regular.ttc: "Noto Sans CJK SC" "Regular"`
- `/etc/gtk-3.0/settings.ini`、`/etc/gtk-4.0/settings.ini` 均为 `gtk-icon-theme-name=Mote`
- `/usr/share/icons/Mote-Crystal/cursors/default` 与 `/usr/share/fonts/truetype/mote/MoteDisplay-Regular.ttf` 已安装

## 说明与未测

- 顶部栏现在是并行会话新增的默认 `mote-shell`；其默认外观按 `components/mote-style/README.md` 明确为**无配置时浅色鸢尾紫**（可 `mote-config set appearance.mode=dark` 切换），本截图没有修改默认，不属于故障。
- 本次是“已有安装 VM + 升级包”验证；`tuigreet` 的数字日期格式（`boot.rs` 的 `--time-format`/`--greeting`）属于新装器写入的新 ISO 路径，未在已有 VM 的旧 greetd 配置上覆盖测试，新 ISO 已由 run `50374819183` 成功构建。
- `mote-plymouth` 启动画面的真实视觉与完整自定义 GTK/Qt 皮肤仍待后续。
