# M1 报告（flea-cpui 最小只读浏览）

日期：2026-12-18。状态：M1.1 完成，M1.2 通过（selftest 8/8），M1.3 的量化验证已补，M1.4 对测已跑（待维护者判定）。

## 交付

`components/flea/crates/flea-cpui/`（独立 `[workspace]`，不改 flea 默认构建/`--gui` 启动路径）
- `Cargo.toml`: `cpui = { git = ".../cpui", rev = "ac063fe8..." }` + serde_json
- `src/backend.rs`: 起 `flea --backend`（`FLEA_BIN`）子进程；读线程阻塞 read，每行 `Waker.wake()`；`list/window/quit` 请求。
- `src/main.rs`: CPUI App。`ui.list(count)` 虚拟列表（只画可见行）；路径栏/计数；空目录与错误文案；`j/k`、↑↓ 选择；Enter/l 进目录；Backspace/h 返回并 `select` 恢复选择；`changed` 重列；按 `listing` 编号丢弃过期 rows；窗口只在可见区漂出 350 条 held window 后才 `window` 请求。
- `--selftest`：无窗口回放，连着真 backend 跑 6 个 M0.3 场景。

## 构建（在 Mac 上，不在测试机编译）

- 本地 macOS：`cargo build --release`（22s），`cargo test --release` 6/6 单元测试。
- Linux 交叉：`rustup target add x86_64-unknown-linux-gnu --toolchain 1.100.0-aarch64-apple-darwin` + zig cc wrapper →
  `cargo build --release --target x86_64-unknown-linux-gnu`。产物 8.37MB。只把二进制拷到测试机 `~/flea-cpui-bin`。
- 测试机运行入口：`~/run-flea-cpui.sh [目录]`（X11 :0 起 nested labwc → WAYLAND_DISPLAY → FLEA_BIN → ~/flea-cpui-bin）。

## M1.2 回放（测试机真 backend）

`FLEA_BIN=.../flea ~/flea-cpui-bin --selftest` → 全部通过（后加 4b/4c 两条）：

```
ok 1 empty
ok 2 normal count=2
ok 3 denied
ok 4 select cursor=400 start=150
ok 4b bounded rows=350 count=500
ok 4c 100k count=100000 rows=350
ok 5 rapid
ok 6 changed count=3
SELFTEST 8/8
```

对应：空目录首屏无第二次往返（window_requests==0）、普通目录、无权限 error 不等 rows、首屏外选中（first=350 时 start=150）、快速 A→B→C 只落 C、changed 自动重列。另有 6 个 `cargo test` 单测试（initial_list_lands_once / scan_error... / rapid_a_b_c... / stale_listing_rows_are_dropped / select_restores_cursor... / changed_requests_relist...）。

## M1.4 与 M0 的 GPUI 基线对测（同机同 nested labwc 0.9.3，normal 夹具，n=3 中位）

| 指标 | GPUI flea 0.5.1（M0） | flea-cpui（M1） | 差 |
|---|---:|---:|---:|
| first [map] | 1269.1 ms（508.6–3562.9） | **67.3 ms**（61.1–67.5） | −1193 ms，约 19× |
| 全组峰值 PSS | 140.0 MiB | **22.7 MiB**（23229 kB） | −117 MiB，约 6× |
| CPU 到采样末 4s | 1.14 s | 0.12 s | −1.02 s |
| 100k fixture | (M0 gpui 100k: map 531.2, 141.4 MiB) | map 56.8 ms, 25.3 MiB, CPU 0.23 s | — |

- 截图证据：`M1/raw/fleacpui-normal-shot.png`（1024×768, 18734B, 1052 colors）。
- 一次 bug 修复：窗口请求的条件原先对短目录永远为真 → 4s 里 CPU 3.28s（忙循环）；改成 covered 判断后 0.12s。修后数据如上。
- 口径/缺项：n=3 无 p95、未冷缓存、未测「首次正确内容/首键到可见变化/滚动卡顿/媒体」；CPUI 只有只读浏览，GPUI 是全功能（比较只作量级）。等维护者判 M1.4 是否过。


## M1.3 验证补充（15:45）

- 虚拟化：100k 夹具 `count=100000`，`f.rows.len()==350`（只持 350 条 window 不是整表；`selftest 4c`）。100k bench 的 PSS 25.3 MiB 比 normal 22.7 MiB 只多 2.6 MiB，与“无整表分配”一致。
- 首屏工作量受窗口大小约束：list 带 `first=350`，成功后没有第二次往返（`window_requests==0`）；只有 top 漂出 held window 才发 `window(start,350)`。
- 快速切换不闪空：`go()` 只改 want_path/游标，不清 `count/rows`，新 listed+rows 落地才替换（旧画面保留，selftest 5 断言最后只剩 C）。
- 旧 listing 不串号：rows 带的 `listing` != 当前时丢弃（`stale_listing_rows_are_dropped` 单测）。
- 交互（人工/截图）：↑↓/j/k、Enter/l、Backspace/h、鼠标点击/双击/滚轮（CPUI list 自带滚动）；`fleacpui-normal-shot.png` 1024×768。
- 结论：M1.1–M1.4 数据齐，建议判 M1 通过（待维护者确认）→ 才进 M2.1（路径栏/历史/侧栏/标签页/排序/过滤/搜索/多选）。
