# mote-welcome（P1 可选原型）

状态：**P1 欢迎中心可选原型，未上线/未发布**；仅作为 Desktop 内可选包试验，不在默认 meta/target/ISO 闭包，不自动启动、不阻塞登录、无常驻服务、不访问网络。

- `mote-welcome`：只读默认面板，展示版本、可选终端/设置/软件中心入口、离线升级/救援提示；完成状态仅在用户显式 `--complete` 时保存（`$XDG_CONFIG_HOME/mote/welcome/state`，权限 0600），`--reset` 清除，`--status`/`--json` 可查询；默认不写文件。
- `mote-welcome.desktop`：用户可手动打开的桌面入口；无 autostart/login hook。
- `docs/user` 五篇离线用户指南由本包安装到 `/usr/share/doc/mote/user/`，欢迎面板指向该路径；不联网即可查看。
- 不复制安装器，不代替设置中心/软件中心/终端配置；后续 GUI 欢迎页需在本原型基础上单独设计评审。
