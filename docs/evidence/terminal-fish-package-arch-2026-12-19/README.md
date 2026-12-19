> **后续更新**：Starship 可选模板包已加入，五包验证见 [terminal-starship-arch-2026-12-19](../terminal-starship-arch-2026-12-19/README.md)。

# 终端四包 Arch 构包与 Fish 包验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的 P1 分包试验验证（未签名本地开发包，未发布）；不改变默认 meta/target/ISO 或用户 home/universal variables。

## 分包与唯一所有权

| 包 | 版本 | 依赖 | 安装文件 |
| --- | --- | --- | --- |
| `mote-terminal` | 0.1.0-2 | `bash` | `/usr/bin/mote-terminal-preview`、`/usr/share/mote/terminal/common/colors.{sh,fish}`、许可 |
| `mote-bash-config` | 0.1.0-2 | `mote-terminal`、`bash` | `/usr/share/mote/terminal/bash/mote-bash-prompt.bash`、许可 |
| `mote-zsh-config` | 0.1.0-1 | `mote-terminal`、`zsh` | `/usr/share/mote/terminal/zsh/mote-zsh-prompt.zsh`、许可 |
| `mote-fish-config` | 0.1.0-1 | `mote-terminal`、`fish` | `/usr/share/mote/terminal/fish/mote-fish-prompt.fish`、许可 |

四包文件互斥；公共调色板（Bash/Zsh + Fish）与预览只由 `mote-terminal` 安装。均不在 `mote-desktop` meta、`target-packages.x86_64` 或 ISO 默认闭包；不写 home、不改登录 Shell。

## 验证环境与结果

- 一次性 Arch 构建机（`makepkg`/`pacman`、`bash 5.3.20-1`、`zsh 5.9.2`、`fish 4.9.3`）；复制仓库 `terminal/{common,bash,zsh,fish,mote-terminal-preview}`、四个 `packages/mote-*-config` 配方与 `scripts/build-packages.sh` 到临时目录。
- 构建：`MOTE_ONLY_PACKAGES="mote-terminal mote-bash-config mote-zsh-config mote-fish-config" bash scripts/build-packages.sh`
  - `mote-terminal-0.1.0-2-any` SHA-256 `0cd86d31effeb6d2d3fc7d21f1c029255c7a18e943e19093b0dc9cdbe8a5a4b2`
  - `mote-bash-config-0.1.0-2-any` SHA-256 `7656a4032e88e742a9a052012cec3341121cab3a3829cfe44d3e1fe0eaf4c1de`
  - `mote-zsh-config-0.1.0-1-any` SHA-256 `f99ff15b4e74455ae66bc9602726fcb7d4f817ef89b11df607f7612c7c282a62`
  - `mote-fish-config-0.1.0-1-any` SHA-256 `4a5a894ebcb4b039d83fcddd368658311bf985973be976b8949b6873eea05f4d`
- `pacman -U` 四包同时安装成功，`pacman -Q` 显示对应版本；依赖由本地包集合满足。
- 安装后：`mote-terminal-preview --shell fish --plain --snippet` 输出包含 `/usr/share/mote/terminal/fish/mote-fish-prompt.fish`；`fish -n` 与 `zsh -n` 通过；清除远程 SSH/Starship 环境变量后 `source /usr/share/mote/terminal/fish/mote-fish-prompt.fish` 安装自定义 `fish_prompt` wrapper（`__mote_fish_prompt_main`）。
- `pacman -R mote-fish-config mote-zsh-config mote-bash-config mote-terminal` 后 `/usr/bin/mote-terminal-preview`、`/usr/share/mote/terminal` 清理干净；测试包已移除。

## 限制与 NOT_RUN

- 未签名、未进入 `[mote]` 仓库、未发布、未接入 ISO/默认 meta；用户接入事务/启用退出、Starship/补全、T06 登录 Shell、T07 J1900/Arch/Wayland 参考机性能、T08 Foot 迁移均 **NOT_RUN**。
- 本记录不替代发布候选验收；`mote-terminal-preview --shell fish` 仅为只读提示。
