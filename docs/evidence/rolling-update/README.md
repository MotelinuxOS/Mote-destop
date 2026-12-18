# 最小镜像离线安装与 `[mote]` 滚动更新实测证据（2026-12-18/19）

> 结论边界：**不是完整发布验收**。这是一次在旧预览 ISO 上完成的最小链路实测；过程中发现并修复了安装器的两个真实缺陷，但修复后的新 ISO 尚未重新构建复测。所有未测项在文末列出。

## 测试对象与环境

- ISO：`mote-2026.12.18-x86_64.iso`
  - SHA-256：`e77b3dd31337a938d6cdb884bdb00b8dfd4062a9daedef4d3c8a2976d64c4794`
  - 来源：`MotelinuxOS/mote-desktop` `iso` 工作流 run `50311572163`（提交 `d41ed9b9304fb65e460e1b06f7df38056304e84d`，`MOTE_UNSIGNED_DEV=1` 开发构建）
- 离线 manifest 版本：`2026.12.18`；镜像 `root.squashfs` SHA-256：`12e54d8f50d5974c60f5842b2c9938d58320d1bfa5bff6c40176a564419e517d`
- 目标仓库：`https://motelinuxos.github.io/mote-catalog/x86_64`（签名发布密钥指纹 `7505 481A 5957 053E 141D 3C58 6350 0825 038B 9270`）
- VM：macOS arm64 上 QEMU 11.1.4，x86_64 TCG（无 KVM/HVF），OVMF UEFI，2048 MiB RAM，32 GiB 空白 qcow2，QEMU user-mode 网络（guest 获得 `10.0.2.15`）
- 说明：`live` 图形方式启动过（见 `00-live-installer.png`）；离线安装走 rescue 引导的串口 root 控制台，用 `mote-installer-exec --plan` 执行；安装后的桌面/终端通过 VNC + QMP 键盘鼠标注入操作并抓帧。

## 过程记录

### 1. Live 安装程序启动

`tests/installer/vm-acceptance.sh --mode live` 启动 ISO，到达 graphical target，`Greeter daemon`/`mote` 会话启动，抓到安装程序首屏（地区与输入）。

![Live 安装程序首屏](00-live-installer.png)

![Rescue 串口启动后的 root 控制台](01-rescue-console.png)

修复了该验收脚本的两个匹配缺陷：日志实际是 `Started Greeter daemon.`（不是 `Started greetd.service`）以及 `Reached target Graphical Interface`（不是 `graphical.target`），见 `tests/installer/vm-acceptance.sh`。

### 2. 离线安装（`--plan`）与发现的 Bug #1

rescue 控制台里 `mote-installer --probe` 得到 `/dev/vda`；`mote-installer-exec --check-plan` 通过后执行 `--plan`。安装完成分区、格式化、离线展开、fstab、配置、账户、locale、initramfs 直到 `bootloader` 阶段失败：

```
{"event":"failed","stage":"bootloader","message":"arch-chroot 失败（退出码 1）：","writable":true,...}
```

原始串口事件日志：[install-serial.log](install-serial.log)

根因：rescue 引导参数带 `systemd.mask=greetd.service`，而 `arch-chroot /mnt` 绑定了 Live 的 `/run`，目标里的 `systemctl enable greetd ...` 看到 Live `/run/systemd/generator.early/greetd.service` 是 masked，静默退出 1。

手工验证 `systemctl --root=/mnt enable greetd systemd-networkd systemd-resolved systemd-timesyncd` 成功（创建了 `display-manager.service`）；补建 `default.target -> graphical.target` 后卸载。**修复已写入 `exec.rs`**：改用 `systemctl --root=<target>`，并加静态断言。

### 3. 首次从磁盘启动与桌面

重启用已安装磁盘，systemd-boot 进入 `tuigreet` 图形登录，登录 `mote` 后进入 labwc + Ironbar 桌面；`fastfetch` 显示 Mote Linux ASCII、labwc Wayland、IP `10.0.2.15`。

![tuigreet 登录界面](02-installed-boot.png)

![输入用户名](03-login-username.png)

![已安装 Mote 桌面](05-installed-desktop.png)

注：截图中桌面壁纸当时为黑色，且部分中文字符缺字（VM 环境下默认字体/壁纸行为）；这些不在本次安装链路范围内，已如实保留截图。

