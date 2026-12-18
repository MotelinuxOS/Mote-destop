# 首次可体验预览版与最小滚动更新路径

状态：提案 · 2026-12-18。不替代 [整机路线](README.md) 的发布验收；目标是在完整发布前先得到一个可安装、可通过原生 pacman 滚动更新的**最小预览系统**，避免为其另造更新器。

## 目标

- 机器从最小镜像安装一次后，继续通过原生 `pacman -Syu` 更新 Arch 官方包与 Mote 自建包，等于延续 Arch 滚动更新；不用每次更新都重做整机安装。
- 仓库侧持续发布新的 Mote 包版本；镜像只在基础环境或安装介质变化时重做。
- 开发期允许无签名开发镜像做验证；发布前必须走签名仓库与 `mote-keyring`（`SigLevel = Required DatabaseOptional`），不得用发布镜像的 TrustAll。

## 当前缺口

- 离线安装器与 ISO 已能在 QEMU/UEFI 下启动并完成离线安装、首次重启进入桌面；过程截图与原始日志见 [滚动更新证据](../evidence/rolling-update/README.md)。`live-check.sh`、`installed-system-check.sh` 尚未在新镜像里逐条跑完。
- `mote-catalog` 静态仓库工作流已扩展为同时构建 `mote-catalog` 与 `mote-desktop` 的全部 Mote 包（`repo.yml` 检出 sibling `mote-desktop`，调用其 `scripts/build-packages.sh`，签名验证后发布 Pages），并已成功发布签名仓库与 `mote-keyring.asc`；若 `mote-desktop` 仍为私有，需要 `release` environment 的 `MOTE_DESKTOP_READ_TOKEN` 只读令牌。
- GitHub Pages 仓库 URL 已配置为 `MOTE_REPO_URL=https://motelinuxos.github.io/mote-catalog/x86_64`；`MOTE_GPG_PRIVATE_KEY` 只在受保护 `release` environment 配置。
- **2026-12-18 已修复并补测试**：安装器在写目标配置后会初始化目标 pacman keyring（`pacman-key --init` + `--populate archlinux`），并在目标带 `[mote]` 配置时把 ISO 内的 `mote-keyring.asc` 导入并本地签名；目标 `[mote]` 默认改用 `Required DatabaseOptional`。`iso` 工作流会抓取 `mote-keyring.asc` 并传入 `build-iso.sh`。救援模式下 `systemctl enable` 改用 `systemctl --root=<target>`，避免 Live 的 `systemd.mask=greetd.service` 泄漏到目标。**新修复尚未重新构建 ISO 复测**：已保留下来的 `mote-2026.12.18-x86_64.iso` 是修复前构建；其安装实测中手工补做了 keyring 与 `systemctl --root` 步骤（见证据）。
- `mote-keyring` 独立包仍待后续补齐；当前由 ISO 内公钥 + 安装器写入目标 keyring 完成信任引导。
- HP t628 只承担最低门槛运行验证与最终 Live USB 试启动，不承担 Rust/包构建。

## 最小路径

1. **冻结当前树**：先跑 `tests/installer/static.sh`、`tests/desktop/session-scripts`、 installer `cargo test --locked`，提交当前可用状态。
2. **发布仓库**：在 `mote-catalog` 运行 `Software repository` 工作流（`workflow_dispatch` 或 `v*` tag），从 Pages 得到带签名的完整 `[mote]` 仓库与 `mote-keyring.asc`；把 Pages 的 `Server = .../x86_64` 写入 GitHub 仓库变量 `MOTE_REPO_URL`。
3. **构建最小镜像**：运行 `mote-desktop` 的 `iso` 工作流（开发构建 `MOTE_UNSIGNED_DEV=1`）。当 `MOTE_REPO_URL` 非空时，工作流会抓取仓库的 `mote-keyring.asc` 供 ISO 携带；`scripts/build-offline-source.sh` 把它写入目标根的 `/usr/share/mote/repo.conf`（默认 `SigLevel = Required DatabaseOptional`），安装器再写入目标 `/etc/pacman.conf` 的 `[mote]` 段、初始化目标 keyring 并导入/本地签名 Mote 公钥。
4. **VM 验收**：在 Mac 或 Linux 上留一份 ISO，先在一次性 UEFI VM/空白 qcow2 里离线安装，运行 `tests/installer/live-check.sh` 与 `installed-system-check.sh`，确认不是 Live 残留、能进入桌面；再在 VM 里跑 `pacman -Syu` 冒烟。2026-12-18 已通过 rescue 串口 `--plan` 完成一次离线安装与首次重启，但那是修复 keyring/systemctl 之前的镜像，手工补步骤后验证通过；见 [证据](../evidence/rolling-update/README.md)。
5. **HP t628**：VM 通过后才用 Live USB 启动试用（不覆盖现有 Mint）；如需真正安装，使用独立介质/磁盘并保留可回退的系统；不要在 HP 上编译。
6. **滚动更新验证（进行中）**：已安装系统已实测 `pacman -Syu` 同步 `mote` 数据库、升级 Arch 官方包并从 Pages 签名仓库下载/验签/重装 `mote-branding 0.1.0-3`（截图见证据）；尚未向 `[mote]` 发布更高版本 `pkgrel` 来演示版本号升级，这一步需要下一次仓库发布。

## 没有 GitHub Pages / 代理时的局域网预览

在 Mac/构建机本地构建包并起静态 HTTP 仓库（仅预览，不代替发布仓库）：

```sh
scripts/build-packages.sh
python3 -m http.server 8000 --directory dist/repo
# 构建镜像时（同时需要 MOTE_REPO_KEYRING 指向与包仓库匹配的公钥）：
MOTE_UNSIGNED_DEV=1 MOTE_REPO_URL=http://<构建机局域网IP>:8000/x86_64 scripts/build-iso.sh --build-packages
```

目标机用该镜像安装后，`/etc/pacman.conf` 会指向这台局域网静态仓库；重新构包后目标机 `sudo pacman -Syu` 即可看到新版本。`file://` 仓库地址被拒绝，不能泄漏到目标系统。

## 首次体验的出口条件

- 至少一次从干净 UEFI VM 完成离线安装、首次重启进入 Mote 桌面，并通过 `installed-system-check.sh`。
- 已安装系统通过 `[mote]` 仓库完成一次 Mote 包版本升级，配置未被覆盖，随后重启仍可登录。
- 同一系统完成一次 Arch 官方包 `pacman -Syu`，无未处理的部分升级或签名绕过。
- 记录实际镜像摘要、提交、仓库 URL、升级前后 `pacman -Q` 与失败/未测项；没有真实记录不写“通过”。

## 风险与边界

- 目标 `[mote]` 默认使用 `Required DatabaseOptional`，公钥由 ISO 携带并由安装器导入目标 keyring 本地签名；只有显式设置 `MOTE_REPO_SIGLEVEL="Optional TrustAll"` 才放宽，用于一次性测试，**不可发布**。
- 仓库发布只有在 `MOTE_GPG_PRIVATE_KEY` 配置后才生效；私钥不入库/镜像/日志。
- 本路径不承诺时间表；先完成最小 VM 体验，再扩展到桌面完整验收与性能预算。
