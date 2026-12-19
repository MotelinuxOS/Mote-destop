# Mote Grid · 共享外观

Linux 用户通过设置 → 外观预览，保存写入 $XDG_CONFIG_HOME/mote/appearance（默认 ~/.config/mote/appearance）。撤销恢复最近保存值。没有配置时库默认使用浅色鸢尾紫，独立 HTML 演示从深色开始；Mote 会话首次登录会 seed 深色鸢尾紫的默认外观到用户配置（已有配置不覆盖，可在设置中随时改浅色）。保存不改变其他工具包主题，不启动后台同步进程。

| 配置键 | 允许值 |
| --- | --- |
| mode | light、dark |
| accent | iris 鸢尾紫、ocean 冰川蓝、mono 单色、amber 琥珀、rose 蔷薇、mint 薄荷青 |
| motion | normal、reduced |

每行 key=value。旧版 mint、ocean、iris 沿用原键；无法识别的值在读取时忽略。保存时仅输出这三个键。浅色界面采用深色强调，深色界面采用明亮强调；按钮文字由 CPUI 按对比度选择。

设置窗口实时预览；Linux 启动器、控制中心和实验顶栏在创建进程时读取一次，已经运行的顶栏需重启或重新登录。Layer Shell 仍关闭动画。预览模式不读写真实偏好。安装器使用默认主题，不从 Live 用户继承配置。

验证：cargo test --offline --locked。测试覆盖 12 种颜色组合的持久化、明暗判断、正文与主按钮静态对比度。不是完整无障碍测试。验收仍需真实 Labwc 会话检查保存/重登、125%/150%/200% 缩放、键盘焦点与多屏。
