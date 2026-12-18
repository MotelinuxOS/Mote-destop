# 会话所有权、配置恢复与默认配置 VM 回归

状态：2026-12-19 · QEMU TCG x86_64 Arch cloud image（kernel `7.3.8-arch1-1`，systemd `262.2-1`，labwc `0.20.3-2`，ironbar `0.19.1-2`，foot `1.28.0-2`，fuzzel `1.15.0-5`，mako `1.11.0-1`，fcitx5 `5.1.25-1`，swayidle `1.9.1-1`，swaylock `1.8.6-1`，当前 `mote-session 0.1.0-3` 本地构建）。

范围：真实 `systemd --user` + 安装的 `/usr/bin/mote-session` + headless Labwc + 真实 `ironbar`/`foot`/`fuzzel`/`mako`/`fcitx5`/`swayidle`；通过 SSH 用户会话触发，不使用 `greetd` 多座席。用于关闭 ADR 0011 Phase 1/2 的实现回归缺口，不等同于完整 ISO 验收。

## 验证结果

| 项目 | 结果 | 证据 |
| --- | --- | --- |
| Mote 包本地构建/安装 | 通过；`mote-session` 安装到 `/usr/bin`、`/etc/xdg/labwc`、`/usr/share/mote/config/{foot,fuzzel,fcitx5,ironbar,mako}`；`/etc/skel` 无 Mote 默认配置 | [vm-regression.log](vm-regression.log) |
| 升级 `.pacnew` 与用户配置保留 | 通过；本地修改的 `/etc/xdg/labwc/rc.xml` 保留并生成 `rc.xml.pacnew`；用户 `foot`/`fuzzel`/`fcitx5`/`labwc` 配置保留 | [pacnew-upgrade.log](pacnew-upgrade.log) |
| 单活动 Mote 会话 owner（D3 方案 A） | 通过；首个 `mote-session` 取得 owner 并 exec 为 `labwc`；第二个 `mote-session` 退出码 1 并写 `refused.log`；终止后 stale owner 被下一次启动接管 | [owner-session.log](owner-session.log) |
| systemd user 角色所有权 | 通过；`mote-bar.service` `mode=normal` active，`mote-idle.service` active，壁纸 helper running；真实进程计数 `mako=1 fcitx5=1 swayidle=1 ironbar=1 labwc=1 polkit=1` | [vm-regression.log](vm-regression.log) |
| 完整白名单 snapshot/recover | 通过；`format=2` manifest 记录 7 个目录全部 present；损坏全部 7 项后 `recover --dry-run` 不改文件，`recover --json` 恢复全部并保留备份，bar/wallpaper/idle 正常，`status` 校验通过 | [vm-regression.log](vm-regression.log) |
| 真实配置校验拒绝 | 通过；`foot --check-config`、`fuzzel --check-config`（UTF-8 locale）、`ironbar --validate-config`（系统 style 回退）拒绝坏配置；`mote-session-control apply` 拒绝非法 ironbar/foot/fuzzel 配置且不启动 bar，恢复有效配置后 `apply` 正常 | [vm-regression.log](vm-regression.log) |
| 重复 provider 防护 | 通过；手动执行 `mote-idle` 检测到已有 swayidle 后退出 0 且计数不变；重放 `mote-session-startup` 记录 `existing-mako`/`existing-polkit-gnome`/`existing-fcitx5`/`existing-swayidle`，进程计数保持 `1 1 1 1` | [vm-regression.log](vm-regression.log) |
| 首次启动模板补种 | 通过；移除用户 `foot.ini`/`fuzzel.ini` 后新 headless Mote 会话从 `/usr/share/mote/config/{foot,fuzzel}` 补种，内容与模板一致 | 前次 VM 回归记录（`WHITELIST_RECOVERY_PASS`） |

## 回归中发现并修正的问题

1. `fuzzel --check-config` 依赖 UTF-8 locale；SSH/非 Mote shell 的 `POSIX` locale 会把 Mote 模板中的中文与 `›` 误判为非法。已让 `mote-session-control` 校验时固定使用 `LC_ALL=C.UTF-8`。
2. `ironbar --validate-config` 未传 `-t` 时默认寻找配置文件同目录的 `style.css`；用户只覆盖 `config.json` 时会被误拒。已回退使用 `/usr/share/mote/config/ironbar/style.css`。

## 未覆盖

- 未通过 `greetd-tuigreet` 实际登录两次或两个不同 wayland-session 入口验证切换/并发；并发图形座席的会话隔离仍按 ADR 0011 D3 方案 A 的 BLOCKED/后续 issue #4 处理。
- 未做完整 ISO 安装器中文/英文交互安装；安装器与包清单静态检查另跑。
