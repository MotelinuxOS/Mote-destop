# mote-plymouth

Mote Grid 启动画面主题（Plymouth `script` 插件，Arch 官方 `plymouth` 包已包含该插件与主题引擎）。

## 设计

- 画布：纯色 `#101015`，与核心 Mote Grid 基础色一致；无全屏位图背景。
- 构图：继承 `design/` 核心设计页与 `mote-grid.svg` 壁纸的视觉语言：1px 细线外框、Mint 角标、右上 Iris `#AC9AFF` 方格标记、左下 `MOTE LINUX / BOOT` 标识与细线。
- 中心：Mint `#70D6BC` 六边形 M 标识 + 大号 Mote Display SC `Mote Linux` 字标，比例与官网品牌排版一致。
- 动效：11 个 Mote Grid 方格节点，一个 Iris 高亮方格逐格扫描；标记与右上网格标记做轻微呼吸；没有竖条均衡器、定时轮询或外部进程。
- 进度：使用 Plymouth 真实启动进度回调绘制 1px/2px 底部进度线（初始保留 Mint 引线）。
- 解锁对话框：磁盘加密密码提示使用 `#17171E` 面板、`#35353E` 细线、Iris 强调与 Mint 圆点；不改变认证逻辑。
- 资源：全部为小尺寸 PNG 精灵（共约 20 KB，15 张），不含全屏背景图。`preview.png` / `preview.gif` 是 1080p 合成预览，不装入 initramfs。

## 集成

- `mote-plymouth` 依赖 `plymouth`。
- `mkinitcpio` 需要 `plymouth` hook；启动参数需要 `splash`（Live 正常入口与安装器生成的正常/回退入口）。
- `post_install` 只在 `/etc/plymouth/plymouthd.conf` 没有显式 `Theme=` 时设置 `mote`，不覆盖管理员选择。
- 重新生成像素资源：`python3 generate-assets.py --font ../../../mote-design/src/display/MoteDisplaySC-Regular.ttf`（需要 Pillow；系统 Python 需可导入 PIL）。

## 轻量边界

- 运行期只有 Plymouth 自身的临时守护进程；不新增 systemd 常驻服务。
- 主题绘制仅更新少量精灵位置和透明度；没有每秒轮询、磁盘或网络访问。
- 当前只通过静态检查与资源/脚本校验；实际 Plymouth 画面、密码提示和与 greetd 的切换必须在一次性 UEFI VM 中验收。
