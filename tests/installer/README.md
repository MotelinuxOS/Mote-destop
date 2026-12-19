# 安装器验收运行手册

前置：一次性 x86_64 Arch 构建/测试机（KVM 优先）或支持 OVMF 的 QEMU；不要在宿主机真实磁盘上演练。以下命令都在 `mote-desktop` 仓库根目录执行。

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
# 开发构建：使用内嵌临时开发密钥签名离线清单（产物不可发布）
sudo MOTE_UNSIGNED_DEV=1 bash scripts/build-iso.sh --build-packages
bash scripts/verify-iso.sh dist/mote-*.iso --offline-source dist/offline-source
# 发布构建：必须提供 MOTE_SIGN_KEY（签名密钥不入仓/不入 ISO，只导出公钥 keyring）
sudo MOTE_SIGN_KEY=<gpg-key-id> bash scripts/build-iso.sh --build-packages
bash scripts/verify-iso.sh dist/mote-*.iso --offline-source dist/offline-source
```

`build-packages.sh` 在 root 下会自动通过 `runuser` 切换到非特权构包用户（优先 `SUDO_USER`，否则创建 `motebuild`），避免 `makepkg` 拒绝 root；`mote-installer` 的 PKGBUILD 在临时目录编译 Rust 两个二进制。CI 的 `iso.yml` 已安装 `rust`/`git` 并先跑安装器测试与静态检查。

`build-iso.sh` 在打包 Live 之前还会执行 `scripts/build-offline-source.sh`：用 `images/archiso/mote/target-packages.x86_64` 通过 `pacstrap` 构建干净目标根（保留 pacman 本地数据库，剔除构建机标识与所有 Live 专用文件），生成 `root.squashfs`（zstd）与 `manifest.json`（绑定版本、架构、镜像摘要/大小、展开大小、文件数、内核与包版本表），用 `MOTE_SIGN_KEY` 或开发密钥签名并把清单、签名、镜像和公钥 keyring 放到 Live 根 `/opt/mote/source` 与 `/usr/share/mote/offline-keyring.gpg`。`dist/offline-source/` 是构建侧边车，供 `verify-iso.sh --offline-source` 校验摘要、签名与必要包；开发构建存在 `DEV_UNSIGNED` 标记时必须视为不可发布。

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

检查：目标 `pacman.conf` 无 `[mote]`/`file://`；mirrorlist 有启用 HTTPS；`mote-launcher`/`mote-settings` 已安装，Labwc 快捷键通过 `/usr/bin/mote-open-launcher` 与 `xdg-terminal-exec`；`/boot/loader/loader.conf` 默认 `mote-linux.conf`、`editor no`；主/fallback 两个 entry（含 `splash`）；`bootctl` 安装到 ESP；Plymouth 主题与 `mote-plymouth` 已安装，`/etc/plymouth/plymouthd.conf` 默认 `Theme=mote`，`mkinitcpio.conf` 含 `plymouth` hook 且 initramfs 内嵌主题；swaybg/swaylock 与 Mote 默认配置存在；mote-screensaver、`mote-idle` 与可配置的屏保/锁屏链路存在（默认 300/600 秒）；display-manager.service -> greetd.service；greetd 使用带 Mote Grid 主题、`Mote Linux` 标题/问候语、记住用户名与密码星号的 `tuigreet --cmd /usr/bin/mote-session`；`/etc/os-release` 链接到 `../usr/share/mote/os-release` 且无包归属、Fastfetch 默认 ASCII 字符画并报告 `Mote Linux`；无 `/usr/bin/mote-installer*`、Live 用户会话脚本、polkit 规则、getty 自动登录 drop-in；`/etc/mkinitcpio.conf` 与 initramfs 含 microcode；目标用户密码已设置且 sudoers wheel 规则有效。

## 真实写入怎么测（只允许一次性 UEFI VM）

真实写入绝不针对宿主机磁盘、宿主目录或透传块设备。所有写盘均只发生在 `--state-dir` 内新建的 `disk.qcow2` 上：QEMU 使用 OVMF（pflash code + 每次复制的新 vars），VNC 仅绑定 `127.0.0.1`，ISO 只读挂载；每个失败变体都必须使用新的 state-dir 和新的空白虚拟盘，不能复用上一变体的盘。`--no-network` 会省略网卡（离线部署接入 D1 产物后默认用于安装/冷启测试）；当前 GUI 为显式在线高级模式，在线路径测试才加网卡。

