# Thunar 4.20.11 资源占用初测（Arch VM，2026-12-19）

> 范围：一次性 Arch x86_64 QEMU TCG VM，无实体 GPU；用于确认 Thunar 的量级并记录方法，不是正式性能成绩。

## 环境与方法

- 宿主：macOS arm64 + QEMU TCG；VM 3 GiB RAM / 4 vCPU / 12 GiB ext4 根盘；运行内核 `7.3.8-arch1-1`
- 会话：headless `labwc 0.20.3-2`（`WLR_BACKENDS=headless`、`WLR_RENDERER=pixman`、1280×720）；独立 `XDG_CONFIG_HOME` / `XDG_CACHE_HOME` / `XDG_STATE_HOME` 与独立 Wayland socket
- 被测程序：`thunar 4.20.11 (Xfce 4.20)`（Arch `extra`，当前 Mote `target-packages.x86_64` 版本）；未安装可选 `tumbler` / `gvfs` / `thunar-volman`
- Fixture：`normal`（subdir、文本文件、中文名、空格名、符号链接）；`100k`（100,000 个空文件，ext4）
- 采样：每 50 ms 遍历 Thunar 进程树，读取 `/proc/<pid>/smaps_rollup` 的 `Pss` 与 `/proc/<pid>/stat` / `status`；包含 Thunar 派生的 `bwrap`、`glycin-svg`/`glycin-image-rs` 子进程，不包含系统/会话原有进程
- 口径：
  - `first_window`：从启动 `thunar --window <dir>` 到 `labwc -d` 出现 `[map] identifier=thunar` 的墙钟时间（轮询约 50 ms）
  - `settled`：进程树 CPU 连续 500 ms 不再增长
  - `cpu_to_settled`：进程树累计用户+系统 CPU 时间（Helper 包含）
  - 空闲：settled 后保持窗口不操作 10 s（normal）/ 60 s（100k），累计进程树 CPU 与自愿/非自愿上下文切换增量
- 环境限制：QEMU TCG 无 KVM/HVF，启动与加载时间明显慢于真机；Flea 上游在 Omarchy minipc 上测得 Thunar 100k settled 约 19.7 s、PSS 394.88 MiB，与本次 83.3 s / 353.07 MiB 时间不可直接对比；本次每场景 n=1，仅作占用观察，不是正式预算验收。

## 结果

| 场景 | first_window | settled | PSS 峰值 / 静置 | CPU 到 settled | 空闲 CPU / 切换 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `normal`（6 项） | 3,853 ms | 5,562 ms | 40.11 / 39.09 MiB | 2.55 s | 10 s：0.01 s；2 vol / 0 nonvol |
| `100k`（100,000 空文件） | 1,784 ms | 83,310 ms | 354.06 / 353.07 MiB | 91.63 s | 60 s：0.03 s；8 vol / 0 nonvol |

进程树 PSS 构成（静置）：

- `normal`：`thunar` 25.87 MiB + `glycin-svg` 7.27 MiB + `glycin-image-rs` 5.37 MiB + 4×`bwrap` 0.58 MiB ≈ 39.09 MiB
- `100k`：`thunar` 345.34 MiB + `glycin-svg` 7.38 MiB + 2×`bwrap` 0.35 MiB ≈ 353.07 MiB

原始输出：[normal.json](normal.json) · [100k.json](100k.json)

## 解读

- Thunar 自身（不含 glycin/bwrap 子进程）普通目录约 25.9 MiB，100k 目录约 345.3 MiB；进程树空闲 CPU 在 60 秒窗口内只有 0.03 s（接近零，无轮询尖峰）。
- 100k 目录的内存占用与 Flea 上游参考数据（Thunar 394.88 MiB）同量级；本次 VM 的绝对值和耗时不作真机结论。
- 与 Flea CPUI 只读原型的 M1 数字（normal 22.7 MiB PSS / map 67 ms）相比 Thunar 明显更重，但两者功能范围不同；该数据不改变“Thunar 为默认、Flea CPUI 暂不继续”的决策，仅补上 Mote 侧 Thunar 基线。
