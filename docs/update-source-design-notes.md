# 更新源与自更新（提前考虑，未定案）

状态：notes · 2026-12-18。**不是**对 build-and-release.md 的改动：那里已定「系统更新只走 Arch 官方仓库 + 原生 pacman -Syu，不自建镜像站/独立系统更新渠道」。这里只记 Mote 自研 CPUI 组件将来若做自更新时可以借鉴的本地资料。

## 本地参考 1：xmake 的多 URL 更新（/opt/homebrew/Cellar/xmake/3.1.3/share/xmake/actions/update/main.lua）

- `mainurls` 是一个候选列表：GitHub release 直链 + `fastly.jsdelivr.net/gh/xmake-mirror/xmake-releases@...` + `gitlab.com/xmake-mirror/...`（Windows 版另有 zip 变体）。
- 下前有 `fasturl.add(mainurls)`；按本地 fasturl 测速结果 re-sort（快者先）。
- `download_task` 逐个 `for idx,url in ipairs(mainurls)` 尝试，`ok` 就 `break`，全失败才 `raise("download failed!")`。同一模式在包仓库 `set_urls(...)` 的 xmake-mirror github/gitlab 双源也能看到。
- 可借鉴：**有序候选 URL 列表 + 健康/测速排序 + 第一个成功的赢**。

## 本地参考 2：wmlUpdate（~/Projects/wmlUpdate，Go SDK，Apache-2.0）

- 两个调用：`updater.Check(ctx)` → `updater.Apply(ctx, update, ApplyOptions{})`；No daemon / no framework / no global registration / host app 控制 UI。
- 源类型：`github`、`static` 自托管 manifest、`chain`（有序 fallback）、`newest` 并发、`mirrors` 健康评分池。
- 字段：`manifest_urls`（同 manifest 的有序镜像）、`asset_mirrors`（URL 模板：{url},{owner},{repo},{tag},{version},{asset},{os},{arch}）、`security.public_key_file`（自托管要 `.sig`，Ed25519，缺失/无效 fatal）。
- 下载 fallback 顺序：资产原 URL → asset_mirrors → 其它 manifest_urls → 其它 chain source；**每个 fallback 都必须匹配最初检查的 SHA-256**（镜像只给可用性，不能换版本/字节）；不向不同 host 转发认证头。
- `docs/adapters.md` 的 package manager 分类里 `self`（default）= 原生 WML 路径；package manager adapters 不自动接管。
- 自更新：docs/github-releases.md「Updating WML Update itself」、docs/integration.md 的 deferred apply/self-replacement（可替换正在运行的 updater 二进制）。无后台调度；由宿主显式 Check。

## 对 Mote 的启示（先记着，不动现状）

- 系统包不动：Arch 官方源/pacman 是唯一系统更新路径（#build-and-release）。
- 将来 Mote 自研 CPUI 小组件若来自更新：可用 wmlUpdate 样式——本地 `updater.json`、显式 Check/Apply、GitHub Releases 主源 + `asset_mirrors`（jsdelivr/ghproxy 等）作 fallback；强校验 SHA-256 / 签名，镜像不敢改内容；有 xmake 的测速排序作加分。
- 不要常驻 daemon、不要定时器轮询；只在显式点击或启动时 one-shot。
- 我们的组件是 Rust：可以先包 wmlUpdate 的 release CLI/sidecar，或按同 schema 小实现；统一字段命名与 manifest 格式，不重新发明。

## 2026-12-18 补充：yxxbc/wmlUpdate v1.4.0 核对

- 来源：GitHub `yxxbc/wmlUpdate`（Go SDK + CLI + sidecar，Apache-2.0）。
- `docs/package-managers.md`：`install.update_policy` 支持 `self` / `managed` / `auto` / `disabled`；`pacman`、`yay`、`paru`、Pamac（ALPM 包）用 `/usr/bin/pacman -Qo` 判定归属并报告为 `pacman`。
- `docs/adapters.md`：WUAP v1 是可选本地适配器（绝对路径 argv、无 shell、NDJSON），按单目标 `discover → plan → apply`，选择适配器后失败也不回退到 WML 覆盖文件；v1 明确不做自动全系统/批量升级、不隐式刷新索引、不自行提权。
- 落地边界与软件商店/仓库/AUR 规则见 [ADR 0004](decisions/0004-update-ownership-and-wml-update.md)：系统更新仍只走 `pacman -Syu`；pacman 管理的组件只允许 `managed` 检测/提示，不用 WUAP 做整机升级。
