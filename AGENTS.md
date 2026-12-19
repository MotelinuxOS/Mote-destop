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

## 滚动升级是交付条件

凡影响已安装系统、软件包、默认配置、镜像内容或发布流程的任务，动手前必读并执行 [升级等价性规范 §5](docs/system/upgrade-parity.md#5-agent-执行规范)。先列出包所有者、旧安装升级路径与用户选择保护方案。不得只改新装路径、强装可选项或批量清孤包。改后运行 `bash tests/installer/upgrade-parity.sh` 和相应用例，按 §5.5 交接。未发布、未实测不得宣称已送达或与新装等价。纯文档或仅 Live 变更须说明为何不影响已安装系统。

动手前按[专项规范索引](docs/system/upgrade-rules.md)选读所有命中项：U1 组件、U2 配置、U3 交付、U4 更新交互、U5 验收。交接注明适用编号及证据。

涉及 `mote.lock`、跨仓依赖、CI 检出或 ISO 输入时，先读[源锁维护手册](docs/mote-lock.md)，运行 `scripts/mote-lock plan`，报告保留或联动理由。不得为消除漂移自动追 main、忽略脏树或把前瞻探测当冻结验收。

## 轻量运行（强制）

修改会话、界面、后台任务或新增运行依赖前，执行[轻量运行规范 R1–R4](docs/system/light-runtime.md)。说明常驻必要性、事件来源、隐藏与退出后的资源处理；新增轮询须说明例外及退避。交接区分行为测试与实机性能证据。

涉及安装驱动、固件、GPU、内核、initramfs 或 ISO 硬件包裁剪时，先读[安装器硬件与驱动规范](docs/system/installer-hardware.md)。区分清单、Live、目标启动与真机证据；不得以节省空间为由删除未验证的启动或恢复能力。
