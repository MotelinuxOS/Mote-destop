> **后续更新**：已加入 `mote-fish-config` 并把 `colors.fish` 归入 `mote-terminal`（0.1.0-2）；四包验证见 [terminal-fish-package-arch-2026-12-19](../terminal-fish-package-arch-2026-12-19/README.md)。

# 终端三包 Arch 构包与生命周期（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的 P1 分包试验验证（未签名本地开发包，未发布）；不改变默认 meta/target/ISO 或用户 home/login。

## 分包与唯一所有权

| 包 | 版本 | 依赖 | 安装文件 |
| --- | --- | --- | --- |
| `mote-terminal` | 0.1.0-1 | `bash` | `/usr/bin/mote-terminal-preview`、`/usr/share/mote/terminal/common/colors.sh`、许可 |
| `mote-bash-config` | 0.1.0-2 | `mote-terminal`、`bash` | `/usr/share/mote/terminal/bash/mote-bash-prompt.bash`、许可 |
| `mote-zsh-config` | 0.1.0-1 | `mote-terminal`、`zsh` | `/usr/share/mote/terminal/zsh/mote-zsh-prompt.zsh`、许可 |

三包文件互斥；公共调色板/预览只由 `mote-terminal` 安装。均不在 `mote-desktop` meta、`target-packages.x86_64` 或 ISO 默认闭包；不写 home、不改登录 Shell。

## 验证环境与命令

- 一次性 Arch 构建机（`makepkg`、`pacman`、`bash 5.3.20-1`、`zsh 5.9.2`）；将仓库 `terminal/{common,bash,zsh,mote-terminal-preview}`、三个 `packages/mote-*-config` 配方、`scripts/build-packages.sh` 复制到临时目录。
- 构建：
  ```sh
  MOTE_ONLY_PACKAGES="mote-terminal mote-bash-config mote-zsh-config" \
    bash scripts/build-packages.sh
  ```
- 结果：
  - `mote-terminal-0.1.0-1-any` SHA-256 `bf8be43deda2f0db8fa113e5c82a2fbcfb20ad0926d3b9f8a384a06a98073936`
  - `mote-bash-config-0.1.0-2-any` SHA-256 `6d643198b19f5833b1894d45b58d206ec4a05b8a413f9e7c3e6b979202efafc1`
  - `mote-zsh-config-0.1.0-1-any` SHA-256 `c5225201afbd14a929082df8ed01b577f8d30171b801c3857aa4f97db31a59ac`
- `pacman -U` 三包同时安装成功（依赖由本地包集合满足）；`pacman -Q` 显示 `mote-terminal 0.1.0-1`、`mote-bash-config 0.1.0-2`、`mote-zsh-config 0.1.0-1`。
- 安装后：`mote-terminal-preview --shell zsh --plain --snippet` 输出包含 `/usr/share/mote/terminal/zsh/mote-zsh-prompt.zsh`；`bash -n` 与 `zsh -n` 均通过。
- 已安装入口 source 检查（清除非本地 `SSH_*`/Starship 环境模拟本地交互）：`source /usr/share/mote/terminal/bash/mote-bash-prompt.bash` 安装 `__mote_terminal_prompt_command`；`source /usr/share/mote/terminal/zsh/mote-zsh-prompt.zsh` 安装 `__mote_zsh_precmd`。远程 SSH 环境下默认为退让（不安装），与设计一致。
- `pacman -R mote-zsh-config mote-bash-config mote-terminal` 后 `/usr/bin/mote-terminal-preview` 与 `/usr/share/mote/terminal` 清理干净；测试包已移除。

## 限制与 NOT_RUN

- 未签名、未进入 `[mote]` 仓库、未发布、未接入 ISO 或默认 meta；真实用户接入事务与启用/退出、Fish/Starship/补全、T06 登录 Shell、T07 J1900/Wayland 参考机性能、T08 Foot 迁移均 **NOT_RUN**。
- 本记录不替代发布候选/签名仓库验收；`mote-terminal-preview` 的 Bash/Zsh 预览仅为只读提示。
