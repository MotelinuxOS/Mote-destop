# 新镜像一次性 VM 复测证据（2026-12-19）

> 结论边界：使用提交 `dcbb7f9` 构建的新 ISO，在全新 QEMU/UEFI 一次性 VM 中完成**无手工补步骤**的离线安装、首次重启、镜像选择与 `pacman -Syu`；安装期自动 mirror 排序发现一个分支 bug，已在后续提交修复但尚未重建新 ISO 复测。

## 测试对象

- ISO：`mote-2026.12.18-x86_64.iso`
  - SHA-256：`641b01bd98db9cddb2ac378f93b34d641bf5955efb4b27d74ca554305d61caa6`
  - 来源：`MotelinuxOS/mote-desktop` `iso` 工作流 run `50345800806`（提交 `dcbb7f9`，包含 keyring/systemctl 修复、镜像选择代码、session/preview 资源）
- 离线 manifest 版本：`2026.12.18`；`root.squashfs` SHA-256：`466eac311a0e193a100a1b9d2cc25b5dcb6158274732f047c2deef838e2ea9be`；manifest SHA-256：`03e911692aabee387eeb7b1ef4fed38c54edd69f2c1b14c588ef4345ab05d477`
- VM：macOS arm64、QEMU 11.1.4、x86_64 TCG、OVMF UEFI、2048 MiB、全新 32 GiB qcow2、QEMU user-mode 网络（`10.0.2.15`）
- 安装方式：rescue 串口 root 控制台 + `mote-installer-exec --plan`；全程未手工执行 keyring/systemctl 修复命令

## 过程

### 1. 离线安装成功

新 ISO 的解码/安装事件完整走通到 `done`，包括 `configure` 阶段的 `pacman-key --init`/`--populate archlinux`/导入并本地签名 Mote 公钥、`bootloader` 阶段的 `systemctl --root=/mnt enable`，不再出现旧的 `arch-chroot` mask 失败。

原始串口日志：[install-serial.log](install-serial.log)

### 2. 首次从磁盘启动与桌面美化

![tuigreet 登录界面](02-installed-boot.png)

登录 `mote` 后，Mote Grid 壁纸、M 标识和顶部栏均正常显示（旧 ISO 的黑色壁纸问题已消失）：

![新镜像桌面：Mote Grid 壁纸与顶部栏](05-installed-desktop.png)

### 3. `mirror select` 实测

在真实 VM 网络下执行只读预览：

```sh
mote-system-config mirror select --dry-run --json
```

输出：`source=/usr/share/mote/mirror-candidates/arch.mirrorlist`、`total=3`、`reachable=3`、`chosen=https://geo.mirror.pkgbuild.com/core/os/x86_64`、`wrote=[]`。

![mirror select dry-run](06-mirror-select-dryrun.png)

实际写入（`sudo mote-system-config mirror select --json`）：`changed=true`、`dry_run=false`、`wrote=["/etc/pacman.d/mirrorlist"]`，按延迟排序 `geo → fastly → rackspace`。

![mirror select 写入 mirrorlist](07-mirror-select.png)

### 4. `pacman -Syu` 与 `[mote]` 包升级

在新镜像中直接运行 `sudo pacman -Syu --noconfirm`，**无需手工导入 keyring 或 lsign**：

- `core`/`extra`/`mote` 同步通过；
- `[mote]` 的 `mote-desktop 0.1.0-2` 从 Pages 下载并通过 keyring/完整性校验，完成升级；
- 事务后钩子执行 `Ensuring Mote repository configuration...`，未破坏 `[mote]` 配置。

![pacman -Syu 升级 mote-desktop 0.1.0-2](08-pacman-syu.png)

最终查询确认 `mote-desktop 0.1.0-2` 已安装，且 `/etc/pacman.d/mirrorlist` 为排序后的 3 个 Arch 镜像：

![版本与 mirrorlist 校验](09-verify.png)

## 本轮发现的 bug 与后续修复

- 安装时 `net::select_mirrorlist` 只在目标 `/etc/pacman.d/mirrorlist` 没有 active Server 时才调用；本次离线镜像本身自带 2 条 active Server，所以安装期没有写入排序结果（候选文件有 3 条）。
- 已修复 `exec.rs`：现在只要 Live 候选可达就写入排序后的 mirrorlist，全部不可达时才回退到目标已有配置；新增 `mirrorlist_choice_ranks_when_reachable_even_with_existing_target_mirrorlist` 单测。修复后的新 ISO 仍需下一次构建复测。

## 未测/说明

- GUI 逐页点击安装、`live-check.sh`/`installed-system-check.sh`、无网/损坏源等故障注入仍未在新镜像上逐条执行。
- 截图左下角的小方块为当前面板某个状态/图标渲染细节，不影响安装/更新链路，未在本次改动范围内。
- `[mote]` 国内镜像仍为空缺，见 [issue #2](https://github.com/MotelinuxOS/mote-desktop/issues/2)。
