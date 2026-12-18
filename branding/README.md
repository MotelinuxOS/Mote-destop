# Mote Linux · C 方案

透明六边形镂空 M，薄荷青 #70D6BC。主标、白色、symbolic 三版 SVG 放在 icons/。不需要守护进程。Fastfetch 主线使用纯 ASCII 字符画（ascii.txt）；Unicode 块字符版本仅作显式玩具备选。

## 直接预览

在当前 Mac 的任意目录执行，不改变系统身份或个人配置：

```sh
~/Mote-team/mote-desktop/branding/mote-fetch
~/Mote-team/mote-desktop/branding/mote-fetch ascii
~/Mote-team/mote-desktop/branding/mote-fetch logo
~/Mote-team/mote-desktop/branding/mote-fetch small
```

## 构建和验证

以下从 mote-desktop/ 执行。源码检查需要 Bash、shasum、file、rsvg-convert、fastfetch。修改源文件后用 scripts/build-branding --checksums 生成新摘要，人工审核后替换 PKGBUILD 中的 sha256sums 并递增版本。构建脚本只复制声明的本地品牌资源到临时目录，不从网络下载品牌文件。

```sh
tests/branding
# 以下仅在一次性 Arch 环境，预装 base-devel、librsvg、hicolor-icon-theme、fastfetch。
# 普通用户构建；使用干净的 dist 目录。
scripts/build-branding
sudo pacman -U dist/mote-branding-*.pkg.tar.zst
tests/branding-arch
```

发布前另行签名和验证。安装已有同名配置发生冲突时先核对文件归属并人工合并，禁止强制覆盖。系统默认 /etc/fastfetch/config.jsonc 使用 ASCII 字符画与完整信息配置，用户配置优先；mote-fetch 显式选择 Mote 配置与变体。不要替换 fastfetch 可执行文件、添加 alias 或在每次开终端时自动启动。

## 发行版接入合同

- ISO 构建阶段将本地签名包放入构建用仓库。Live 和目标系统都显式选择 mote-branding 与 fastfetch；不能只复制 Live 临时文件。无需托管 Arch 镜像。
- 桌面图标名 mote-logo、mote-logo-symbolic、mote-logo-white。安装器使用 /usr/share/icons/hicolor/scalable/apps/mote-logo.svg，深色背景可选白版。无 SVG 支持时用 hicolor 下 16、24、32、48、64、128、256、512 像素 PNG。安装器未接入前不宣称已展示。
- /usr/share/mote/os-release 是候选身份文件，不是生效位置。品牌包不接管 /usr/lib/os-release 或 /etc/os-release。Live 通过 airootfs/etc/os-release 相对链接、目标系统由安装器在 pacstrap 后分别核实两处的包归属与符号链接；只有 /etc/os-release 无包归属且无现有本地配置（或仅为默认 ../usr/lib/os-release 链接）时，才在相应根中创建指向 ../usr/share/mote/os-release 的相对链接。遇到冲突停止，不沿链接写入。移除品牌包前先恢复原链接状态。
- 上线验收：在 Live、安装后首次启动、完整升级后分别运行 tests/branding-arch，核对 /etc/os-release 中 ID=mote、ID_LIKE=arch、LOGO=mote-logo，检查 fastfetch 的 OS 行与实际桌面、安装器截图。普通 Arch 仅安装品牌包仍应报告 Arch。上游 Fastfetch 内置识别另行申请。
