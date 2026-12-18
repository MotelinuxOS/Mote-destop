# Mote Launcher

独立的 Rust + CPUI 0.4.0 按需应用启动器，不依赖常驻 Shell。使用普通 CPUI 窗口以保留原生文本输入，暂不支持 Layer Shell 全屏覆盖。每次打开时读取一次目录；不建索引服务、不记录查询或启动历史。

![CPUI 测试预览](tests/snapshots/macos/launcher.png)

- `cargo run --locked -- --preview` 使用固定数据，收藏仅保留在内存，Enter 只显示选择结果。非 Linux 总是预览。
- Linux 开发机需 Rust、pkg-config 和 GIO 开发文件。用 `cargo build --release --locked` 构建，直接执行 mote-launcher。GIO 获取可见的桌面应用及本地化名称、分类、关键词，按桌面 ID 启动。搜索框不是命令行。
- ↑↓ 选择，PageUp / PageDown 翻页，Enter 启动，Esc 退出。可搜索名称、关键词、分类或桌面 ID。星号收藏只在用户主动保存时写入 `$XDG_CONFIG_HOME/mote-launcher/favorites`，默认位于 `~/.config` 下。
- Labwc 快捷键/菜单统一通过 `/usr/bin/mote-open-launcher`：优先 `MOTE_LAUNCHER`，其次 `$XDG_CONFIG_HOME/mote/launcher`（仅 `fuzzel`/`mote-launcher`），自动模式优先 `fuzzel`，找不到时才回退 `mote-launcher`；显式选择失败或取消不会二次拉起。本包为可选实验组件，不进入默认目标包清单。Mote Panel 实机模式采用同一顺序。
- 本地验证：`cargo test --locked`；macOS 加 `-- --include-ignored` 比对快照。目标机还需验证中文输入、同名桌面项、应用实际拉起、无权限收藏和冷启动响应。不要把示例目录渲染耗时当作生产性能。

## 中文检索

在任何语言环境下都尝试索引已安装应用提供的简繁中文 Name、GenericName、Keywords；缺失时补常见分类别名。支持全角拉丁字母归一化、关键词分词与中英混搜，例如「浏览器 Firefox」「终端」「文件管理器」。仅内置常用角色的拼音和简写，如 zhongduan、wjglq、llq；不是任意汉字拼音库。不会在线查询。中文环境使用中文搜索提示。

输入法候选阶段不接管上下键、翻页和 Esc；文字提交与回车同帧时不启动应用，须再按回车。中文测试用系统字体，不分发字体文件。[中文检索快照](tests/snapshots/macos/launcher-zh.png)。Linux 真机需检查会话输入法与 CJK 字体。

## 外观

构建依赖相邻的 ../mote-style 共享源码包。Linux 正常模式每次打开默认读取 XDG 配置目录的 mote/appearance；用 Mote Settings 修改。预览模式固定默认主题，不读取用户配置。
