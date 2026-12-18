# 安装器验收运行手册

前置：一次性 x86_64 Arch 构建/测试机（KVM 优先）或支持 OVMF 的 QEMU；不要在宿主机真实磁盘上演练。以下命令都在 `Mote-destop` 仓库根目录执行。

## 本地静态/单元验证（可在 macOS）

```sh
cd components/mote-installer
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets   # 仅样式警告
cd ../..
bash tests/installer/static.sh
```

## 在 Arch 构建机构建 ISO

```sh
# 需要 base-devel、archiso、rust、git、repo-add、bsdtar、squashfs-tools、libisoburn、xorriso、mtools、dosfstools、e2fsprogs、gnupg、librsvg、fastfetch
sudo bash scripts/build-iso.sh --build-packages
bash scripts/verify-iso.sh dist/mote-*.iso
```

`build-packages.sh` 在 root 下会自动通过 `runuser` 切换到非特权构包用户（优先 `SUDO_USER`，否则创建 `motebuild`），避免 `makepkg` 拒绝 root；`mote-installer` 的 PKGBUILD 在临时目录编译 Rust 两个二进制。CI 的 `iso.yml` 已安装 `rust`/`git` 并先跑安装器测试与静态检查。

## QEMU 验收

```sh
# 1) Live 启动到非特权图形安装器并抓帧/串口日志
tests/installer/vm-acceptance.sh --state-dir /tmp/mote-vm --iso dist/mote-*.iso --mode live --vnc-port 5911

# 2) 通过 VNC 127.0.0.1:5911 在图形向导完成安装（或 --mode all 在首次抓帧后暂停等待手动安装）
#    安装器在写入前会再次核对磁盘与软件源，再要求“开始写入磁盘”。

# 3) 已安装磁盘离线重启，验证图形登录
tests/installer/vm-acceptance.sh --state-dir /tmp/mote-vm --mode installed --vnc-port 5912
```

`vm-acceptance.sh` 会等待串口出现 `Started greetd.service`，用 QMP `screendump` 抓取 `live.ppm`/`boot.ppm`，并断言帧不是空白/纯色；证据（`summary.txt`、串口日志、PPM）保留在 state 目录。QEMU 只操作 state 目录里的 qcow2，VNC 只绑定 `127.0.0.1`，不会接触宿主机块设备。

### Live 救援控制台检查

在 systemd-boot 菜单选第二项 `Mote Linux rescue console`（或 QMP 发送 Down+Enter）；root 控制台里可执行：

```sh
runuser -u mote -- /usr/bin/mote-installer --probe
runuser -u mote -- /usr/bin/mote-installer-exec --check-plan /nonexistent
runuser -u mote -- /usr/bin/mote-installer-exec --plan /nonexistent </dev/null
```

也可把 `tests/installer/live-check.sh` 内容粘贴到 root shell 执行（断言 `--probe` 中安装介质、已挂载、分区/签名、只读、状态不明盘全部 `eligible=false`，仅空白盘可选；非 root 执行器输出 `"event":"failed"` 且 `"writable":false`）。

### 已安装系统检查

图形登录后打开终端用 `sudo`（输入图形账户密码）运行，或通过救援 ISO 的 `arch-chroot` 运行：

```sh
bash /path/to/installed-system-check.sh   # 或将脚本内容粘贴到 root shell
```

检查：目标 `pacman.conf` 无 `[mote]`/`file://`；mirrorlist 有启用 HTTPS；`/boot/loader/loader.conf` 默认 `mote-linux.conf`、`editor no`；主/fallback 两个 entry；`bootctl` 安装到 ESP；`display-manager.service -> greetd.service`；greetd 用 `tuigreet --cmd /usr/bin/mote-session`；无 `/usr/bin/mote-installer*`、Live 用户会话脚本、polkit 规则、getty 自动登录 drop-in；`/etc/mkinitcpio.conf` 与 initramfs 含 microcode；目标用户密码已设置且 sudoers wheel 规则有效。

## 场景清单（发布门槛）

在一次性 UEFI VM 中逐项记录结果与证据；没有实跑不要写“通过”：

- [ ] 正常项：自动进入非特权 `mote` 图形的 labwc + 安装器；无 tty1/serial 自动登录。
- [ ] 救援项：`mote.rescue` 才出现 root 控制台；正常项无该入口。
- [ ] 无网/断网：`--net-check` 与执行器 `preflight` 在写盘前拒绝（`writable:false`）。
- [ ] 无盘：`--probe` 无 eligible 盘；界面不能继续。
- [ ] 多盘/含数据盘：已有分区/文件系统/挂载/swap 的盘均不可选；默认不选盘。
- [ ] 安装介质：ISO/USB 所在整盘被标记“安装介质”且不可选。
- [ ] 热拔插/计划变化：核对后移除/更换目标盘或容量变化，执行器重探测失败且不写盘；确认被撤销。
- [ ] 授权失败：移除/禁用 polkit 规则或拒绝授权，GUI 收到退出码 126/127 并显示授权失败，`writable:false`。
- [ ] 写入前取消：在 `verified` 后发送取消/关闭 GUI，未创建分区。
- [ ] 写入后失败：在一次性 VM 注入写盘后失败，错误带恢复边界，不自动重试分区。
- [ ] 低分辨率：窗口 min 720×480 与滚动可用，中文显示正常。
- [ ] 中文输入：GTK/IME 或 XWayland 输入在 Live 中可输入（首版至少验证现有输入法）。
- [ ] 安装后拔介质重启：磁盘离线启动到 greetd/tuigreet 图形登录；登录进入 Mote 桌面；无安装器/Live 残留；用户密码可登录；`pacman -Syu` 可用。
- [ ] 凭据泄露：`ps`/日志/计划文件/执行器输出中无密码与目标用户密码；方案文件 0600 且无残留。
