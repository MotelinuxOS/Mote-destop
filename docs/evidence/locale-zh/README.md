# 中文区域设置与用户目录修复证据

状态：2026-12-18 · Arch VM（labwc 0.20.3-2、foot 1.28.0-2、fcitx5 5.1.25-1、xdg-user-dirs 0.20-1、noto-fonts-cjk 20240730-1）实测。截图来自一次性 VM 的 headless labwc + foot + grim，不是完整 ISO/GUI 安装验收，也不作为性能数据。

> 2026-12-19 Phase 2 说明：当前包不再把默认配置双写到 `/etc/skel`。fcitx5 模板只安装到 `/usr/share/mote/config/fcitx5/profile`，由 `mote-session-startup` 在首次 Mote 会话补齐用户 profile；下文“从 `/etc/skel` 获得 profile”的记录属于当时的实现与 VM 证据。

## 复现的问题

修复前在 VM 内确认了三处缺失：

1. **会话没有导出系统 locale**：`/etc/locale.conf` 为 `LANG=zh_CN.UTF-8`，但用 `env -i HOME=... /usr/bin/mote-session` 启动后，子进程（stub `labwc`）环境里没有任何 `LANG` / `LC_*`。于是中文 UI、`xdg-user-dirs-update` 和由会话启动的程序都按 `C`/英文运行。
2. **用户目录没有初始化**：`useradd -m` 后没有写入 `user-dirs.dirs`，`mote-session-startup` 也不初始化；缺少 `LANG` 时 `xdg-user-dirs-update` 生成全英文目录并把 `user-dirs.locale` 写成 `C`：
   - `Desktop Documents Downloads Music Pictures Projects Public Templates Videos`
   - `user-dirs.locale=C`
3. **fcitx5 默认没有拼音配置**：清空 `~/.config/fcitx5` 后启动 `fcitx5 -d`，不会得到可用拼音 profile；只有 `keyboard-us`（或短暂生成后被改写为仅 keyboard-us），输入法没有中文候选项。

## 修复

- `packages/mote-session/mote-session`：启动 labwc 前解析 `/etc/locale.conf` 的 `LANG`/`LANGUAGE`/`LC_*` 并导出，保证会话、终端、GTK/Qt 应用与 `xdg-user-dirs` 都拿到系统 locale。
- `packages/mote-session/mote-session-startup`：把 `LANG`/`LANGUAGE`/`LC_*` 导入 systemd user manager 与 D-Bus 激活环境；运行 `mote-userdirs init --quiet`；启动 fcitx5 前补齐 profile（缺失时创建；中文 locale 下若发现只有默认 `keyboard-us` 的自动生成 profile，先保留 `profile.before-mote` 再写入拼音 profile，已有自定义 profile 不覆盖）。
- `packages/mote-session/fcitx5-profile`：模板安装到 `/usr/share/mote/config/fcitx5/profile`（Phase 2 前还复制到 `/etc/skel/.config/fcitx5/profile`），包含 `keyboard-us` + `pinyin`，`DefaultIM=pinyin`。
- `packages/mote-session/mote-userdirs`：按 locale 初始化/查询/迁移/回滚 XDG 用户目录：
  - `init` 仅在 `user-dirs.dirs` 缺失时按当前 locale 创建目录与配置；已有目录树永不自动改名。
  - `migrate --to zh_CN.UTF-8|en_US.UTF-8` 必须先通过无冲突检查；`--dry-run` 只出计划；移动前备份配置，保留旧路径为兼容软链接（可 `--no-symlink`）；移除目标为空目录或处理空旧目录；迁移过程失败自动逆转已完成动作。
  - `rollback` 先移除兼容软链接再把目录移回，恢复原 `user-dirs.dirs`/`user-dirs.locale`；遇到冲突拒绝执行。
- `components/mote-installer/src/exec.rs`：`locale-gen` 之后以目标用户身份、带上目标 `LANG`/`LC_ALL` 执行 `mote-userdirs init --quiet`（旧镜像缺少该命令时回退 `xdg-user-dirs-update --force`），保证全新中文安装从第一次登录前就有中文目录。

## 两种场景截图

### 1. 全新安装选择简体中文

![全新中文安装](01-fresh-zh.png)

- 新建用户 `zhfresh`（`useradd -m`，从 `/etc/skel` 获得 fcitx5 profile），以 `LANG=zh_CN.UTF-8` 执行 `mote-userdirs init --quiet`，在独立 headless labwc/foot 会话中截图。
- 可见：`LANG=zh_CN.UTF-8`、`xdg-user-dir` 返回 `~/下载`/`~/桌面`/`~/文档`、`ls ~` 为中文目录、fcitx5 profile `DefaultIM=pinyin` + `pinyin` 项、`fcitx5` 运行。
- 修复前 `mote-session` 子环境无 `LANG`；现在同一验证能读到 `LANG=zh_CN.UTF-8`。

### 2. 已有英文目录后切换中文

![英文目录迁移到中文](02-en-to-zh-migrate.png)

