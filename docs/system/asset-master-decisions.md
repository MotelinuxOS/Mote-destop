# 资源母版与许可/配方决策（ADR 0012 P0 · 已决策，P4 执行）

状态：**决策记录，2026-12-19**。依据 [ADR 0012](../decisions/0012-repository-boundaries.md) §3.A、§4 与 P0 清点证据；**不授权删除旧文件或立刻切换发布端**，实际交接仅在 P4 执行并单独验收。授权已记录（用户 2026-12-19 允许推进 P3/P4/P5 门槛），但每批仍按“一次只变一个主要边界”执行。

## 1. 唯一母版与导出责任

| 资源组 | 唯一母版/责任边界 | 消费/导出边界 | P4 前约束 |
| --- | --- | --- | --- |
| 可编辑图标母版（Crystal/应用图标） | `mote-design`（`assets/icons`、`src/icons`；Crystal 生成器以 Design 源为母版） | `mote-branding` 集成/导出发行图标与旧兼容路径；Desktop 包消费导出资产，不手改副本 | 保留 Design/Branding/Desktop 现有路径与副本；禁止按同名或同哈希直接删除 |
| 壁纸 | `mote-design`（`assets/wallpapers`、`src/wallpapers`） | Desktop 会话壁纸包/资源消费导出；旧 `mote-wallpapers-previous` 仅历史归档 | 历史壁纸仓不作为母版或新构建输入；补许可/来源记录前不得迁移 |
| 显示字体（Mote Display / SC） | `mote-design`（`src/display`、`licenses/`、`build/next` 导出） | `mote-branding` 按导出流程打包 `MoteDisplay-Regular.ttf`/fastfetch；Desktop 不独立编辑字体 | 字体授权按 `mote-design/licenses/FONTS.md` 逐版本保留（0.1/0.2 MIT legacy；SC 0.3 拉丁 MIT + 历史汉字授权；SC 0.4 OFL-1.1）；私用字体不得入库/打包/胶囊/ISO |
| 光标生成器与主题 | 先保留 `mote-cursors` 与 Design `src/cursor` 的重复源；**P4 前先按文件哈希/生成器输出核对后指定唯一生成器** | `mote-cursors` 输出各平台主题；Desktop 包只消费生成输出 | 不凭同名删除；确认前不得删除任一生成器或旧文件名；资产清点未覆盖的 cursor 源需补哈希对照 |
| Logo/Fastfetch/OS 身份 | `mote-branding`（品牌身份与集成） | `mote-branding` 配方打包可见导出；Plymouth/安装器/网站引用固定导出或摘要 | Logo 源来自品牌仓，需与 Design 的图标母版区分；不复制私用字体 |

- 相同内容哈希不代表许可相同；跨仓重复组见 [资产清点证据](../evidence/asset-inventory-2026-12-19/README.md)。图标/壁纸/品牌非字体内容按 MIT（保留原声明）；显示字体按其独立版本声明，不能将字体整体声称为 MIT。
- 每次 P4 交接需记录母版仓提交、导出生成器版本/摘要、旧路径与新路径映射、许可文件随附与用户引用迁移说明；构建从锁定源读取或读取带摘要导出，派生文件只由生成器更新。
- 当前不删除/不移动任何资产；`mote-wallpapers-previous` 的许可/来源缺口在补齐前保持归档独占用途。

## 2. C1 `mote-branding` 重复配方冻结

- 唯一正式发布配方：`mote-desktop/packages/mote-branding/PKGBUILD`（`scripts/build-branding` 为现有 `[mote]` 构建路径，功能超集）。
- `../mote-branding/packages/mote-branding/PKGBUILD` 属非发布端：**P4 首个动作**是在授权候选内冻结/替换该配方为迁移说明与只读历史引用，不再从它构建/发布；在此之前保持不动，不能双发布。
- 冻结前对照 `.PKGINFO`、文件清单/模式、scripts、backup、依赖、版本与许可；sibling 独有的生成器/设计母版（Crystal/cursors/display 等）先纳入 Design/Branding 母版交接清单，再停用配方。禁止清空旧仓、重写历史标签或删除用户依赖过期产物。
- 已发布/新增包的旧机升级路径由 `[mote]` 仓库与 `mote-desktop` meta 负责；交接不改变用户侧仓库地址、签名要求或 keyring。

## 3. 验收与回退

- P4 接收标准：旧路径到新母版/导出映射完整；Content hash/许可/生成器核对一致；文件唯一所有者；同一候选无重复发布端；构建产物摘要、旧机 `pacman -Syu` 升级路径与版本递增通过；相关测试与证据入库。
- 回退：撤销新发布授权/恢复旧路径映射与旧配方，保留现有资产与备份；已交付用户错误版本须以更高版本修复，不只回退 Git。
- 本次仅记录决策；P4 交接与发布签名验收仍 **NOT_RUN**。
