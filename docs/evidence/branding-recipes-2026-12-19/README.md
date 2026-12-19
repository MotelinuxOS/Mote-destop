# C1 · `mote-branding` 两套发行配方对比（ADR 0012 P0）

性质：**P0 只读证据**。对应 `packages/ownership.json` 的 `branding-duplicate-recipe` 与 C4 资产清点；不删除配方、不改包、许可、锁或发布。

## 对象与复现

- Desktop 配方：`mote-desktop/packages/mote-branding/PKGBUILD`（当前 `[mote]` 发布路径 `scripts/build-branding`，`pkgrel=5`）。
- Sibling 配方：`mote-branding/packages/mote-branding/PKGBUILD`（`pkgrel=3`，当前不是发布路径）。
- 对比脚本：`scripts/branding-recipe-audit.py`（只读、确定性输出）；结果：`comparison.json`。
- 命令：`python3 scripts/branding-recipe-audit.py > /tmp/branding-comparison.json`。

## 结论

**当前唯一发布配方保持 Desktop 配方。** Desktop 配方是功能超集：
- `depends` 多 `fontconfig`；
- `optdepends` 多 `mote-cursors: Mote Crystal cursor theme`；
- 描述包含 display font；
- 源文件多 `MoteDisplay-Regular.ttf`；
- 生成路径多 `/etc/gtk-3.0/settings.ini`、`/etc/gtk-4.0/settings.ini`、`/usr/share/fonts/truetype/mote/MoteDisplay-Regular.ttf`、`/usr/share/icons/Mote/*`；
- sibling 配方缺少上述功能，不能作为正式发布端。

源码树（`mote-desktop/branding` 23 文件 vs `mote-branding/branding` 36 文件）：
- 22 个文件内容哈希相同；Desktop 仅多 `README.md`。
- sibling 独有 14 个母版/设计辅助文件：`crystal/{Crystal-Icons.png,Crystal-Icons.svg,DESIGN.md,icons.mjs}`、`cursors/{README.md,build.mjs,compare.png,compare.svg,design.mjs,preview.html,shapes.mjs}`、`display/{build.py,specimen.png}`、`mote-fetch.ps1`。
- 源文件相同不证明许可相同；逐文件许可仍需核对（见 [资源清点](../asset-inventory-2026-12-19/README.md)）。

## 未闭合动作 / 禁止事项

1. P4 前禁止 sibling 配方发布；需在获授权的迁移批次中冻结或替换该配方为迁移说明/历史链接，不能直接清空仓或删历史。
2. 先决定 sibling 独有的生成器/设计母版归属（如 `cursors/*`、`display/build.py`、`crystal/*`），再决定唯一母版仓库；在此之前保留全部现有文件和路径。
3. 对照包内容、文件模式、脚本、依赖、许可和版本后才能做 C1 关闭；本轮仅完成只读对比证据，C4/C1 都不改变 U5 验收状态。
