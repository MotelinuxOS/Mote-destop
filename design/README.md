# Mote Grid preview

直接打开 Mote-Grid.html，无需服务器或安装依赖。修改 index.html、grid.css、desktop.js、assets/ 后，在本目录运行：

    node --check desktop.js
    node bundle.mjs

运行时无外部依赖。可选 DOM 测试需要 linkedom 0.18.15，已安装时运行：

    node check.mjs
    node check.mjs --portable

也可用 MOTE_TEST_DOM 指定本地 linkedom worker 模块的 file: URL。测试不启动浏览器、不访问硬件。详见 [交互与原生移交清单](../docs/grid-desktop.md)。

assets/ 的 Crystal SVG、壁纸和字体原拉丁部分来自 Mote Design 0.2.0，保留 [MIT 原声明](assets/MIT-legacy.txt)。新增中文字形、Grid 标记及本预览自研部分见 [Mote 许可](../MOTE-LICENSE.txt)。单文件内附两份许可。不要用本演示替代真实锁屏、登录或安装程序。
