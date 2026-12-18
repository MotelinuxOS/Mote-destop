# 首次可体验预览版与最小滚动更新路径

状态：提案 · 2026-12-18。不替代 [整机路线](README.md) 的发布验收；目标是在完整发布前先得到一个可安装、可通过原生 pacman 滚动更新的**最小预览系统**，避免为其另造更新器。

## 目标

- 机器从最小镜像安装一次后，继续通过原生 `pacman -Syu` 更新 Arch 官方包与 Mote 自建包，等于延续 Arch 滚动更新；不用每次更新都重做整机安装。
- 仓库侧持续发布新的 Mote 包版本；镜像只在基础环境或安装介质变化时重做。
- 开发期允许无签名开发镜像做验证；发布前必须走签名仓库与 `mote-keyring`（`SigLevel = Required DatabaseOptional`），不得用发布镜像的 TrustAll。

## 当前缺口

- 离线安装器与 ISO 正在并行实现，仓库里还没有已构建 ISO 或 Arch 包。
- `mote-catalog` 静态仓库工作流已扩展为同时构建 `mote-catalog` 与 `mote-destop` 的全部 Mote 包（`repo.yml` 检出 sibling `mote-destop`，调用其 `scripts/build-packages.sh`，签名验证后发布 Pages）；尚未在 GitHub 实际跑通。若 `mote-destop` 仍为私有，需要 `release` environment 的 `MOTE_DESTTOP_READ_TOKEN` 只读令牌。
- GitHub Pages 仓库 URL 需由维护者创建 `MOTE_REPO_URL` 仓库变量；`MOTE_GPG_PRIVATE_KEY` 只在受保护 `release` environment 配置。
- `mote-keyring` 包、目标 pacman keyring 的信任注入尚未实现；预览阶段用开发镜像的 `SigLevel = Optional TrustAll`（明确标记 DEV_UNSIGNED），发布前补齐。
- HP t628 只承担最低门槛运行验证与最终 Live USB 试启动，不承担 Rust/包构建。

## 最小路径

1. **冻结当前树**：先跑 `tests/installer/static.sh`、`tests/desktop/session-scripts`、 installer `cargo test --locked`，提交当前可用状态。
2. **发布仓库**：在 `mote-catalog` 运行 `Software repository` 工作流（`workflow_dispatch` 或 `v*` tag），从 Pages 得到带签名的完整 `[mote]` 仓库与 `mote-keyring.asc`；把 Pages 的 `Server = .../x86_64` 写入 GitHub 仓库变量 `MOTE_REPO_URL`。
3. **构建最小镜像**：运行 `Mote-destop` 的 `iso` 工作流（开发构建 `MOTE_UNSIGNED_DEV=1`）。当 `MOTE_REPO_URL` 非空时，`scripts/build-offline-source.sh` 会把它写入目标根的 `/usr/share/mote/repo.conf`，安装器再写入目标 `/etc/pacman.conf` 的 `[mote]` 段；开发预览默认 `Optional TrustAll`，可用 `MOTE_REPO_SIGLEVEL` 覆盖。
4. **VM 验收**：在 Mac 或 Linux 上留一份 ISO，先在一次性 UEFI VM/空白 qcow2 里离线安装，运行 `tests/installer/live-check.sh` 与 `installed-system-check.sh`，确认不是 Live 残留、能进入桌面；再在 VM 里跑 `pacman -Syu` 冒烟。
5. **HP t628**：VM 通过后才用 Live USB 启动试用（不覆盖现有 Mint）；如需真正安装，使用独立介质/磁盘并保留可回退的系统；不要在 HP 上编译。
6. **滚动更新验证**：改一个 Mote 包的 `pkgrel`（例如 `mote-branding` 或 `mote-session`），提交并触发仓库发布；已安装机器运行 `sudo pacman -Syu`，确认版本变化、用户配置保留、系统仍可启动；同时验证一次 Arch 官方仓库的 `-Syu` 与缓存降级恢复。

## 没有 GitHub Pages / 代理时的局域网预览

在 Mac/构建机本地构建包并起静态 HTTP 仓库（仅预览，不代替发布仓库）：

```sh
scripts/build-packages.sh
python3 -m http.server 8000 --directory dist/repo
# 构建镜像时：
MOTE_UNSIGNED_DEV=1 MOTE_REPO_URL=http://<构建机局域网IP>:8000/x86_64 scripts/build-iso.sh --build-packages
```

目标机用该镜像安装后，`/etc/pacman.conf` 会指向这台局域网静态仓库；重新构包后目标机 `sudo pacman -Syu` 即可看到新版本。`file://` 仓库地址被拒绝，不能泄漏到目标系统。

## 首次体验的出口条件

- 至少一次从干净 UEFI VM 完成离线安装、首次重启进入 Mote 桌面，并通过 `installed-system-check.sh`。
- 已安装系统通过 `[mote]` 仓库完成一次 Mote 包版本升级，配置未被覆盖，随后重启仍可登录。
- 同一系统完成一次 Arch 官方包 `pacman -Syu`，无未处理的部分升级或签名绕过。
- 记录实际镜像摘要、提交、仓库 URL、升级前后 `pacman -Q` 与失败/未测项；没有真实记录不写“通过”。

## 风险与边界

- 开发预览的 `Optional TrustAll` 只用于一次性测试机/VM，**不可发布**；发布必须补齐 `mote-keyring` 并改用 `Required DatabaseOptional`。
- 仓库发布只有在 `MOTE_GPG_PRIVATE_KEY` 配置后才生效；私钥不入库/镜像/日志。
- 本路径不承诺时间表；先完成最小 VM 体验，再扩展到桌面完整验收与性能预算。
