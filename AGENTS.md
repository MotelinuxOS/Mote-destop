# Mote Desktop 工程约束

> [整机实施与验收路线：0.1.0-preview.1 至日用](docs/system/README.md)。接手任务先对照阶段与用例；旧路线的联网优先和阶段停点不再适用。

涉及安装器、Live 会话、Archiso、引导或发布测试时，改动前必读：
1. [ADR 0003：默认离线部署](docs/decisions/0003-offline-install.md)
2. [ADR 0002：桌面与磁盘保护](docs/decisions/0002-desktop-installer.md)
3. [安装器现状](components/mote-installer/README.md)

目标以 ADR 0003 为准：默认从已验证的只读镜像离线部署，不强制联网，不静默回退到 pacstrap。不要把设计写成已实现。禁止在宿主机执行分区、格式化或安装测试；只用一次性 UEFI VM 的专用空白虚拟盘。交接时列出已验证项和未通过的发布门槛。

## 视觉与授权

调整桌面交互前先读 [Mote Grid 交互规范与原生移交清单](docs/grid-desktop.md)。开发入口 design/index.html，改动后运行 node design/bundle.mjs。网页预览不是运行时组件，不将其接入特权执行器或用于真实认证。

Mote 自研窗口、面板、菜单、按钮、输入框与网页使用直角（radius = 0），用细线、对齐的矩形网格和字重表达层次，不用圆角卡片或胶囊。图标、必要的圆形功能符号和第三方界面除外。首要保证可读性和焦点可见。
新自研部分遵循 [Mote 自研内容许可](MOTE-LICENSE.txt)，允许企业内部自用，对外商业预装、销售和付费分发需书面许可。不得将限制加到上游组件、已授权的旧版或无权改授的代码。发布前按文件核对授权、保留原声明，检查与依赖许可的兼容性；未经核对不发布。禁止标注整个发行版为 MIT 或禁止全部组件商用。
