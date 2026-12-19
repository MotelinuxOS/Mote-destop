# 资源母版只读清点（ADR 0012 P0 C4 · 2026-12-19）

性质：**P0 只读证据**。对应 `docs/system/package-ownership.md` 的 C4 与 `packages/ownership.json` 的 `branding-resource-masters`；不改变资源路径、包归属、许可或发布配方，也不授权删文件/建仓。

## 范围与命令

- 脚本：`scripts/asset-inventory.py`（只读，无文件写入；相同工作区重复运行结果确定）。
- 结果：`inventory.json`（SHA-256、字节数、类型、来源类别、仓库许可文件列表、相同内容分组）。
- 扫描仓/根：`mote-desktop`（`branding/`、`packages/mote-cursors/Mote-Crystal`、`packages/mote-plymouth`、`packages/mote-session`）、`mote-branding`（`branding/`）、`mote-design`（`assets/`、`build/next/`）、`mote-cursors`、`mote-wallpapers-previous`；跳过 `.git`、`target`、`node_modules`、`dist` 和 `.DS_Store`。
- 复现：

```sh
python3 scripts/asset-inventory.py > /tmp/asset-inventory.json
python3 tests/packages/asset-inventory.py
```

## 本次结果

| 仓库 | 资产数 | 仓库内许可文件数 |
| --- | ---: | ---: |
| `mote-desktop` | 37 | 30（跨包许可汇总） |
| `mote-branding` | 19 | 3 |
| `mote-design` | 48 | 5 |
| `mote-cursors` | 194 | 1 |
| `mote-wallpapers-previous` | 15 | 0 |
| **合计** | **313** | — |

- 类型：cursor 215、icon 46、wallpaper 27、boot-theme 16、font 3、其他 artwork 6。
- 来源类别：候选母版/源文件 290、历史旧版 15、派生/预览 8。
- **相同内容重复组：14 组**，全部跨仓：
  - 8 组同时出现在 `mote-branding`、`mote-design`、`mote-desktop`（Crystal 图标集合）；
  - 6 组出现在 `mote-branding` 与 `mote-desktop`（Logo 三件套、字体 `MoteDisplay-Regular.ttf`、两张 preview 图）。
- 没有发现 wallpapers/plymouth/cursor 二进制跨仓同哈希组；这不等同于声明它们没有重复来源或不需要母版决策。

## 结论与未闭合项

- 内容哈希相同**不能证明许可相同**；每条跨仓重复都在 `inventory.json` 标记 `license_review_required=true`，需在 P4 交接前核对逐文件历史、作者、许可证和生成器。
- 仍需确定每类资产的**唯一母版与导出责任人**（例如 Design 图标 vs Branding/Desktop 副本、Branding 字体 vs Desktop 字体）；在此之前保留所有老路径，禁止按同名或哈希直接删除。
- `mote-wallpapers-previous` 有 15 个资产但未发现独立许可文件；在纳入任何发布/迁移前必须补齐来源与许可记录；当前仅登记为 historical-previous，不作为母版输入。
- `mote-cursors` 的 194 个资产主要是 `build/frames` 衍生帧，标记为 cursor 类别；其母版生成链路和与 `mote-design` 同名资源的差异仍待单独核对（不凭同名删除）。
- 下一步：把本清单与 `mote-branding` 两套配方的文件清单对照（C1），确定母版归属后再进入 P4；本记录不改变 U5 验收状态。
