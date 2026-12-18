# CPUI 迁移验收证据索引

计划与行为清单：`../cpui-frontend-parity-checklist.md`（A–E、§0–10）。
启动时间：2026-12-18 13:00 (UTC+08)。当前阶段：**M0**。

| 任务 | 状态 | 证据文件 | 摘要 |
|---|---|---|---|
| M0.1 环境 | 完成，待复核 | [M0/M0.1-environment.md](M0/M0.1-environment.md) | CPUI 锁定 `ac063fe…`（Apache-2.0, 0.4.0, rustc 1.93.1, Linux Wayland 已验证）；GPUI 预构建 0.5.1 路径/哈希；原测只有口述无记录 |
| M0.2 基线 | 初测，待复测/待确认 | [M0/M0.2-baseline.md](M0/M0.2-baseline.md) | n=3：GPUI map 1269 ms / 140.0 MiB PSS；CPUI list map 76.6 ms / 11.9 MiB；60s 空闲 0.02s vs 0.0s；预算表草稿与缺项 |
| M0.3 行为样本 | 完成，待复核 | [M0/M0.3-behavior-samples.md](M0/M0.3-behavior-samples.md) | 7 case：空目录/普通/无权限/首屏外选中/快速A→B→C/异步changed/旧listing，全 PASS |

原始数据：`M0/raw/`（JSON，含每 run 的取样序列）。复现脚本：`M0/repro/`（m0_behavior_samples.py, assert_m0_samples.py, m0_bench.py, m0_idle.py, m0_gpui_visible.py）。

**阶段出口状态（M0）**：CPUI 来源已锁定（未锁定前不动 M1，满足）。能复建对照：是（脚本 + 原始 JSON）。能复跑样本：是（脚本 + 断言 PASS）。D 预算表：草稿已填（见 M0.2 文件），**待维护者确认**。缺项：n 只有 3、未冷缓存、未测正确内容/首键/滚动/媒体 → 见 M0.2「缺项」。
- 未改动生产代码；未切默认前端（GPUI 仍默认）。未进入 M1。
- 下一步（等确认）：维护者确认 D 阈值 + 批准开始 M1（M1 只关 §1–4、§5 List、§10，M1.1 独立窗口不得动默认构建）。

| M1 第一阶段 | 初步完成，待复核 | [M1/M1-report.md](M1/M1-report.md) | flea-cpui 只读浏览：selftest 6/6；map 1269→67ms，PSS 140→22.7MiB |

| M2.1（简版） | 完成（待复核） | [M2/M2.1-progress.md](M2/M2.1-progress.md) | 路径栏/历史/排序/多选/侧栏/标签页/过滤/搜索/非UTF8；selftest 15/15 |

| M2.2（多代理集成） | 基本完成（待复核） | [M2/M2.2-progress.md](M2/M2.2-progress.md) | 图标/主题/品牌 + keymap 四预设(12 tests) + i18n(6) + 3 个 aria_label + ui-state 往返 61/61 |

| M2.2 keymap 生成 | 完成（待复核） | [M2/M2.2-keymap-generator.md](M2/M2.2-keymap-generator.md) | tools/gen_keymap.py + build.rs 自动再生 + .github/workflows/cpui.yml --check CI |

| M2.3（进行中） | 进行中 | [M2/M2.3-progress.md](M2/M2.3-progress.md) | ViewMode+Grid；Columns 三列并排(父|当前|子 peek)；PaneState+Dual 最小版 |

| M2 出口复盘 | 未通过 | [M2/M2-exit-review.md](M2/M2-exit-review.md) | 同套导航脚本/逐项差异/复测 D 未做；不进 M3 |
