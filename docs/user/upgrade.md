# 系统升级

适用版本：0.1.0-preview.1 草案（2026-12-19）。

## 正常升级命令

使用 Arch 原生完整升级：

```sh
sudo pacman -Syu
```

- 不要使用 `-Sy` 只同步数据库后安装单个包，也不要用局部升级代替完整升级。
- 升级前保持足够磁盘空间并阅读 pacman 的软件包变更/冲突提示；需要重启内核、引导或图形会话的更新后及时重启。
- 日常镜像排序可随时预览或重选：`mote-system-config mirror select --dry-run` / `sudo mote-system-config mirror select`。

## `[mote]` 仓库与签名

- `[mote]` 配置位于 `/etc/pacman.conf` 的受管块（`# >>> Mote repository ...` 到 `# <<< Mote repository`）；不要删除或把它改成未签名源。
- 包升级后 systemd hook 会校验并修复该受管块；也可手动查看或修复：
  ```sh
  mote-system-config repo status
  sudo mote-system-config repo repair
  ```
- `mote-session` 等包升级会迁移已知旧配置模板/引导默认值，并保留用户自定义项与备份（如 `.mote-bak*`）。看到 `.pacnew` 时先对比合并，不要直接覆盖你的配置。

## 用户文件与可选组件

- 系统升级不覆盖用户 home、已有登录 Shell 选择、已卸载的可选组件或当前首选提供者。
- 不手动清空孤儿包；需要清理时逐项检查依赖与来源，软件中心会给出提示但默认不勾选任何清理项。
- 旧签名包在 `[mote]` 发布仓库中保留以便回退；已发布故障包通过更高版本修复，不依赖手工降级。

## 未验收与边界

- 跨多个预览版本直升、所有可选组件的卸载/重装组合与长期滚动兼容矩阵尚未全量验收。
- 升级前请备份重要数据；遇到引导/仓库配置损坏时使用[救援](rescue.md)流程。
