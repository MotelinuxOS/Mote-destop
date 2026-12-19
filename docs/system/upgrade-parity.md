# 旧安装 + `pacman -Syu` 与新 ISO 的升级等价性

状态：**进行中** · 2026-12-19。本文承接 [issue #1](https://github.com/MotelinuxOS/mote-desktop/issues/1) 与 [ADR 0011](../decisions/0011-desktop-composability-and-config-ownership.md) 的 D6/D-ARCH-05，约束“从旧最小 ISO 安装后持续滚动更新，最终等价于新 ISO（用户配置除外）”的验收边界。

这里“等价”指：**在 [mote] 仓库已发布且版本号提升的前提下**，旧系统执行一次正常 `pacman -Syu` 后，除用户明确拥有/修改的配置和安装时主机特定信息外，功能、默认配置与包集合应与最新 ISO 全新安装一致。不能仅凭源码合入推定等价；必须对照包版本、依赖和迁移脚本实测。

## 1. 传播路径与所有权

| 内容/路径 | 权威所有者与更新方式 | 旧安装升级后的行为 |
| --- | --- | --- |
| `/usr/share/mote/**`、二进制、字体、主题、图标、壁纸等 | 各 Mote 包；版本号提升后由 `[mote]` 仓库 `pacman -Syu` 更新 | 随包更新；meta 包新增依赖会被拉取 |
| `/etc/greetd/config.toml` | 模板由 `mote-session` 拥有；`mote-session.install` 的 `post_install`/`post_upgrade` 迁移已知旧 Mote 模板 | 已知旧模板自动迁移，自定义配置保留并写 `.mote-bak`；当前模板随包更新 |
| `/usr/share/mote/mirror-candidates/arch.mirrorlist` | 由 `mote-session` 包拥有，`mote-system-config mirror select` 读取；安装器仅在该文件不存在时兜底写入 | 候选表随包更新；安装时排序结果仍在 `/etc/pacman.d/mirrorlist`，可显式重新选择 |
| `yay` 与 `git`/`base-devel` | `packages/yay` 上游二进制包并由 `mote-desktop` meta 依赖 | 旧安装升级 meta 自动获得 yay 及 AUR 构建前置依赖 |
| `flatpak` 与 `/etc/flatpak/remotes.d/flathub.flatpakrepo` | `mote-desktop` meta 包拥有 remote 配置并依赖 `flatpak`；`/etc` 文件覆盖 Arch 包自带的 `/usr/share/flatpak/remotes.d` | 随 meta 升级安装/更新；Flathub URL 指向 CERNET |
| `/etc/pacman.conf` 的 `[mote]` 受管块 | `mote-settings` 的 `90-mote-repo.hook` 调用 `mote-system-config repo repair` | 安装后/仓库变更后自动校验修复；与 ADR 0009 一致 |
| 仓库公钥与 keyring | `mote-keyring` 包拥有 `/usr/share/pacman/keyrings/mote-*`，`mote-keyring.install` 执行 `pacman-key --populate mote`；安装器负责初始 keyring 初始化与本地签名 | 通过 meta 依赖获得/更新 keyring 包；仍需签名的 `[mote]` 配置不变 |
| `/etc/xdg/labwc/{rc.xml,menu.xml}` | `mote-session` 包；列入 `backup=` | 升级生成 `.pacnew`，**不静默覆盖**；按需合并 |
| `/etc/fastfetch/config.jsonc` | `mote-branding` 包；列入 `backup=` | 同上，保留用户修改并用 `.pacnew` 提示 |
| `$XDG_CONFIG_HOME/mote/**`、用户应用配置、第三方 dotfiles | 用户；由 `mote-config`/`mote-session-control` 显式命令修改或恢复 | 永不随包升级覆盖；属于允许的差异，`mote-session-control recover` 可恢复 last-good |
| `target-packages.x86_64` 中的 Mote 与桌面目标包 | 默认体验由 `mote-desktop` meta 的依赖闭包表达；纯系统基础包见静态审计允许表 | 新依赖随 meta 升级安装，避免 target 清单与依赖闭包漂移 |
| `/etc/fstab`、主机名、时区/locale/用户、分区与 ESP 布局 | 安装时主机特定配置 | 不应由包升级覆盖；列入允许差异 |
| `/etc/mkinitcpio.conf`、`/etc/mkinitcpio.d/linux.preset`、Mote 生成的 systemd-boot 条目 | `mote-session.install` 的 `post_install`/`post_upgrade` 迁移：仅按已安装 hook 文件补齐 `microcode`/`plymouth` hook（顺序在 `autodetect` 之后，遵循 Arch 默认）、启用 fallback preset（显式用户 `fallback_image`/`fallback_options` 原样保留）、为精确匹配的旧模板启动项补 `splash`。修改前先成功备份 `.mote-bak`，使用同目录临时文件原子替换并做写后校验/回滚；失败保留原文件并输出警告。配置变化后 `post_upgrade` 运行 `mkinitcpio -P`，失败写入 `/var/log/mote-mkinitcpio.log` 并在 stderr 明确提示 | 旧安装随 `mote-session` 升级获得迁移；用户自定义 `HOOKS`、preset fallback 设置、启动参数与其他条目保留；非模板启动项不动；`mkinitcpio` 重新生成失败不再被静默吞掉；`/boot/loader/loader.conf` 默认未变化，仍由安装器负责，后续若默认值调整需补显式迁移 |
| `mote-installer` 本身 | Live-only 包/ISO 组件 | 只影响新安装器，不进入已安装系统 |

启动配置迁移的补充约束：

- 备份必须成功且内容校验一致后才允许替换；替换使用同目录临时文件、原子 `mv`、写后内容校验，失败时恢复备份并保留原文件。
- `linux.preset` 中已经显式生效的 `fallback_image=`、`fallback_options=` 属于用户配置，迁移不得覆盖；只启用被注释的默认值或补缺失项。
- hook 插入顺序与 Arch 官方默认一致，放在 `autodetect` 之后；在 Arch 构建环境实测：无 plymouth 时新旧顺序生成的 initramfs 为 14,889,666 vs 14,889,675 字节，含 plymouth 时为 18,450,931 vs 18,450,936 字节（该主机差异可忽略；低配/不同硬件仍按 VM/实机验收测量）。

## 2. 发布纪律（必要但非充分）

1. 源码变更合并后，必须提升相关包 `pkgrel`/`pkgver` 并重新运行 `mote-catalog` 的 `Software repository` 工作流；Pages 未更新的版本对旧机器不可见。
2. 新包若不是已有 meta 依赖闭包的一部分，必须加入其所属 profile/meta 依赖，或明确标为可选；否则旧安装不会自动获得。
3. 任何“安装器写入一次”的系统默认若需要影响旧安装，应改为包拥有的模板/资源并配幂等 `post_install`/`post_upgrade` 迁移；不得覆盖用户自定义配置。
4. 签名、`[mote]` 源与原生 `pacman` 机制保持不变（ADR 0004/0006/0011 D9）。

## 3. 验收

### 3.1 静态审计

```sh
tests/installer/upgrade-parity.sh
```

检查目标包与 meta 依赖覆盖、`greetd` 历史模板迁移、keyring 包迁移、仓库自愈 hook、包拥有的镜像候选表，以及禁止把 Mote 默认配置双写到 `/etc/skel` 等不变量。该脚本由 `tests/installer/static.sh` 调用。

### 3.2 一次性 VM A/B（尚未执行）

同一份 `[mote]` 仓库版本下：

1. A：用旧 ISO 安装并执行一次正常 `pacman -Syu` 后重启；B：用最新 ISO 全新安装并重启。
2. 两边分别运行：
   ```sh
   tests/installer/upgrade-parity-snapshot.sh capture /var/tmp/mote-parity-a
   tests/installer/upgrade-parity-snapshot.sh capture /var/tmp/mote-parity-b
   tests/installer/upgrade-parity-snapshot.sh compare /var/tmp/mote-parity-a /var/tmp/mote-parity-b
   ```
   快照包含完整包列表、`mote-*` 包版本、受管系统配置摘要（含 `.pacnew` 标记）、关键 systemd 单元启用状态；不抓取用户 home 配置。`compare` 对 `mote-*` 版本、受管配置和核心单元差异返回非零；Arch 完整包集合差异只作提示。
3. 两边运行 `tests/installer/installed-system-check.sh`；记录完整 `packages.versions`、`managed.files` 与 systemd 会话状态。
4. 差异只能出现在第 1 节“允许差异”集合（用户配置、主机特定配置、`/etc` backup 产生的 `.pacnew`、上述已知安装器缺口）；其他差异视为升级不等价缺陷。
5. 结果与失败项写入 `docs/evidence/`，未实测项标 `NOT_RUN`，不得写成已支持。

## 4. 后续工作

- `/etc/mkinitcpio.conf`、fallback preset、已知 Mote systemd-boot 条目的覆盖迁移已由 `mote-session.install` 提供并加静态/脚本测试；`loader.conf` 默认尚未变化，后续如调整需沿用同一迁移策略。
- 建立自动运行上述 A/B 的 VM 验收脚本与 CI 记录。
- 每次 `[mote]` 发布后记录 Pages 仓库版本与 main 版本差，避免“仓库内容落后”伪装成升级不等价。
