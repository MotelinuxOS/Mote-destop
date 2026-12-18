# 授权边界：源码可见的 Mote 原创内容与第三方组件

状态：说明文档 · 2026-12-18。这不是新的许可证，也不修改任何既有许可；它只把当前仓库中已存在的许可边界写清楚，供发布、打包和外部分发时核对。

## 1. 一句话结论

- **Mote 原创部分**按 [MOTE-LICENSE.txt](../MOTE-LICENSE.txt) 发布：源码可见（source available），但**不是 OSI 认证的开源许可**，对商业预装、销售和有偿分发保留限制。
- **第三方组件**继续适用其自身许可（MIT、Apache-2.0、GPL、BSD、ISC 等），**不因被 Mote 集成而改成 Mote 许可**。
- **不能**把 Mote 许可的附加限制施加到 GPL 或其他不兼容许可覆盖的代码上；发布整个镜像或衍生作品前，必须按文件核对并保留所有上游声明、版权、NOTICE 与源码义务。

## 2. 当前文件级边界

| 内容 | 许可/状态 | 说明 |
| --- | --- | --- |
| Mote 原创的安装器、会话脚本/默认配置、设置、启动器、Shell、样式、Plymouth 主题、屏保、新的品牌资源与文档 | Mote 自研内容许可 1.0（`LicenseRef-Mote-1.0`，源码可见，限制商业分发） | 只覆盖权利人明确发布且有权授权的原创部分；具体以文件头和 `MOTE-LICENSE.txt` 为准 |
| 既有旧版资产（部分 0.1.0/0.2.0 设计与壁纸、`MIT-legacy.txt`） | MIT | 保留原 MIT 声明；`mote-branding`、`mote-session` 等包内如包含这些文件，包 `license` 同时列出 `MIT` 并安装 `MIT-legacy.txt` |
| Flea fork（`components/flea/`） | MIT（独立上游项目） | 自身 `LICENSE` 与 `THIRD-PARTY-LICENSES.txt` 为准；Mote 不把 Flea 或其依赖改成 Mote 许可；若把 Flea 打包发布，必须保留 MIT 与第三方声明 |
| CPUI（Rust 依赖，锁定上游 commit） | Apache-2.0（据 `docs/cpui-migration-evidence/M0/M0.1-environment.md` 核实记录） | 作为依赖被链接时，Apache-2.0 的版权、许可与 NOTICE 义务仍然适用；发布前核对上游 LICENSE/NOTICE |
| Rust crates（Cargo.lock 依赖） | 各自许可（MIT/Apache-2.0/BSD/ISC 等） | 以 `Cargo.lock` 与各 crate 元数据为准；二进制分发时按许可要求保留声明/通知；需生成并审阅第三方通知清单 |
| Arch 官方仓库包（labwc、ironbar、foot、pipewire 等） | 各上游/Arch 包自身许可 | 不在 Mote 源码树内重新授权；镜像/离线介质分发时按各自许可保留 `/usr/share/licenses` 等声明与源码获取方式 |
| 可选 GPL 组件（如 wl-longshot，当前仅评估） | GPL-3.0 | 只能作为**独立 GPL 包**评估/分发；不把 GPL 源码并入 Mote 许可模块；如分发二进制，必须满足 GPL 源码与通知义务 |

以上是**当前仓库文件**的核对结果；若某文件另有文件头、LICENSE 或上游声明，以该文件/上游为准。不能只根据目录名或包名猜许可。

## 3. 不允许的做法

1. 把整个发行版标成 MIT、GPL 或统一改成 Mote 许可；第三方部分必须保持原许可。
2. 在 GPL（或 AGPL/LGPL 等）代码上附加 Mote 许可的商业限制、额外授权条件或禁止条款；GPL 赋予接收者的权利不能被 Mote 许可削弱。
3. 把 GPL 源码复制、改写或链接进 Mote 许可覆盖的模块后仍宣称该模块只受 Mote 许可约束；此时必须按 GPL 处理相应部分并保证可分离。
4. 只安装 `MOTE-LICENSE.txt` 就宣称完成第三方合规；Mote 二进制包静态/动态链接的第三方 crate、CPUI、Flea 等都需要各自的声明/NOTICE。
5. 在未核对许可、版权归属、源码提供义务和 NOTICE 的情况下发布 ISO、软件仓库或二进制包。

## 4. 发布前核对清单（逐项留证）

- [ ] 逐个包核对 `PKGBUILD` 的 `license=`：Mote 原创加 `LicenseRef-Mote-1.0`；包含 MIT 旧资产时同时列 `MIT`；不把 Mote 许可加到上游包。
- [ ] 二进制包安装 `/usr/share/licenses/<pkgname>/`：至少包含适用的 `MOTE-LICENSE.txt`、`MIT-legacy.txt`、CPUI 的 Apache-2.0 LICENSE/NOTICE、以及 Rust/Flea 等第三方通知（当前多数 Mote 包尚未在 PKGBUILD 中安装第三方通知清单，发布前必须补齐）。
  - 生成工具：`scripts/collect-third-party-notices <output> <component-dir>...`（2026-12-18 新增，纯只读；需要已填充的 cargo 缓存或可联网解析 `Cargo.lock`）。它读取 `cargo metadata --locked`，收集 registry/git checkout 中的 `LICENSE*/COPYING*/NOTICE*`（git 依赖会包含 checkout 根的 LICENSE/NOTICE，例如 CPUI 的 Apache-2.0 与 NOTICE），输出包索引、SPDX、来源、去重后的许可全文，并标记没有随包许可文件的 crate 供人工复核（`mote-settings` 示例：333 个第三方包、148 份去重文本、44 个需人工复核）。尚未接入 `build-packages.sh`/PKGBUILD；发布前将输出作为 `THIRD-PARTY-NOTICES` 安装进包并审阅缺文件项。
- [ ] Flea 若进入发布物：保留 `LICENSE`、`THIRD-PARTY-LICENSES.txt` 与 MIT 声明。
- [ ] 离线 ISO/镜像中分发的 Arch 包：确认保留上游包内许可文件；不修改其元数据或声明。
- [ ] 可选 GPL 组件单独打包、单独列出源码获取方式；不与 Mote 许可代码混写。
- [ ] 发布说明中区分“源码可见的 Mote 原创部分”和“第三方开源组件”，不使用“整个发行版都是开源/都是 MIT”等笼统表述。
- [ ] 许可或依赖变化时重新核对，未完成核对不发布（与 [验收 R01](system/acceptance.md) 一致）。

## 5. 相关文件

- [MOTE-LICENSE.txt](../MOTE-LICENSE.txt)（Mote 原创内容许可 1.0）
- [AGENTS.md](../AGENTS.md)（项目约束中的许可提醒）
- [components/flea/LICENSE](../components/flea/LICENSE)、[THIRD-PARTY-LICENSES.txt](../components/flea/THIRD-PARTY-LICENSES.txt)
- [branding/MIT-legacy.txt](../branding/MIT-legacy.txt)
- [docs/system/acceptance.md](system/acceptance.md)（R01 发布许可核对）
