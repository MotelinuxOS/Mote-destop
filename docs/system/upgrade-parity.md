# 旧安装 + `pacman -Syu` 与新 ISO 的升级等价性

状态：**进行中** · 2026-12-19。本文承接 [issue #1](https://github.com/MotelinuxOS/mote-desktop/issues/1) 与 [ADR 0011](../decisions/0011-desktop-composability-and-config-ownership.md) 的 D6/D-ARCH-05，约束“从旧最小 ISO 安装后持续滚动更新，最终等价于新 ISO（用户配置除外）”的验收边界。

这里“等价”指：**在 [mote] 仓库已发布且版本号提升的前提下**，旧系统执行一次正常 `pacman -Syu` 后，除用户明确拥有/修改的配置和安装时主机特定信息外，功能、默认配置与包集合应与最新 ISO 全新安装一致。不能仅凭源码合入推定等价；必须对照包版本、依赖和迁移脚本实测。

## 1. 传播路径与所有权

| 内容/路径 | 权威所有者与更新方式 | 旧安装升级后的行为 |
| --- | --- | --- |
| `/usr/share/mote/**`、二进制、字体、主题、图标、壁纸等 | 各 Mote 包；版本号提升后由 `[mote]` 仓库 `pacman -Syu` 更新 | 随包更新；meta 包新增依赖会被拉取 |
| `/etc/greetd/config.toml` | 模板由 `mote-session` 拥有；`mote-session.install` 的 `post_install`/`post_upgrade` 迁移已知旧 Mote 模板 | 已知旧模板自动迁移，自定义配置保留并写 `.mote-bak`；当前模板随包更新 |
| `/usr/share/mote/config/mirror-candidates/arch.mirrorlist` | 由 `mote-session` 包拥有，`mote-system-config mirror select` 读取；安装器仅在该文件不存在时兜底写入 | 候选表随包更新；旧安装遗留的未归属 `/usr/share/mote/mirror-candidates/arch.mirrorlist` 由 `mote-session.install` 在升级后确认为旧 Live 默认内容再清理，避免新包文件冲突；安装时排序结果仍在 `/etc/pacman.d/mirrorlist`，可显式重新选择 |
| `yay` 与 `git`/`base-devel` | `packages/yay` 上游二进制包并由 `mote-desktop` meta 依赖 | 旧安装升级 meta 自动获得 yay 及 AUR 构建前置依赖 |
| `flatpak` 与 `/etc/flatpak/remotes.d/flathub.flatpakrepo` | `mote-desktop` meta 包拥有 remote 配置并依赖 `flatpak`；`/etc` 文件覆盖 Arch 包自带的 `/usr/share/flatpak/remotes.d` | 随 meta 升级安装/更新；Flathub URL 指向 CERNET |
| `/etc/pacman.conf` 的 `[mote]` 受管块 | `mote-settings` 的 `90-mote-repo.hook` 调用 `mote-system-config repo repair` | 安装后/仓库变更后自动校验修复；与 ADR 0009 一致 |
| 仓库公钥与 keyring | `mote-keyring` 包拥有 `/usr/share/pacman/keyrings/mote-*`（含回执验签用二进制环 `mote-receipt.gpg`），`mote-keyring.install` 执行 `pacman-key --populate mote`；安装器负责初始 keyring 初始化与本地签名 | 通过 meta 依赖获得/更新 keyring 包；旧版安装器写入目标根 `/usr/share/mote/offline-keyring.gpg` 的 Live-only 离线公钥环由 `mote-session.install` 升级清理，回执验签改用包拥有的 `mote-receipt.gpg`，与全新安装一致；仍需签名的 `[mote]` 配置不变 |
| `/etc/xdg/labwc/{rc.xml,menu.xml}` | `mote-session` 包；列入 `backup=` | 升级生成 `.pacnew`，**不静默覆盖**；按需合并 |
| `/etc/fastfetch/config.jsonc` | `mote-branding` 包；列入 `backup=` | 同上，保留用户修改并用 `.pacnew` 提示 |
| `$XDG_CONFIG_HOME/mote/**`、用户应用配置、第三方 dotfiles | 用户；由 `mote-config`/`mote-session-control` 显式命令修改或恢复 | 永不随包升级覆盖；属于允许的差异，`mote-session-control recover` 可恢复 last-good |
| `target-packages.x86_64` 中的 Mote 与桌面目标包 | 默认体验由 `mote-desktop` meta 的依赖闭包表达；纯系统基础包见静态审计允许表 | 新依赖随 meta 升级安装，避免 target 清单与依赖闭包漂移 |
| `/etc/fstab`、主机名、时区/locale/用户、分区与 ESP 布局 | 安装时主机特定配置 | 不应由包升级覆盖；列入允许差异 |
| `/etc/mkinitcpio.conf`、`/etc/mkinitcpio.d/linux.preset`、Mote 生成的 systemd-boot 条目 | `mote-session.install` 的 `post_install`/`post_upgrade` 迁移：仅按已安装 hook 文件补齐 `microcode`/`plymouth` hook（顺序在 `autodetect` 之后，遵循 Arch 默认）、启用 fallback preset（默认 `fallback_options="-S autodetect,plymouth"`，跳过 Plymouth hook 以避免 fallback initramfs 缺少主题时 `plymouthd` 崩溃；显式用户 `fallback_image`/`fallback_options` 原样保留，仅将旧 Mote 精确默认 `-S autodetect` 升级为新默认）、为精确匹配的旧模板启动项补 `splash`。修改前先成功备份 `.mote-bak`，使用同目录临时文件原子替换并做写后校验/回滚；失败保留原文件并输出警告。配置变化后 `post_upgrade` 运行 `mkinitcpio -P`，失败写入 `/var/log/mote-mkinitcpio.log` 并在 stderr 明确提示 | 旧安装随 `mote-session` 升级获得迁移；用户自定义 `HOOKS`、preset fallback 设置、启动参数与其他条目保留；非模板启动项不动；`mkinitcpio` 重新生成失败不再被静默吞掉；`/boot/loader/loader.conf` 默认未变化，仍由安装器负责，后续若默认值调整需补显式迁移 |
| `mote-installer` 本身 | Live-only 包/ISO 组件 | 只影响新安装器，不进入已安装系统 |

启动配置迁移的补充约束：

- 备份必须成功且内容校验一致后才允许替换；替换使用同目录临时文件、原子 `mv`、写后内容校验，失败时恢复备份并保留原文件。
- `linux.preset` 中已经显式生效的 `fallback_image=`、`fallback_options=` 属于用户配置，迁移不得覆盖；只启用被注释的默认值或补缺失项。例外：旧 Mote 安装器/迁移生成的精确旧默认 `fallback_options="-S autodetect"` 属于已知模板，升级时改为 `fallback_options="-S autodetect,plymouth"`，不触碰其他自定义值。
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

### 3.2 一次性 VM A/B（默认组已执行；变体组 NOT_RUN）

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

**2026-12-19 默认组实测：** 候选 Desktop `667d871` / Catalog `87b5cd0`，签名仓库 run `50471252496`、最终 ISO run `50471255642`。A 侧从官方旧 ISO `dcbb7f9` 全新安装旧基线后执行一次 `pacman -Syu` 到该候选并重启；B 侧用同候选最终 ISO 全新安装并冷启动登录。两边 `installed-system-check.sh` 均 `CHECK_RC=0`，`upgrade-parity-snapshot.sh compare` 输出 `OK: upgrade parity snapshot matches`，包集合、`mote-*` 版本、受管配置、核心单元与 `[mote]` 仓库块一致。证据见 [docs/evidence/upgrade-parity-2026-12-19](../evidence/upgrade-parity-2026-12-19/README.md)。

**已执行的变体（2026-12-19，VM 内同版本重装触发 post_upgrade）：** 旧 greetd 模板迁移、已有备份保留与轮转、重复迁移无新增备份、用户修改的 `rc.xml` 保留、自定义 greetd 配置不覆盖、符号链接拒绝且目标未改；证据见 [U5-variants](../evidence/upgrade-parity-2026-12-19/U5-variants/README.md)。

**仍未执行（NOT_RUN）：** V02 新账户共存、V03 卸载/关闭服务/换提供者、fallback 启动入口逐项确认、旧默认包退役机制；目标根 initramfs 省略、loader timeout、userdirs 等性能与精简收益的同条件 VM 对照（V06）。以上在补齐前不得宣称全量等价。

## 4. 后续工作

- `/etc/mkinitcpio.conf`、fallback preset、已知 Mote systemd-boot 条目的覆盖迁移已由 `mote-session.install` 提供并加静态/脚本测试；`loader.conf` 默认尚未变化，后续如调整需沿用同一迁移策略。
- 建立自动运行上述 A/B 的 VM 验收脚本与 CI 记录。
- 每次 `[mote]` 发布后记录 Pages 仓库版本与 main 版本差，避免“仓库内容落后”伪装成升级不等价。

## 5. Agent 执行规范

**以下是变更与验收要求，不是实现状态。** 第 1 节记录现有传播路径，不是将所有默认应用设为硬依赖的授权。遵循 [ADR 0002](../decisions/0002-desktop-installer.md) 的可替换性、[ADR 0011](../decisions/0011-desktop-composability-and-config-ownership.md) 的配置所有权和 [ADR 0003](../decisions/0003-offline-install.md) 的离线安装边界。

### 5.1 动手前：确定变更如何送达

1. 对照工作树、实际 PKGBUILD、安装脚本、运行时读取路径、目标包清单和仓库构建输入，列出每项变更的「旧状态 → 新状态、所属包与仓库、适用 profile、升级动作、保留项、验收方法」。不要覆盖并行改动。跨仓库缺权限或缺源码时列出阻塞项。
2. 区分必需运行时、可选推荐、用户选择、主机身份、仅 Live。对同一受支持 profile、相同用户选择和同一仓库快照，旧安装一次完整升级并按需重启后，应得到与新装相同的受管功能、默认值和精简效果。不得要求重装、手工复制文件、运行源码脚本或逐版安装中间 ISO。
3. 纯文档、构建工具或仅 Live 的改动可标 N/A 并给理由。安装器写入目标系统的内容不是仅 Live；涉及磁盘布局等无法安全追溯的差异须明确列出，不得对旧机器自动重新分区或静默改变启动方案。

### 5.2 实施：逐类处理，不漏反向变更

| 类型 | 必须做 | 验收信号 |
| --- | --- | --- |
| 修改、修复、优化 | 找到最终交付二进制或资源的包；检查构建锁定版本、嵌入资源、缓存及重启要求 | 验证安装后的实际行为；性能收益用相同条件前后测量，不以版本号替代 |
| 新增必需能力 | 在最小责任包或对应 profile 表达依赖，检查离线闭包、签名和目标清单；同步旧安装所需初始化 | 旧系统不另行手装即可使用，新装离线可用 |
| 新增推荐应用 | 使用可选依赖或可选组合，提供发现和显式选择入口；不得以硬依赖绕过用户选择 | 旧用户可选用，拒绝、卸载或替换后升级不复装 |
| 删除包内内容 | 从打包清单、菜单、快捷键、自启动、服务和引用中同步移除；单独核查运行时生成的遗留物 | 旧入口不再触发、无失效引用或后台重启循环；用户数据保留 |
| 退役整包 | 移除默认引用及不再需要的依赖边，按下述规则处理存量安装；先交付过渡方案再撤旧包 | 分别验证默认安装、显式保留、共享依赖和来源未知四种情形 |
| 更名、拆分、合并、替换 | 列出旧新包和文件归属映射；按真实兼容性评估 `provides`、`replaces`、`conflicts`，验证事务提示和文件冲突；关键服务先验证接替者 | 无双启动、无功能空窗，用户选定的替代提供者仍生效 |

**退役判定顺序：** 从仓库下架或从 `depends` 删除不等于卸载。先查可审计的默认安装来源、后续用户选择、反向依赖、共享用途和替代提供者。仅凭孤包列表、安装原因为依赖或程序名均不足以判定可删。只有能证明由 Mote 专管、未被用户接管、无其他消费者且有恢复路径时，才可设计定向退役事务。其余保留，列出原因、影响和可选清理步骤；无法证明等价时登记缺口。禁止批量清孤包、强跳依赖、在安装脚本或 hook 内递归调用包管理器执行事务，禁止删除用户数据。缺少来源记录时不得倒推用户同意。

### 5.3 迁移与发布

- 默认值由包管理，运行时优先尊重用户覆盖。不得向已有 home 写默认值或用 `/etc/skel` 代替升级。对包管理的配置使用适当的 `backup` 与 `.pacnew` 合并提示；仅对已识别的旧受管模板自动迁移。未知或自定义内容保持原样，提示差异，不重置权限、服务禁用状态或首选应用。
- 迁移必须同时考虑首次安装、直接跨版本升级、重复执行和中断恢复。写前验证旧状态与目标，备份并保留权限，写后验证；失败时保留可恢复副本、报告具体修复步骤，不提前标记成功。不得假定包事务能自动回滚脚本副作用。涉及登录、引导或网络时验证重启及恢复入口。
- 对改变交付内容的包，核对已发布版本及待发布改动，确保最终版本严格递增；同一候选避免重复机械提版。同步必要的源引用、校验值、依赖和构建输入。核对实际签名仓库中的版本和依赖闭包，不以 Git 合并、CI 启动或 ISO 生成代替仓库发布。不得关闭签名检查或依赖局部升级。未经授权不推送、不签发、不发布。

### 5.4 证据与放行

1. 在仓库根运行 `bash tests/installer/upgrade-parity.sh`；为本次新增、删除或迁移补针对性回归。静态检查只能证明被检查的不变量，不证明已发布或 VM 等价。
2. 发布验收按 §3.2 使用一次性 UEFI VM 和专用空白虚拟盘，禁止在宿主机做安装、分区或升级试验。记录支持范围、ISO 摘要、源码提交、Arch 与 Mote 仓库快照、包版本和命令。至少覆盖上一受支持版本及最早受支持版本直升；支持范围未确定时不得宣称全版本覆盖。
3. A/B 除默认组外，按变更增加自定义配置、主动卸载、替换提供者、旧模板、重复迁移及失败恢复组。重启检查登录、服务、入口及目标功能。人工复核完整包差集、遗留文件和服务，即使比较脚本只提示也不能忽略。每个差异注明所有者、原因与证据；不采集用户私密内容。
4. 未解释的受管差异、误删、复装、配置丢失、无法启动或迁移失败均阻断等价性放行。未执行记 `NOT_RUN`，环境阻塞记 `BLOCKED` 并列出下一步；不得通过放宽断言、增设无依据豁免或隐藏差异使测试变绿。发布证据存入 `docs/evidence/`。

### 5.5 Agent 交接模板

- **影响与送达**：变更类型、包/版本、profile、旧安装升级动作、是否需重启；无影响写 N/A 及理由。
- **删除与保留**：移除项、遗留项、用户选择与数据保护、恢复方法。
- **验证**：命令、结果、证据路径；分别报告静态、针对性测试、VM A/B 和仓库可见性。
- **剩余门槛**：未发布、未验证或失败项及具体下一步。明确区分源码已改、包已构建、仓库已发布、旧机已验证。

## 6. 专项执行规则

按[专项规范索引](upgrade-rules.md)选择所有适用规则，与 §5 一并执行。
