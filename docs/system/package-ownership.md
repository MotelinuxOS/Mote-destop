# 包所有权登记（ADR 0012 · P0 基线）

状态：**P0 盘点基线**，2026-12-19。依据 [ADR 0012](../decisions/0012-repository-boundaries.md) §4 与[仓库迁移执行单](repository-migration.md) P0。本文与 `packages/ownership.json` 只登记现状与拟定责任人/边界，**不授权建仓、转移历史、改锁、换签名或发布**。工作区根 `Mote-destop` 是指向 `mote-desktop` 的符号链接，不作为第二个输入。

## 1. 机器可读登记与只读审计

- 登记表：`packages/ownership.json`（schema 1）。每条含包名、仓库、唯一 PKGBUILD 配方、源码输入及子路径、拟定维护角色、产品范围、直接运行依赖、生成文件（摘要/前缀）、许可、触发测试、回退候选和旧机升级动作。
- 审计：`python3 tests/packages/ownership.py`（只读，不写文件）。
  - 核对每个本地 `packages/*/PKGBUILD` 恰有一次登记，包名/直接依赖/许可与 PKGBUILD 一致；
  - 核对源码输入存在（跨仓输入在未检出时记 `NOTE`，不误报失败）；
  - 检查同工作区 sibling 仓中的重复配方，未登记的重复配方会失败；已登记的冲突/缺口输出计数；
  - 验证生成文件路径为绝对路径、必需字段完整、配方所有者唯一。
- 当前结果：12 个本地包 + 1 个跨仓包（`mote-software`），4 条已记录边界/冲突，其中 2 条 open。

## 2. 当前包与拟定角色

