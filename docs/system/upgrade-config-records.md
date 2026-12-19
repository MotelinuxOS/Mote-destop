# Mote 受管配置迁移记录（U2）

依据：[升级等价性规范 §5](upgrade-parity.md#5-agent-执行规范)、[U2 配置迁移](upgrade-config.md)。日期：2026-12-19。本文记录当前 `mote-session.install` 中迁移的稳定 ID、旧状态与目标、所有权、成功/失败处理与恢复步骤；**行为测试不等于整机验收**，涉及启动/登录的 VM 验证状态见末尾。

## MOTE-CFG-001 · greetd 默认会话配置

| 字段 | 内容 |
| --- | --- |
| 责任包 / 允许写入路径 | `mote-session`；`/etc/greetd/config.toml`，备份为同目录不覆盖既有文件的 `/etc/greetd/config.toml.mote-bak*` |
| 适用旧状态 | 精确匹配已知旧 Mote 模板：`tuigreet --time --cmd /usr/bin/mote-session`；或 `tuigreet --time --time-format '%Y-%m-%d %H:%M' --greeting 'Mote Linux' --cmd /usr/bin/mote-session` |
| 目标状态 | `mote-session` 包内 `/usr/share/mote/config/greetd.toml` 的当前受管模板 |
| 前置条件 | 模板可读、非 Live 覆盖环境、目标为普通文件（拒绝符号链接）；首次安装才在目标不存在时写入模板 |
| 成功判据 | 写入候选与模板逐字节一致，备份可读且权限不宽于原文件；既有用户配置保持原样 |
| 失败影响 | 包文件已安装，但登录配置未迁移；`post_upgrade` 返回非零并输出具体原因/人工恢复指引，不假定包事务会回滚脚本副作用 |
| 恢复步骤 | 从对应 `.mote-bak*` 恢复；或 `sudo cp /usr/share/mote/config/greetd.toml /etc/greetd/config.toml` 后重启/重新登录；升级时目标缺失会明确告警而不自动重建 |
| 移除兼容逻辑条件 | 最早受支持 ISO 不再携带上述可追溯旧模板后，可移除对应模板匹配 |

## MOTE-CFG-002 · mkinitcpio 必需 hook

| 字段 | 内容 |
| --- | --- |
| 责任包 / 允许写入路径 | `mote-session`；`/etc/mkinitcpio.conf`，备份 `/etc/mkinitcpio.conf.mote-bak*` |
| 适用旧状态 | 任意版本直接升级：`HOOKS=(...)` 格式有效，但缺少已安装 hook 文件对应的 `microcode`/`plymouth`，或旧顺序把 hooks 放在 `autodetect` 前 |
| 目标状态 | 仅按 `/usr/lib/initcpio/install/{microcode,plymouth}` 是否存在补齐；顺序遵循 Arch 默认，放在 `autodetect` 之后（无 `autodetect` 时放到 `udev`/`systemd` 之后）；其余行原样保留 |
| 前置条件 | 普通文件、非符号链接、可读且含合法 `HOOKS=(...)`；缺失/损坏/符号链接明确报错并停止写入 |
| 成功判据 | 候选内容写前校验、同文件系统临时文件原子替换、写后 `cmp` 通过；配置变化后 `mkinitcpio -P` 成功生成镜像 |
| 失败影响 | 原文件未变或处于需人工确认的写后校验失败状态；脚本返回非零并打印可操作恢复步骤，不静默吞掉 `mkinitcpio` 错误 |
| 恢复步骤 | 用 `.mote-bak*` 恢复 `/etc/mkinitcpio.conf`；修复错误后运行 `sudo mkinitcpio -P`，核对 `/var/log/mote-mkinitcpio.log` 与启动项后重启 |
| 移除兼容逻辑条件 | 所有受支持 profile 的安装器默认已写入当前 hooks 且不再需要从旧 HOOKS 迁移时，可评估移除；默认值再次变化时沿用同一机制 |

## MOTE-CFG-003 · linux.preset fallback 预设

| 字段 | 内容 |
| --- | --- |
| 责任包 / 允许写入路径 | `mote-session`；`/etc/mkinitcpio.d/linux.preset`，备份 `/etc/mkinitcpio.d/linux.preset.mote-bak*` |
| 适用旧状态 | `PRESETS=(...)` 缺少 `fallback`，或 `fallback_image`/`fallback_options` 仍为注释；已显式生效的用户设置视为用户配置 |
| 目标状态 | `PRESETS` 同时含 `default` 与 `fallback`；仅在未显式设置时启用 Mote 默认 `fallback_image="/boot/initramfs-linux-fallback.img"`、`fallback_options="-S autodetect"`；显式用户值逐字保留 |
| 前置条件 | 普通文件、非符号链接、含 `PRESETS=(...)`；文件缺失且在 `/boot/vmlinuz-linux` 存在时明确报错；无内核时视为不适用 |
| 成功判据 | 候选与目标一致且种子/用户显式设置未被覆盖；写后校验通过，配置变化触发 `mkinitcpio -P` |
| 失败影响 | 目标可能仍缺 fallback 镜像；原文件未变（或写后校验失败需人工确认），脚本返回非零并报告路径与修复指引 |
| 恢复步骤 | 从 `.mote-bak*` 恢复；或重装内核包恢复预设后运行 `sudo mkinitcpio -P` 并核对 fallback 镜像/启动项 |
| 移除兼容逻辑条件 | 最早受支持版本预设均由内核/安装器提供当前 fallback 默认值且无需 Mote 补齐时 |

## MOTE-CFG-004 · Mote 模板 systemd-boot 条目

| 字段 | 内容 |
| --- | --- |
| 责任包 / 允许写入路径 | `mote-session`；`/boot/loader/entries/mote-linux.conf`、`/boot/loader/entries/mote-linux-fallback.conf`，备份为对应 `.mote-bak*` |
| 适用旧状态 | 内容精确匹配安装器旧模板：`options root=UUID=<uuid> rw quiet`；其他启动项、`loader.conf`、带额外参数/自定义 UUID 的内容不匹配 |
| 目标状态 | 仅上述模板 options 追加 `splash`：`options root=UUID=<uuid> rw quiet splash`；其余条目保持不变 |
| 前置条件 | 普通文件、非符号链接；缺失条目可能属于其他启动方案，不自动创建 |
| 成功判据 | 仅匹配条目写入候选并写后校验通过；`mkinitcpio -P` 后 `systemd-boot` 条目仍被保留（VM 重启验证见下） |
| 失败影响 | 对应条目未变或需按备份人工确认；脚本返回非零并输出恢复指引 |
| 恢复步骤 | 从 `mote-linux*.conf.mote-bak*` 恢复；必要时运行 `sudo bootctl install/update` 与 `sudo mkinitcpio -P`，重启前检查条目 |
| 移除兼容逻辑条件 | 所有受支持旧版本条目均已带 `splash` 或不再支持旧启动条目模板时 |

## U2.3 回归集与 U5 状态

已覆盖的隔离目录/脚本用例：`tests/desktop/session-scripts` 中的 greetd 旧模板/中间模板/自定义/已有备份轮转/升级缺失，boot 配置的首装目标直达、用户 fallback 自定义保留、重复运行幂等、已有备份轮转、备份失败不改原文件、并发快照不一致中止、符号链接拒绝、关键文件缺失报错、损坏 PRESETS 拒绝、`mkinitcpio -P` 失败可见与日志、权限保留。

- 静态/隔离脚本：`bash tests/desktop/session-scripts`、`bash tests/installer/upgrade-parity.sh`、`bash tests/installer/static.sh`。
- hook 顺序生成体积的局部实测见 [`docs/evidence/initramfs-hook-order/README.md`](../evidence/initramfs-hook-order/README.md)（单次开发测量，不构成低配/整机性能验收）。
- 一次性 UEFI VM 正常运行/fallback/恢复入口验证：**NOT_RUN**（需要新 ISO/最新包与一次性专用空白虚拟盘；不得用文本比较代替）。
- 仓库送达（U3）：已发布的 `[mote]` 数据库快照为 `mote-session 0.1.0-7`；本次迁移候选尚未完成新的 `Software repository` 发布，旧安装尚不能通过 `pacman -Syu` 收到，故 U3/U5 不能宣称已验收。
