# 终端 CLI 静态补全与 Arch 验证（ADR 0012 P1 · 2026-12-19）

性质：一次性 Arch 构建机上的 P1 终端补全/可选包验证（未签名本地开发包，未发布）。

## 交付

- 新增 `terminal/completions/{bash,zsh,fish}/`：`mote-terminal-config` 与 `mote-terminal-preview` 的静态补全文件；
  - 仅枚举固定 action/option/shell 列表；不含文件系统扫描、网络请求、动态 source/外部调用；
  - 只由 `mote-terminal` 安装到标准 Bash/Zsh/Fish 补全目录；其他终端包不安装补全，每文件单一所有者。
- `mote-terminal` 升至 `0.1.0-4`；`terminal/tests/completions` 校验静态行为、Bash 补全函数推算结果、Zsh/Fish 语法（Shell 可用时）及单安装者约束。

## Arch 验证

- 一次性 Arch 构建机（`bash 5.3.20-1`、`zsh 5.9.2`、`fish 4.9.3`）复制 `terminal/`、五包配方与 `scripts/build-packages.sh`：
  - `bash terminal/tests/completions`、`bash-terminal`、`config-transaction` 通过；
  - `MOTE_ONLY_PACKAGES="mote-terminal" bash scripts/build-packages.sh` 构建 `mote-terminal-0.1.0-4-any`（SHA-256 `e433429152964c896cea9e08fcb54de8f042411c471bcff0c77f3db3d48e9fa9`）；
  - `pacman -U` 安装后 `/usr/bin/mote-terminal-config`、`/usr/bin/mote-terminal-preview` 与 Bash/Zsh/Fish 三个补全文件均存在；`pacman -R` 清理；测试包已移除。

## 未测 / NOT_RUN

- 未签名/未发布/未进 ISO/默认 meta；真实交互式补全体验与其他命令行（motectl 由 CLI 定义生成）补全尚未联合验收；T06/T07/T08 保持 **NOT_RUN**。
