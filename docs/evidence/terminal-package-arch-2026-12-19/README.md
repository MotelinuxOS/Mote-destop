> **历史说明**：本记录针对分包前的 `mote-bash-config` 原型配方；后续 P1 已拆为 `mote-terminal`（公共调色板/预览）、`mote-bash-config`、`mote-zsh-config` 三包，新验证见 [terminal-split-arch-2026-12-19](../terminal-split-arch-2026-12-19/README.md)。本文保留为历史证据。

# `mote-bash-config` Arch 构包与 pacman 生命周期（ADR 0012 P1 · T05 局部）

性质：**一次性 Arch 构建机上的可选包生命周期实测**；不是发布候选验收，不涉及仓库发布或默认系统变更。

## 对象与环境

- 源码：`mote-desktop` 提交 `1ac4c4e`（P1 可选包配方，`pkgrel=1`）。
- 环境：一次性 Arch 构建机（`base-devel`），`makepkg 7.1.0`、`bash 5.3.20-1`、`pacman`；`MOTE_SIGN_KEY` 未设置，构建为本地未签名开发包（未发布）。
- 构包方式：仅复制本包所需的最小仓库片段（`packages/mote-bash-config`、`terminal/`、`scripts/build-packages.sh`），执行仓库自带构包脚本：
  ```sh
  MOTE_ONLY_PACKAGES=mote-bash-config bash scripts/build-packages.sh
  ```
  该路径同时验证了 `scripts/build-packages.sh` 的 `mote-bash-config` 分支复制 `terminal/` 源码与 `package()` 安装规则。
- 升级候选：在隔离构建副本将 `pkgrel` 改为 2 后按同路径再构建一次（仅生命周期夹具，不修改仓库正式配方版本号）。

## 结果

| 检查 | 结果 |
| --- | --- |
| 构建 `0.1.0-1` | 成功；包 SHA-256 `3b4a44458320c6377affe09ed0603a6d3b7ec61c979d0b3cfe130b55bf55c0fb` |
| 构建 `0.1.0-2`（夹具） | 成功；包 SHA-256 `fd21ebbe476fb7f7d6e9e046e66c0b0f68bb8dbfd968e84160c470cebd58cf14` |
| 包内文件 | `usr/bin/mote-terminal-preview`、`usr/share/mote/terminal/{common/colors.sh,bash/mote-bash-prompt.bash}`、许可文件；无 `/etc/skel`、无 home 路径 |
| 安装 `0.1.0-1` | `pacman -U` 成功，`pacman -Q` 为 `mote-bash-config 0.1.0-1` |
| 安装后预览 | `NO_COLOR=1 mote-terminal-preview --plain --snippet` 输出正常，只读不写文件 |
| 升级到 `0.1.0-2` | `pacman -U` 成功，`pacman -Q` 更新；提示符脚本 `bash -n` 通过，预览可执行 |
| 卸载/移除 | `pacman -R` 后 `/usr/bin/mote-terminal-preview` 与 `/usr/share/mote/terminal` 不存在 |
| 重装 `0.1.0-2` | 成功，`pacman -Q` 显示 `0.1.0-2` |
| 再次卸载 | 成功，文件清理干净；测试包已在构建机移除 |

## 限制与 NOT_RUN

- **未发布**：`[mote]` 仓库/签名发布与客户端从仓库升级未执行；包不在 `mote-desktop` meta、`target-packages.x86_64` 或 ISO 默认闭包内，旧安装不会被强装。
- 真实多账号/普通用户登录态下的启用/退出（用户接入事务）、Zsh/Fish/Starship、T06 登录 Shell 变更与 T08 Foot 迁移仍为后续批次。
- 包级 `MOTE_SIGN_KEY` 签名、仓库索引、ISO 集成与正式发布门禁仍为 **NOT_RUN**；本记录仅证明配方可构包及本机 pacman 安装/升级/卸载/重装路径。
