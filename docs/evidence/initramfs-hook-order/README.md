# initramfs hook 顺序实测记录（局部开发测量）

日期：2026-12-19。对应 `docs/system/upgrade-config-records.md` 的 MOTE-CFG-002；不是 U5 放行或 V06 优化结论。

## 环境与条件

- 真实 Arch 构建环境（一次性 QEMU 测试机）：内核 `7.3.9-arch1-1`，`mkinitcpio 42.2`，root 下运行；同机同内核同模块集。
- 对照组 A（旧顺序，hooks 在 `autodetect` 前）：`HOOKS=(base systemd microcode [plymouth] autodetect modconf kms keyboard sd-vconsole block filesystems fsck)`
- 对照组 B（Arch 默认顺序，hooks 在 `autodetect` 后）：`HOOKS=(base systemd autodetect microcode [plymouth] modconf kms keyboard sd-vconsole block filesystems fsck)`
- 无 plymouth 组使用现有系统配置；含 plymouth 组临时安装 Arch `plymouth` 包（hook 路径 `/usr/lib/initcpio/install/plymouth` 已确认）。
- 每组一次运行，命令形式：

```sh
sudo mkinitcpio -n --nopost -c <conf> -g <output.img>
stat -c %s <output.img>
```

## 结果

| 条件 | 旧顺序 bytes | 新顺序 bytes | 差值（新 - 旧） | 样本 |
| --- | ---: | ---: | ---: | ---: |
| 无 plymouth | 14,889,675 | 14,889,666 | -9 | 各 1 |
| 含 plymouth | 18,450,936 | 18,450,931 | -5 | 各 1 |

## 结论与限制

- 该主机与条件下两顺序生成的 initramfs 体积差小于 10 字节，未观察到有意义的体积变化；采用 Arch 默认顺序的理由是遵循 `autodetect` 的模块筛选流程，而不是声称低配收益。
- 这只是一次局部开发测量，不等于低配目标机、不同硬件/内核/initramfs 压缩配置下的性能结论；低配实机与一次性 VM 的启动/镜像大小验证仍为 **NOT_RUN**。
- 不把本记录当作 U5 V06 资源优化验收；如需宣称性能收益，应按 U5/light-runtime 固定条件、重复采样并保留原始输出。