![fastfetch 在已安装系统](07-installed-fastfetch.png)

### 4. `pacman -Syu` 与发现的 Bug #2 / #3

第一次执行 `sudo pacman -Syu --noconfirm`：同步 `core`/`extra`/`mote` 数据库时，`mote.db` 验签失败——目标系统 pacman keyring 不认识发布密钥 `7505481A5957053E141D3C5863500825038B9270`。

![mote 数据库密钥未知](09-pacman-syu.png)

下载 Pages 的 `mote-keyring.asc` 并用 `pacman-key --add` + `--lsign-key` 本地签名：

![导入 Mote 公钥](11-key-add.png)

再次 `pacman -Syu`：三库同步通过，但 Arch 官方包 `gawk`/`hwdata` 验证失败——“签名者未知”，因为离线目标根没有初始化/填充 pacman keyring。

![Arch 官方包签名者未知](13-pacman-syu-trusted.png)

`pacman-key --populate archlinux` 报错“没有签名可用的私密密钥，先 `pacman-key --init`”：

![populate 失败：未 init](14-keyring-populate.png)

执行 `pacman-key --init`、`--populate archlinux`、重新导入并本地签名 Mote 公钥（`pacman-key --init` 重复执行 RC=0，幂等）：

![初始化 keyring 并填充](15-keyring-init.png)

再次 `sudo pacman -Syu --noconfirm`：`core`/`extra`/`mote` 同步通过，升级了 `gawk-5.4.2-1` 与 `hwdata-0.414-1`，完成 post-transaction hooks。

![pacman -Syu 成功](16-pacman-syu-success.png)

最后执行 `sudo pacman -S --noconfirm mote-branding`：从 Pages `[mote]` 下载 `mote-branding-0.1.0-3-any`（22.5 KiB），keyring 检查、包完整性检查通过并重装。

![从 [mote] 下载验签并重装 mote-branding](17-mote-package-install.png)

## 已写入仓库的修复（尚未用新 ISO 复测）

- `components/mote-installer/src/exec.rs`
  - `initialize_target_keyring()`：目标 chroot 中 `pacman-key --init` + `--populate archlinux`；若目标存在 `[mote]` 配置，把 Live `/usr/share/mote/mote-keyring.asc` 复制到目标 `/usr/share/mote/`，`pacman-key --add`，解析指纹后 `pacman-key --lsign-key`。
  - `enable_target_services()`：使用 `systemctl --root=<target> enable ...`，避免 Live `/run` 的 greetd mask 干扰。
  - 新增 key fingerprint 解析单测。
- `scripts/build-offline-source.sh`：目标 `[mote]` 默认 `SigLevel = Required DatabaseOptional`（显式 `MOTE_REPO_SIGLEVEL` 仍可覆盖）。
- `scripts/build-iso.sh`：当 `MOTE_REPO_URL` 非空时要求并提供 `MOTE_REPO_KEYRING`（默认 `$OUT_DIR/mote-keyring.asc`），校验 ASCII-armored 公钥后拷贝到 Live `/usr/share/mote/mote-keyring.asc`。
- `.github/workflows/iso.yml`：抓取 `${MOTE_REPO_URL%/}/mote-keyring.asc`，校验含 PGP 指纹，传入 `MOTE_REPO_KEYRING=dist/mote-keyring.asc`。
- `tests/installer/static.sh`：新增 keyring/systemctl/公钥链路断言。

已运行检查：`bash tests/installer/static.sh` 通过；`cargo test --locked --lib --bins` 通过（49 lib + 7 UI/bin 测试，含新增解析单测）。

## 未测/待复测

- 用包含上述修复的新 ISO 重新离线安装，确认**无需手工**执行任何 keyring/systemctl 命令即可启动并 `pacman -Syu`。
- `tests/installer/live-check.sh`、`installed-system-check.sh` 尚未在这台 VM/新镜像上执行。
- 尚未走 GUI 逐页点击安装（本次走 rescue 串口 `--plan`）。
- 尚未向 `[mote]` 发布更高 `pkgrel` 的 Mote 包并在已安装系统演示版本号升级；本次验证了 `pacman -Syu` 数据库同步/官方包升级与 `[mote]` 包下载验签重装。
- 真实硬件 HP t628 上的 Live USB 启动与安装仍未进行。
- 桌面壁纸/字体缺字等待并行工作项，不在本次安装链路结论内。