`tests/installer/vm-disk-guard.sh` 负责“零写入”证据：在 VM 停止时记录 `disk.qcow2` 的 SHA-256、`qemu-img info --output=json` 与 `qemu-img map --output=json` 摘要，VM 停止后逐项比对；空盘只读启动不会改动 qcow2 字节（本机 QEMU 11.1.4 已验证）。

### A. 写前拒绝 / 取消（目标盘必须零写入）

```sh
# 每个变体一个全新 state-dir；先建盘并记录基线
tests/installer/vm-disk-guard.sh new --state-dir /tmp/mote-zero --disk-size 32G
tests/installer/vm-disk-guard.sh baseline --state-dir /tmp/mote-zero

# 启动 Live，抓帧后通过 --interactive 保持 VM 打开；
# 在 VNC 中执行该变体的拒绝动作（例如核对后拔掉/替换虚拟盘、取消安装、
# 无网时拒绝、授权失败；离线损坏源/错误签名在 D1 产物接入后同法注入）
tests/installer/vm-acceptance.sh --state-dir /tmp/mote-zero \
    --iso dist/mote-*.iso --mode live --interactive --vnc-port 5911
# 按 Enter 停止 VM 后，断言目标盘与基线完全一致
tests/installer/vm-disk-guard.sh verify --state-dir /tmp/mote-zero
```

- 写前拒绝的串口/执行器日志必须包含 `writable:false`；若出现 `writable:true` 或 `vm-disk-guard` 报告盘已变化，该变体直接 FAIL。
- 旧 schema / 未知字段 / 改来源 / 重放确认用已生成的 `plan.json` 通过 Live 救援控制台 `mote-installer-exec --check-plan` 与 `--plan`（stdin 发送 `CANCEL`）复测；这类计划在任何写入器调用前被拒绝。
- 热拔插用 QMP 或 QEMU monitor 在核对后移除/替换 virtio 盘（只操作该 VM 的 qcow2），确认执行器重探测失败且零写入。

### B. 成功写入 + 拔 ISO 冷启动

```sh
tests/installer/vm-disk-guard.sh new --state-dir /tmp/mote-write --disk-size 32G
tests/installer/vm-acceptance.sh --state-dir /tmp/mote-write \
    --iso dist/mote-*.iso --mode all --vnc-port 5912
# 在 VNC 中完成图形安装；安装器报告完成后回到终端按 Enter（先不拔盘）。
# 脚本停止 VM，然后仅用该 state-dir 的磁盘冷启动；启动时不挂 ISO。
```

- 安装后第一次冷启：`--mode installed --fresh-ovmf --no-network` 更严格地模拟“独立固件变量 + 无安装介质 + 离线”启动，应进入 greetd 图形登录；VNC 登录后在目标系统运行 `installed-system-check.sh`。
- 第二次冷启再次验证账户、语言、引导和“安装器不出现、不被自动重装”；随后联网执行一次 `pacman -Syu` 和桌面启动验证。
- 成功路径的盘**应当变化**；可事后 `qemu-img check` 与启动验证，不要拿 `vm-disk-guard verify` 当成功断言。

### C. 写入中断（W1–W5）与故障注入

- W1 分区、W2 部署、W3 配置、W4 引导、W5 封存分别测：每个变体新建 state-dir/空白虚拟盘，在对应阶段可见时用 `scripts/qemu-test.sh stop --state-dir ...`（QMP quit）或直接断电方式中断。
- 通过标准：执行器显示最后完成阶段、`writable:true` 与恢复边界；不会自动续写、回滚或重试分区；重启 Live 后半成品盘因已有分区/文件系统签名被列为不可选（不是空盘）。
- 半成品盘保留作只读救援/诊断证据；下一次成功测试必须换全新空白盘。写入后错误（例如删除介质、模拟空间不足）同变体注入，同样不得自动重试或切回在线。

当前边界：离线镜像构建与安装后端已在代码/脚本中接入，但本机 macOS 未执行 Arch 构建或真实 VM 验收；所有离线真实写入、损坏源、错误签名、容量不足、热拔插与中断用例仍须按上述 guard 流程在一次性 UEFI VM 补跑，未录得证据前不得宣称通过。伪设备/伪写入器的对应零写入断言已在 `cargo test --lib` 覆盖。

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

### 驱动基线检查

运行 `python3 tests/installer/driver-baseline.py` 注入缺包、重复包与内核不一致；已由 static.sh 调用。实际候选请运行上面的 `verify-iso.sh --offline-source` 流程；REVIEW 需逐项解释。详见[硬件判定与 H00–H07 用例](../../docs/system/installer-hardware.md)。
