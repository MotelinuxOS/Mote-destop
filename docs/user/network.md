# 联网与镜像

适用版本：0.1.0-preview.1 草案（2026-12-19）。

## 有线网络

默认桌面镜像使用 systemd-networkd 管理有线接口；插入网线后通常自动获取地址：

```sh
networkctl status
ip -br addr
```

## 无线网络

无线接口由 `iwd` 提供工具；可在终端使用：

```sh
iwctl
# station list
# station <wlan0> scan
# station <wlan0> connect <SSID>
```

连接成功后可用 `ping` 或 `curl` 检查访问。图形环境不强制常驻网络管理器；会话启动脚本按现有服务状态启动网络组件。

## 软件源与镜像

- Arch 官方源使用 `/etc/pacman.d/mirrorlist`；可用 Mote 的镜像选择器重新排序候选镜像：
  ```sh
  mote-system-config mirror select --dry-run
  sudo mote-system-config mirror select
  ```
- `[mote]` 仓库由 `/etc/pacman.conf` 中的受管块提供，默认使用已验证的签名源；不要手工删除受管块或关闭 `SigLevel`。
- 远程安装/网络异常时查看 `journalctl -u systemd-networkd -b` 或 `networkctl status` 的接口状态。

## 未验收与边界

- 不同 Wi-Fi 固件、企业认证、VPN、代理与移动热点组合未全量验收。
- 不在安装阶段强制联网；网络故障不应阻止离线安装，但需要联网才能获得 Arch/Mote 后续更新。