- 新建用户 `enuser`，先以 `en_US.UTF-8` 初始化英文目录，写入 `Downloads/important.txt` 与 `Documents/report.txt`；随后系统 locale 切到 `zh_CN.UTF-8`。
- `mote-userdirs init --quiet` 保留英文路径，不自动产生第二套中文目录。
- `mote-userdirs migrate --to zh_CN.UTF-8 --dry-run` 展示移动计划；确认后迁移把目录移到 `下载`/`文档` 等，旧 `Downloads`/`Documents` 变为兼容软链接，两个路径都能读到 `important data`；状态目录保存备份和 manifest。
- 之后可用 `mote-userdirs rollback` 还原；测试已验证目录与配置回滚。截图展示迁移后状态。

## 执行过的检查

```text
bash tests/desktop/session-scripts        # 通过：含 mote-userdirs init/dry-run/migrate/conflict/rollback、session/startup/fcitx 静态检查
bash tests/installer/static.sh            # 通过：含 seed_user_dirs、locale 加载、pinyin profile 检查
cd components/mote-installer && cargo test --locked  # 通过：51 passed (+ 8 UI tests), 0 failed, 1 ignored
```

VM 现场额外验证：`mote-session` 子环境出现 `LANG=zh_CN.UTF-8`；`/etc/skel` fcitx5 profile 随 `useradd -m` 复制；`mote-session-startup` 对缺失/旧默认 profile 补齐拼音并保留 `profile.before-mote`；真实 `xdg-user-dirs-update` 下 `mote-userdirs init/migrate/rollback` 通过（迁移后目录权限 755，文件内容保留）。

## 维护标记：永久修复 vs 兼容补丁

本次改动不是单一“上游 bug 补丁”。其中大部分是 Mote 自己的会话/安装契约缺失，属于永久修复；涉及旧镜像或上游默认格式的三处打了 `MOTE-COMPAT` 标记，后续升级时需复核：

| 内容 | 性质 | 标记 / 复核条件 |
| --- | --- | --- |
| `mote-session` 加载 `/etc/locale.conf` 并导出 `LANG/LC_*`；`mote-session-startup` 导入 systemd/D-Bus | Mote 会话契约，永久修复 | 无兼容条件；若未来 PAM/greetd 稳定提供 locale，也保留显式加载作为会话边界 |
| 安装器在 `locale-gen` 后调用 `mote-userdirs init --quiet`；启动时从 `/usr/share/mote/config/fcitx5/profile` 补种拼音 profile | Mote 安装/桌面基线，永久修复 | 正常新装由 `mote-session-startup` 补齐（Phase 2 起不再双写 `/etc/skel`） |
| 安装器缺少 `/usr/bin/mote-userdirs` 时回退 `xdg-user-dirs-update --force` | 旧离线镜像兼容补丁 | `MOTE-COMPAT(old-offline-image)`，位于 `components/mote-installer/src/exec.rs`；下一次重建 ISO/离线根镜像包含 `mote-userdirs` 后删除 |
| 中文 locale 下把仅含自动生成 `keyboard-us` 的 fcitx5 profile 替换为拼音 profile（先备份 `profile.before-mote`） | 上游默认 profile 格式相关的启发式 | `MOTE-COMPAT(fcitx5-default-profile)`，位于 `packages/mote-session/mote-session-startup`；fcitx5 升级后检查自动生成 profile 是否仍只有 `DefaultIM=keyboard-us` + 单输入法；若上游默认已带拼音，删除该分支 |
| `mote-userdirs` 内置中文/英文目录名回退表 | `xdg-user-dirs-update`/locale 不可用时的离线兜底 | `MOTE-COMPAT(xdg-user-dirs-translations)`，位于 `packages/mote-session/mote-userdirs`；常规路径使用上游翻译生成，升级 `xdg-user-dirs` 后核对新增/改名目录 |

复核这些标记的方法：

```bash
grep -R 'MOTE-COMPAT' components packages docs
```

`tests/desktop/session-scripts` / `tests/installer/static.sh` 已覆盖上述永久契约与兼容分支的当前行为；标记表示“升级后需要复核”，不是待验证的未完成功能。

## 未覆盖

- 未重建 ISO 走完整 GUI 安装器逐页安装；安装器调用 `seed_user_dirs` 与系统包中 `/usr/bin/mote-userdirs` 的行为以 Rust 测试、静态检查和 VM 内 `runuser` 等价命令验证。下一次构建 ISO 后应把 `installed-system-check.sh` 补到中文安装镜像上复测。
- 已有用户的自定义 fcitx5 profile（含其它输入法）不会被自动改写；只有缺失 profile 或仅含自动生成默认 `keyboard-us` 且当前为中文 locale 时才写入 Mote 拼音 profile，并保留 `.before-mote` 备份。已有自定义但缺拼音的用户仍需在 `fcitx5-configtool` 手动添加。
- 未对真实物理多屏/输入法候选框做像素对比；截图只证明配置、目录、运行状态可见。