| 包 | 唯一配方入口 | 仓库 | 产品范围 | 维护角色 / 回退 |
| --- | --- | --- | --- | --- |
| `mote-session` | `packages/mote-session/PKGBUILD` | mote-desktop | 默认 profile | 会话/设置维护；旧签名包保留在 `[mote]`；`post_install/upgrade` 迁移登录/引导配置 |
| `mote-desktop` | `packages/mote-desktop/PKGBUILD` | mote-desktop | 默认 profile meta | 发行/元包维护；新依赖随 meta 升级进入旧机 |
| `mote-branding` | `packages/mote-branding/PKGBUILD` | mote-desktop | 默认 profile | 视觉集成；**存在 sibling 重复配方，见冲突 C1** |
| `mote-cursors` | `packages/mote-cursors/PKGBUILD` | mote-desktop | 默认 profile | 光标打包；资源母版边界仍归 Design/Cursors 评审 |
| `mote-keyring` | `packages/mote-keyring/PKGBUILD` | mote-desktop | 默认 profile 信任根 | 发布/签名；最后迁移，轮换密钥另行审计 |
| `mote-plymouth` | `packages/mote-plymouth/PKGBUILD` | mote-desktop | 默认 profile | 引导/启动画面；保留显式主题选择 |
| `mote-settings` | `packages/mote-settings/PKGBUILD` | mote-desktop | 默认 profile | 设置/CLI；仅显式修复 `[mote]` 受管块，不覆盖用户设置 |
| `mote-shell` | `packages/mote-shell/PKGBUILD` | mote-desktop | 默认 profile | 面板/控制中心；保留 Desktop 源码与 Ironbar 回退 |
| `mote-screensaver` | `packages/mote-screensaver/PKGBUILD` | mote-desktop | 默认 profile（可选启用） | 屏保客户端；禁用/卸载后运行时不复装 |
| `mote-installer` | `packages/mote-installer/PKGBUILD` | mote-desktop | Live-only | 安装器/部署；不进入已安装目标系统，保留写盘权限隔离 |
| `mote-launcher` | `packages/mote-launcher/PKGBUILD` | mote-desktop | 可选组件 | 启动器回退；不被默认 meta 强装，用户选择保留 |
| `mote-terminal` | `packages/mote-terminal/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | 终端公共调色板、只读预览、非特权启用/退出事务入口与 Bash/Zsh/Fish 静态补全；依赖 `bash`，不进入默认 meta/target/ISO，不写 home 或登录 Shell（事务仅在用户显式确认后写其 rc） |
| `mote-bash-config` | `packages/mote-bash-config/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | Bash 原生提示符配置；依赖 `mote-terminal`/`bash`，仅装 `/usr/share/mote/terminal/bash/`，不自动预装 |
| `mote-zsh-config` | `packages/mote-zsh-config/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | Zsh 原生提示符配置；依赖 `mote-terminal`/`zsh`，仅装 `/usr/share/mote/terminal/zsh/`，不自动预装 |
| `mote-fish-config` | `packages/mote-fish-config/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | Fish 原生提示符配置；依赖 `mote-terminal`/`fish`，仅装 `/usr/share/mote/terminal/fish/`，不自动预装 |
| `mote-starship-config` | `packages/mote-starship-config/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | Starship 三套只读模板；依赖 `mote-terminal`（`starship` 仅推荐）；仅显式 `STARSHIP_CONFIG` 使用，不自动初始化/写用户配置 |
| `mote-welcome` | `packages/mote-welcome/PKGBUILD` | mote-desktop | 可选组件（P1 试验） | 欢迎中心 CLI/桌面入口与离线用户指南打包原型；可跳过、不阻塞登录、无 autostart/常驻/网络；完成状态仅 `--complete` 显式保存；不在默认 meta/target/ISO |
| `yay` | `packages/yay/PKGBUILD` | mote-desktop | 默认 profile 第三方 | 上游 GPL 配方；版本与 sha256 固定，回退为旧签名包 |
| `mote-software` | `../mote-catalog/packages/mote-software/PKGBUILD` | mote-catalog | 默认 profile | **唯一配方在 Catalog**；Desktop 构建脚本仅消费冻结 Catalog 输入（见边界 C2） |

## 3. 已登记冲突与缺口（P0 输出）

| ID | 类型 | 对象 | 状态 / 处理 |
| --- | --- | --- | --- |
| C1 `branding-duplicate-recipe` | 重复发行配方 | Desktop `packages/mote-branding/PKGBUILD` vs sibling `../mote-branding/packages/mote-branding/PKGBUILD` | **reviewed，freeze 仍待 P4**。对比证据见 [branding-recipes-2026-12-19](../evidence/branding-recipes-2026-12-19/README.md)：Desktop 配方是功能超集和当前唯一发布路径，sibling 缺字体/图标主题/GTK 设置/光标依赖且不得发布；sibling 独有的母版/生成器文件仍需在 P4 决策归属，不能删除。 |
| C2 `software-cross-repo-recipe` | 跨仓配方边界 | Catalog `packages/mote-software/PKGBUILD` 与 Desktop `scripts/build-packages.sh` 复制步骤 | 已记录边界。不要把配方复制到 Desktop；跨仓变更按 `mote.lock` 固定 Catalog 提交，先交付兼容组合。 |
| C3 `flea-packaging-out-of-scope` | 外部团队包 | `components/flea/packaging/` | 排除在 P0 Mote 包所有权登记外；保留其许可/依赖，不据此路由 Mote 发布。 |
| C4 `branding-resource-masters` | 资源母版/许可决策 | Design / Branding / Desktop 图标、字体、壁纸 | **inventory-recorded**。只读哈希清点见 [asset-inventory-2026-12-19](../evidence/asset-inventory-2026-12-19/README.md)；母版/导出责任人和逐文件许可决定仍 open。迁移前保持现有路径，禁止仅凭同名或相同哈希删除旧资源。 |

## 4. 下一步（不越过提案边界）

1. C4 已生成只读哈希清点；仍需决定 alpha 资源母版/导出责任人与逐文件许可，并核对 C1 两套 `mote-branding` 配方差异；这是 P4 物理拆分的前提。
2. P1 同仓试点：按 [terminal.md](terminal.md) 先在现有仓库验证 Bash 原生主题与只读预览（不建仓、不改登录 Shell、不写用户 home）。
3. P2 多输入工具：先在影子模式做 `mote.lock` v2 双读/夹具（L01–L10），不得直接把示例写进现用锁。
4. 仍保留旧升级验收门槛：发布后需 U5 VM 旧机 `pacman -Syu` 与新装 A/B；P0 登记不能替代该验收。
