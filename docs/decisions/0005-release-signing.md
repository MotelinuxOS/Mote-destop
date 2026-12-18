# ADR 0005 · 离线清单签名与密钥管理

- 状态：已采纳（2026-12-18），配合 [ADR 0003](0003-offline-install.md)
- 范围：离线系统镜像清单签名、开发构建与发布构建隔离、密钥保管/轮换/撤回

## 1. 要解决的问题

离线安装源由 `root.squashfs`、`manifest.json`、`manifest.json.sig` 和公钥 `offline-keyring.gpg` 组成。如果攻击者替换介质内容（或镜像损坏），安装器必须能拒绝写入。

信任链：
1. 离线安装介质携带**公钥** `/usr/share/mote/offline-keyring.gpg`（随 ISO 发布，公开信息）；
2. 构建时用**私钥**对 `manifest.json` 做 GPG 分离签名，得到 `manifest.json.sig`；
3. 安装器用公钥 `gpgv` 验签，并核对 `manifest.json` 里的 `image_sha256`、`image_size`、格式版本、架构、版本与安装方案中的 `SourceBinding` 一致，再核对实际 `root.squashfs` 的大小与 SHA-256；
4. 全部通过、目标盘重新探测一致后，才允许授权写入；任一失败零写入。

私钥泄露 = 攻击者可伪造"合法"离线镜像；因此私钥绝不进入仓库、镜像、日志或普通 PR。

## 2. 开发构建（测试/CI）

- 使用 `MOTE_UNSIGNED_DEV=1` 时，构建脚本在临时 `GNUPGHOME` 中生成一次性的开发密钥（`Mote Dev Offline Source <dev@mote.invalid>`），签名 manifest，并把测试公钥打进该 ISO；
- ISO 同时携带 `DEV_UNSIGNED` 标记；发布流程与 `verify-iso` 必须拒绝带该标记的产物进入公开渠道；
- 开发密钥每次构建重新生成，用完随临时目录销毁，不复用、不保存。

## 3. 发布签名（正式发布前）

- 算法：GPG（推荐 `ed25519` 签名密钥，带离线备份；或 3072-bit RSA）；密钥 ID/指纹记录在 `docs/releases/` 与官网下载页；
- 生成与保管：在**离线或专用可信设备**生成，私钥立即导入维护者的密码管理器/硬件密钥（如 1Password / YubiKey / age 加密备份），并至少保留一份离线加密备份；不在聊天、仓库、普通云盘明文保存；
- 进 CI 的方式：GitHub 仓库配置受保护 Environment `release`（要求人工批准、仅 tag 可进入），把私钥作为该 Environment 的 secret 注入仅发布 job；PR 与普通分支 job 永远拿不到 secret；
- 构建命令：`MOTE_SIGN_KEY=<key-id> scripts/build-iso.sh`（`MOTE_UNSIGNED_DEV` 必须为 0）。脚本检测到缺少签名或 `DEV_UNSIGNED` 即失败；
- 发布产物：ISO、`*.iso.sha256`、包清单；下载页同时公布 SHA-256 与签名指纹，并提供独立核对方式（多渠道）。

## 4. 轮换、撤回与应急

- 每个 ISO 内嵌当时有效的公钥环；公钥/指纹随发布记录归档；
- 新密钥发布时，新公钥随新 ISO 分发，旧公钥保留直到旧 ISO 停止支持；密钥 ID 在发布说明中标注；
- 私钥疑似泄露：立即停止使用该密钥发布，公告指纹与受影响版本，使用新密钥重建候选并重新验证；已分发 ISO 通过官网下载入口撤回/替换说明，不静默覆盖同一版本号；
- 安装器只信任 ISO 内的公钥环（它自身在 ISO 交付链内）；对更高保证需求，后续可把公钥指纹硬编码进安装器二进制或通过独立渠道公布指纹供人工核对。

## 5. 本机/维护者操作摘要

```bash
# 生成发布签名密钥（维护者离线设备上执行，密钥进密码管理器）
gpg --quick-generate-key "Mote Linux Release <release@motelinux.org>" ed25519 sign 5y

# 发布构建
MOTE_SIGN_KEY="<key-id>" SOURCE_DATE_EPOCH=<epoch> scripts/build-iso.sh

# 核验（任意机器，导入公钥后）
gpgv --keyring offline-keyring.gpg manifest.json.sig manifest.json
sha256sum -c mote-<version>-x86_64.iso.sha256
```

未提供发布密钥前：只能产出并测试 `DEV_UNSIGNED` 的开发镜像，不对外发布。
