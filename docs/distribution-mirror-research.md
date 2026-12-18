# 发行版镜像与更新机制调研

状态：调研记录 · 2026-12-18。用于评估 [ADR 0001](decisions/0001-arch-baseline.md)、[ADR 0004](decisions/0004-update-ownership-and-wml-update.md)、[ADR 0005](decisions/0005-gitcode-mirror.md) 中的镜像与更新方案。文中其他发行版的做法只作参考，不自动改变 Mote 决策；未标注实测的内容来自公开文档与社区资料。

## 1. 结论摘要

1. **主流发行版普遍把“镜像不可信”作为前提**：仓库索引与包都有签名或内容哈希（Debian `Release`/`InRelease`、RPM `repomd.xml`+包签名、Arch 包签名+仓库 DB 签名、Void `xbps-rindex` 签名、Nix `narinfo` 签名）。镜像只负责可用性，客户端负责校验。Mote 的 `[mote]` 签名仓库方向与行业一致。
2. **签名不解决“新鲜度/回滚”**：旧但签名有效的索引仍可被恶意或落后镜像返回。Rocky Linux 在 2026-12 从 mirrorlist 切到 metalink，就是为了让 DNF 用项目公布的元数据校验和判断镜像是否过期/被改；Ubuntu 用分阶段发布；Debian 用 `ftpsync` 两阶段同步与推送镜像降低不一致窗口。Mote 需要镜像新鲜度校验与一致性监控（`scripts/mirror-verify.sh` 方向正确）。
3. **发布顺序比镜像数量更重要**：Debian `ftpsync` 先同步包文件再同步元数据；`aptly` 用快照原子切换；Fedora 用 pre-bitflip 暂存发布；Mote 文档已有“先上传不可变包与签名，再切换签名索引”，需要保持并加自动校验。
4. **主流镜像选择方式分三类**：
   - 客户端读取静态镜像列表/多个 `Server =`（Arch `mirrorlist`、Gentoo `GENTOO_MIRRORS`、Alpine `/etc/apk/repositories`、Void 配置文件、Nix `substituters`）；
   - 上游提供列表/重定向服务（Fedora MirrorManager+metalink、openSUSE MirrorCache、Debian `deb.debian.org` CDN、Alpine `dl-cdn`、Void `repo-default`、Solus CDN）；
   - 内容寻址/不可变对象（Nix store、OSTree、OCI 镜像/Universal Blue GHCR）。
5. **滚动更新的衍生版只有两种路线**：像 EndeavourOS/CachyOS 一样直接使用 Arch 官方仓库（外加少量自有包），或像 Manjaro 一样自建延迟分支与自有仓库。Mote 已选前者（ADR 0001），调研结果支持该选择，也说明 Mote 只需维护 `[mote]` 这一层。
6. **没有自建服务器时，静态托管足够**：Arch/Alpine/Void/Solus/Nix 都是“静态文件 + 客户端解析”，不要求常驻后端。Mote 用 GitHub Pages/Releases + GitCode 镜像仍然成立；需要补的是发布后的镜像一致性检查和不被签名为覆盖的过期检测。
7. **Mote 当前最大的镜像缺口是 `[mote]` 在 GitCode 的承载**：GitCode 无 Pages、raw 分支路径对新仓库返回 403、Release 附件缺少 `latest` 与目录路径（见 ADR 0005 实测）。在解决前，`[mote]` 保留 GitHub Pages 主源，GitCode 只镜像源码和 ISO/校验文件；用户的基础系统更新仍走 Arch 官方镜像，不影响日常更新。

## 2. 按发行版/生态整理

### 2.1 Arch Linux 与 Arch 衍生版

**Arch 官方**
- 镜像列表随 `pacman-mirrorlist` 包分发；官方镜像列表生成器按地区/协议/同步状态给出排序；Mirror Status 页面按 `lastsync` 判断镜像是否新鲜，检查程序定期运行。
- `pacman.conf` 中每个仓库可用 `Include = /etc/pacman.d/mirrorlist`，也可在 `Server =` 写多个地址；下载失败会按顺序尝试下一个镜像。
- 官方 geomirror（`geo.mirror.pkgbuild.com`）按地理就近返回；Tier 1/Tier 2 镜像通过 rsync 同步。
- 客户端工具：`reflector`、`rate-mirrors`、`rankmirrors` 等会拉取镜像状态、测速并重写 mirrorlist；官方建议排序以速度和同步状态为准，并提醒不要频繁测速。
- 重要警告：如果不同仓库指向不同步的镜像，可能出现部分升级；`pacman -Syy`/`-Syyuu` 是切换镜像后的手动修复手段，不是日常操作。

**Arch 衍生版**
- Manjaro：使用自有的 Unstable/Testing/Stable 分支，包在到达 Stable 前被延迟数周；拥有自己的仓库与工具链，属于“自建延迟发行版”。
- EndeavourOS、CachyOS：基本直接使用 Arch 官方仓库，只增加少量自有仓库；CachyOS 另有按 CPU 指令优化的重建包仓库。
- 其他衍生版（Artix、Garuda 等）多为“上游仓库 + 自有叠加层”或“自有仓库”；大小与维护成本取决于是否重建上游包。

**对 Mote 的启示**
- 保持“Arch 官方仓库 + 仅含 Mote 包的 `[mote]`”是最省维护的路线；不要镜像或快照整个 Arch。
- 用户侧 `[mote]` 可配置多条 `Server =`（主源在前、镜像在后），但同一事务里 core/extra 必须来自同一组同步的 Arch 镜像，避免部分升级。
- 镜像新鲜度：Arch 用 `lastsync` 文件；Mote 可用发布清单 + 一致性脚本模拟这一概念（见 §4）。

### 2.2 Debian / Ubuntu / Linux Mint / Pop!_OS

**Debian**
- 仓库格式：`Packages`/`Sources` 索引列出包与校验和，`Release` 用 GPG 签名，`InRelease` 合并描述与签名；客户端验证签名后才信任镜像，因此镜像无需被信任。
- 同步工具：官方 `ftpsync` 做两阶段 rsync（先包文件，再元数据），避免客户端看到“索引指向尚未到达的包”；`debmirror` 支持通过 gpgv 验证 `Release` 和 pdiff 增量元数据；`aptly` 验证上游签名、可用快照原子切换发布内容并用自有密钥重签。
- 分发架构：`deb.debian.org` 基于 Fastly CDN 提供就近服务；传统镜像通过 `ftp.<country>.debian.org` 别名；镜像站通过 `push mirroring`（SSH 触发）缩短传播延迟。
- 发布与安全：stable/security/backports 分仓库；`ftp-master` 发布密钥与每版本密钥分离。

**Ubuntu**
- 同样使用 APT 签名与镜像网络；`ubuntu-archive` 提供归档完整性校验文档。
- **phased updates（分阶段更新）**：更新先推送给一小部分机器，稳定后再扩大范围；是否收到更新由客户端根据 Machine ID + 包名 + 版本本地推导，不上传可识别信息；**安全更新从不分阶段**；`apt policy` 可查看 phasing 百分比。
- 版本支持与硬件栈分仓库（如 HWE 内核）是其生命周期管理的一部分。

**Linux Mint / Pop!_OS**
- Linux Mint 仍以 Ubuntu 仓库为上游，自建少量 Mint 仓库；`Update Manager` 提供更新分级与谨慎策略（如内核选择、Timeshift 快照配合），更新来源不仅限于单一仓库。
- Pop!_OS 提供 Ubuntu 镜像仓库（按版本、`staging-ubuntu` 开发通道）与自有仓库；应用层更多依赖 Flatpak/Flathub。

**对 Mote 的启示**
- 签名覆盖“真实性与完整性”；对“过期/回滚”的保护来自同步顺序、快照/单调版本、镜像监控或客户端 phasing。Mote 的 pacman 没有内置 phasing，不应为此新建独立更新渠道（ADR 0001），但可以在发布侧保留旧索引、在镜像侧做一致性监控、在 `[mote]` 发布说明里标注最新版本。
- Mint 的“更新说明 + 快照/恢复”思路与 Mote 的救援 ISO、pacman 缓存降级方向一致；可补充用户文档，不新增常驻服务。

### 2.3 Fedora / RHEL 系（Rocky Linux 等）

**Fedora**
- MirrorManager 维护 200+ 镜像；爬虫定期扫描公开镜像，内容与主站一致才进入动态 mirrorlist/metalink；私有镜像必须运行 `report_mirror` 上报状态，并可配置网段/ASN 让本地用户被定向到内网镜像。
- 仓库元数据：`repomd.xml` 作为根索引，指向 `primary.xml.gz` 等，每项带校验和与大小；RPM 包自身 GPG 签名，`repomd.xml` 可附 `.asc` 签名。
- `quick-fedora-mirror` 基于 rsync 增量同步；官方不建议用 `lftp mirror` 拉主镜像。
- pre-bitflip：发布前几天内容先同步到镜像但目录权限为 0750，公开时刻统一改为 0755（或镜像按计划 `chmod`），避免提前暴露/不一致。
- DNF 同时支持 mirrorlist 与 **metalink（RFC 5854）**：metalink 在同一个文档里给出镜像列表 + 校验和 + 优先级，客户端可以校验元数据并在坏镜像间回退。
- 增量：Fedora 40 起仓库不再提供 Delta RPM，dnf 默认禁用 deltarpm（上游认为收益有限）。

**Rocky Linux（2026-12-15 公告）**
- 从 mirrorlist 切换到 metalink：DNF 不只验证包签名，还验证镜像返回的仓库元数据与项目公布的校验和一致；拒绝过期或被篡改的镜像。
- 元数据有效期约 2 天；镜像稍慢仍可用，严重过期被跳过；发生关键安全修复时可把旧元数据标为过期，让所有系统立刻获取修复。
- 自建 `baseurl` 指向的镜像不经过 metalink 校验，需要自行监控同步。

**不可变变体**
- Fedora Silverblue/Kinoite、Fedora IoT、Fedora CoreOS 使用 `rpm-ostree`/OSTree：系统以不可变提交为单位更新，可回滚到上一个 deployment；OSTree 支持 static delta 做增量（§2.8）。
- Fedora CoreOS 由 `Zincati` 自动更新代理与 Cincinnati 服务做分阶段 rollout，并提供多种重启/收尾策略。

**对 Mote 的启示**
- Rocky 的做法直接对应 Mote 的 `[mote]`：签名保证包真实，不能证明镜像给的是最新索引。Mote 可用“发布清单 + 镜像一致性校验 + 定时任务”补足；pacman 不支持 metalink，但发布页/镜像清单可以发布类似 metalink 的多镜像 + SHA-256 信息，供安装器或用户下载器使用。
- pre-bitflip 的“先暂存、后统一可见”与 Mote 的“先上传包和签名、再切换签名索引”等价，应继续坚持，并验证 GitHub Pages 部署与镜像同步不会出现“新索引 + 旧包”窗口。
- Delta RPM 被弃用说明：对滚动的小包集合，优先保证正确性/签名，不必为 Mote 自研包引入增量差分机制。

### 2.4 openSUSE / SUSE

- `download.opensuse.org` 通过 **MirrorCache**（openSUSE 标准重定向服务）按地理与健康度选择镜像并 HTTP 重定向；镜像报告页使用启发式评分显示镜像过期程度。
- `zypper` 在仓库文件中使用 `mirrorlist=` 与 `gpgkey=`；软件源、元数据与包都有签名校验，因此重定向到镜像被视为安全前提是校验开启。
- MicroOS/SLE Micro 使用只读根 + btrfs + `transactional-update`：更新在快照中完成，失败可回滚，定时器自动应用更新。

**对 Mote 的启示**
- MirrorCache/MirrorBrain 类重定向器需要常驻服务，超出 ADR 0001 D-06 的“不自建服务器”；Mote 不采用，继续用静态多地址。若将来改变决策，MirrorCache 可作为候选。
- 事务更新/回滚属于 Mote 的 D2 恢复方案讨论范围（ext4 缓存降级 vs btrfs 快照），镜像调研不改变当前基线。

### 2.5 Alpine / Void / Solus / Clear Linux

**Alpine**
- 仓库是目录中的 `*.apk` 与 `APKINDEX.tar.gz`；`/etc/apk/repositories` 每行一个仓库，支持 `@tag` 钉住某仓库（避免混用 stable 与 edge）。
- 官方镜像列表按 `APKINDEX` 的 `Last-Modified` 头与主镜像比较判断是否过期；提供 `dl-cdn.alpinelinux.org` CDN 入口。
- main/community/testing 与 edge/稳定分支分离，明确警告不要混用不同分支。

**Void Linux**
- 远程仓库必须签名（`xbps-rindex` 用 PEM RSA 私钥签仓库元数据与包）；`xbps-install -S` 同步索引。
- 默认镜像 `repo-default.voidlinux.org` 可映射到任一 Tier 1 镜像；用户在 `/etc/xbps.d` 覆盖 `/usr/share/xbps.d` 中的镜像配置。

**Solus**
- 官方稳定/不稳定仓库托管在 CDN（`cdn.getsol.us`），索引为 `eopkg-index.xml.xz`；`eopkg add-repo` 可添加第三方源。

**Clear Linux**
- `swupd` 用 version server 检查版本、content server 提供 manifest 与内容归档；manifest 描述文件、符号链接、目录及摘要，按“bundle”组织系统。

**对 Mote 的启示**
- 小型发行版完全可以靠静态索引 + CDN/托管平台分发，无需自建镜像站；关键是索引签名（Alpine/Void）与清晰的分支/仓库隔离（Alpine 的 `@tag`、Void 的覆盖文件）。
- Mote 的 `[mote]` 是单一仓库、独立于 Arch 官方仓库，天然避免“混用不同分支”；用户可直接用 Arch 官方仓库，不需要第三套仓库。

### 2.6 NixOS / Guix / Gentoo

**NixOS**
- binary cache（如 `cache.nixos.org`）通过 HTTP 提供 `nix-cache-info`、`.narinfo` 与 NAR 文件；`narinfo` 含哈希与签名。
- 客户端配置 `substituters`（可多个、带 `?priority=`）和 `trusted-public-keys`；优先级决定先查哪个缓存，失败会回退到其他缓存或源码构建。
- 可以自建 cache（`nix-serve`、Attic、Harmonia 等）或用 Cachix 托管；信任第三方 cache 需要显式加入其公钥。

**Guix**
- 使用 substitutes（官方构建农场产物）与内容寻址的 store 路径；用户可配置额外 substitute server。

**Gentoo**
- 仓库更新走 rsync 镜像（`repos.conf` 的 `sync-uri`）或 webrsync 快照；源码 distfiles 用 `GENTOO_MIRRORS` 列表按顺序尝试；`mirrorselect` 辅助选镜像。
- 官方 binhost 使用二进制包（GPKG 格式），Portage 支持 binpkg 签名校验（`binpkg-request-signature` 等）。

**对 Mote 的启示**
- 多个可信源按优先级尝试、公钥显式配置，是成熟做法；Mote 的 `Server =` 多地址与 `mote-keyring` 与此一致。
- 内容寻址（Nix store / OSTree / OCI digest）天然免疫“镜像换字节”；pacman 包以文件名 + 签名 + 仓库校验和提供类似保证。Mote 不需要改成内容寻址模型。

### 2.7 中国发行版与国内镜像生态

- **openEuler**：`repo.openeuler.org` 按版本/场景组织仓库，提供安全公告与 CVE 公告；镜像从主站同步。
- **Deepin**：社区仓库（按版本根路径）依赖高校与公司提供的镜像；控制中心提供“智能镜像源”切换，配置文件与文档引导用户选择镜像。
- **国内公共镜像站**：清华 TUNA、中科大 USTC、阿里云、腾讯云、上海交大等提供 Arch/Debian/Ubuntu/Fedora 等同步；TUNA 等会列明同步频率和帮助配置。Arch 官方 mirrorlist 本身已包含多个中国大陆镜像，用户基础的 `pacman -Syu` 无需依赖 GitHub/GitCode。
- **对 Mote**：基础系统更新可完全依赖 Arch 官方镜像；需要解决的是 Mote 自研包 `[mote]` 与 ISO 的国内可达性（当前由 GitHub Releases/Pages 主源 + GitCode 镜像 + 必要时离线 ISO 承担）。

### 2.8 镜像技术与供应链安全要点

| 主题 | 代表做法 | 说明 |
| --- | --- | --- |
| 元数据签名 | Debian `InRelease`；RPM `repomd.xml` + 包签名；pacman 包签名 + 仓库 DB 签名；Void index 签名；Nix `narinfo` 签名 | 镜像不被信任，客户端验签是根本 |
| 同步顺序 | Debian `ftpsync` 先包后元数据；aptly 快照原子切换；Fedora pre-bitflip | 防止“索引先到、包未到”的半更新窗口 |
| 多源回退 | pacman 多 `Server =`；DNF metalink；Nix `substituters` priority；apt 多 URI | 客户端按序尝试，失败换源 |
| 新鲜度/防回滚 | Arch `lastsync` + Mirror Status；Rocky metalink 元数据校验和 + ~2 天有效期；TUF 的 snapshot/timestamp 与过期字段 | 仅靠签名无法识别“旧但有效”的镜像；需一致性/新鲜度检查 |
| 分阶段发布 | Ubuntu phased updates；Fedora CoreOS/Cincinnati；Rocky 可标记旧元数据过期 | 降低新更新放大故障面；安全更新通常立即全面推送 |
| 增量更新 | Tails 增量升级包；OSTree static delta；Debian pdiff；（Fedora 已弃用 Delta RPM） | 对 Mote 的小包集合收益有限，优先正确性 |
| 不可变/回滚 | rpm-ostree deployment；openSUSE MicroOS transactional-update；Clear Linux swupd | 与 Mote 的 pacman 滚动基线不同；可作为恢复方案参考 |
| CDN/重定向 | Debian `deb.debian.org` Fastly；openSUSE MirrorCache；Alpine `dl-cdn`；Solus CDN；Nix cache | 需要托管服务或自建服务；Mote 当前约束下用静态多地址 |
| 镜像健康 | Fedora MirrorManager 爬虫；Arch Mirror Status；Alpine Last-Modified 对比；MirrorCache 报告 | 判断镜像过期/不一致，是 Mote `mirror-verify.sh` 的方向 |
| 撤回与轮换 | 各发行版密钥轮换、公告、撤回说明；Debian 每版本密钥 | Mote 已有 ADR 0006 密钥管理与撤回说明，需与镜像同步流程联动 |
| 信任模型 | TUF 针对 rollback/freeze/mix-and-match/arbitrary package 攻击；签名 + 版本号 + 过期时间 | pacman 只有签名与版本比较，没有元数据有效期；需要 Mote 侧监控补足 |

## 3. 与 Mote 当前方案逐条对照

| 主题 | 行业做法 | Mote 现状/文档 | 评估与建议 |
| --- | --- | --- | --- |
| 上游系统仓库 | Arch 官方仓库 + 多个镜像 | ADR 0001 保持官方 `core`/`extra` + 官方 mirrorlist | 符合；无需自建镜像 |
| 自有包仓库 | 小型发行版自建仓库（Manjaro/CachyOS/EndeavourOS/Void） | `[mote]` 仅含 Mote 包，签名，D3 后静态托管 | 符合；保持“只含 Mote 包” |
| 仓库签名 | 签名索引 + 包 | `repo-add --sign` + `mkpkg --sign`；`SigLevel = Required DatabaseOptional`；公钥经 `mote-keyring` | 符合；注意 `DatabaseOptional` 下需依赖一致性监控防止旧索引（见下） |
| 多镜像回退 | `Server =` 顺序、metalink、substituters | `[mote]` 计划主源 + GitCode 镜像（待验证） | pacman 多 `Server` 可用；`[mote]` 的 GitCode 承载目前被平台能力阻塞 |
| 发布顺序 | 先包后元数据、原子切换 | 文档已写“先上传不可变包与签名、验证可取，再切换签名索引、旧索引保留” | 保持并加入自动校验步骤 |
| 镜像一致性 | MirrorManager/Arch status/Alpine header 对比 | 已有 `scripts/mirror-verify.sh`（比较 GitHub/GitCode refs 与 Release 资产 SHA-256） | 建议接入每日定时检查/发布后检查，并作为发布门禁 |
| 新鲜度/防回滚 | Rocky metalink、TUF、Ubuntu phasing | 暂无过期检测；仅签名与版本比较 | 不必改 pacman；增加发布清单（含版本/哈希/发布时间）、镜像同步时间检查与公告 |
| 增量更新 | OSTree delta、pdiff、Tails 增量 | 未做；Mote 包体积小 | 暂不需要 |
| 原子回滚 | rpm-ostree、transactional-update | 当前 ext4 基线，靠 pacman 缓存 + 救援 ISO（D2 决策） | 保持 ADR 0003/0001 路线；调研不改变 D2 待定问题 |
| 分阶段发布 | Ubuntu phased、CoreOS rollouts | 无独立更新渠道；Arch 滚动 | 不建议在 Mote 侧实现客户端 phasing；靠 `update-check`、回归/救援与撤回说明控制风险 |
| 代码主源+镜像 | 多数项目使用 GitLab/GitHub + 只读镜像或镜像站 | GitHub 主源，GitCode 只读 Pull 镜像（源码）+ Release 附件镜像 | 符合；GitCode 无 Pages，不影响源码镜像与 ISO 发布 |
| 信任根/轮换 | 公钥包分发、指纹多渠道公布、轮换交叉签名 | ADR 0006 已定离线密钥、受保护发布环境、轮换/撤回 | 需要把“镜像同步失败/旧索引”纳入撤回与应急流程 |

## 4. 对 Mote 可落地的改进项（按优先级）

1. **镜像一致性与新鲜度门禁（高）**
   - 把 `scripts/mirror-verify.sh`（refs + Release 资产 SHA-256 对比）纳入发布后检查与每日定时任务；不一致时开/更新 issue（与 `update-check` 类似的 `[mirror-verify]` issue）。
   - 发布产物附带签名清单（含版本、产物 SHA-256、发布时间、主源/镜像 URL），作为“metalink 的静态版本”；安装器/官网下载页读取并核验。
   - 保留旧签名索引和旧包，不覆盖历史 Release；撤回时同步公告与镜像说明。
2. **`[mote]` 发布顺序自动化（高）**
   - 发布 job 中强制：上传包与 `.sig` → 从外部回读校验签名与 SHA-256 → 再上传/发布新 `mote.db` 及签名 → 旧索引继续可取。
   - 在一次性 UEFI VM 中验证：主源离线时 pacman 通过备用 `Server` 获取同版本索引/包并完成 `pacman -Syu`（对应验收 M02）；篡改镜像字节/旧索引时被签名校验拒绝。
3. **镜像落地的现实备选（中）**
   - GitCode：源码镜像与 ISO/校验文件 Release 附件已验证可用；`[mote]` 仓库镜像被平台能力阻塞（无 Pages、raw 分支 403、Release 无 `latest`/目录路径），维持 GitHub Pages 主源并在文档/下载页如实标注；定期重测 GitCode raw 或向平台确认。
   - 若未来需要第二个 `[mote]` 静态站点，需维护者按 ADR 0001 另批托管设施（如其他支持静态 Pages 的代码托管平台或其他托管 CDN），不得自建服务器。
4. **用户侧更新说明（中）**
   - 文档里明确：Arch 基础包用官方 `mirrorlist`，国内镜像已覆盖；`[mote]` 的 `Server =` 顺序与签名配置；绝不用 `SigLevel = Never`；
   - 不建议用户在同一 `pacman.conf` 中混用不同步的 Arch 镜像，避免部分升级；`-Syy` 仅在切换镜像后按需使用。
5. **安全与撤回演练（中）**
   - 按 M05（验收表）演练一次密钥轮换与旧签名索引拒绝；在镜像侧验证撤回说明可达、旧下载入口下架；
   - 发布清单/公钥指纹通过 GitHub、官网（未来可含 GitCode 说明）双渠道公布，便于用户独立核对。

## 5. 参考来源

- Arch Wiki — Mirrors: <https://wiki.archlinux.org/title/Mirrors>
- Arch Wiki — Reflector: <https://wiki.archlinux.org/title/Reflector>
- Arch Linux — Mirror Status: <https://archlinux.org/mirrors/status/>
- Debian — Push Mirroring: <https://www.debian.org/mirror/push_mirroring>
- Debian — Setting up a Debian archive mirror: <https://www.debian.org/mirror/ftpmirror>
- Debian — Mirror list: <https://www.debian.org/mirror/list>
- Debian — deb.debian.org (Fastly CDN): <https://deb.debian.org/>
- Ubuntu Server Docs — About apt upgrade and phased updates: <https://ubuntu.com/server/docs/explanation/software/about-apt-upgrade-and-phased-updates/>
- Ubuntu — Archive integrity verification: <https://documentation.ubuntu.com/security/software-integrity/archive-verification/>
- Fedora Wiki — Infrastructure/Mirroring: <https://fedoraproject.org/wiki/Infrastructure/Mirroring>
- Fedora — MirrorManager: <https://mirrormanager.fedoraproject.org/>
- Fedora Wiki — Changes/Drop Delta RPMs: <https://fedoraproject.org/wiki/Changes/Drop_Delta_RPMs>
- Fedora Docs — Updates and Rollbacks (rpm-ostree): <https://docs.fedoraproject.org/en-US/iot/applying-updates-UG/>
- Fedora CoreOS — Zincati: <https://coreos.github.io/zincati/>
- Rocky Linux — Moves to metalink (2026-12-15): <https://rockylinux.org/news/2026-12-15-metalink>
- openSUSE Wiki — Mirrors: <https://en.opensuse.org/openSUSE:Mirrors>
- openSUSE Wiki — MirrorCache: <https://en.opensuse.org/MirrorCache>
- openSUSE — transactional-update: <https://kubic.opensuse.org/documentation/man-pages/transactional-update.8.html>
- Alpine Wiki — Repositories: <https://wiki.alpinelinux.org/wiki/Repositories>
- Alpine — Official mirrors status: <https://mirrors.alpinelinux.org/>
- Void Linux Handbook — Signing Repositories: <https://docs.voidlinux.org/xbps/repositories/signing.html>
- Void Linux Handbook — Mirrors: <https://mirrors.dotsrc.org/voidlinux/docs/xbps/repositories/mirrors/index.html>
- Solus Help Center — Repository Management: <https://help.getsol.us/docs/user/package-management/repo-management/>
- Clear Linux — swupd: <https://clearlinux.github.io/clear-linux-documentation/guides/clear/swupd.html>
- NixOS Wiki — Binary Cache: <https://wiki.nixos.org/wiki/Binary_Cache>
- nix.dev — Serving a Nix store via HTTP / substituters: <https://nix.dev/manual/nix/stable/package-management/binary-cache-substituter>
- Gentoo — rsync mirrors: <https://www.gentoo.org/support/rsync-mirrors/>
- Gentoo — source mirrors: <https://www.gentoo.org/downloads/mirrors/>
- Gentoo Wiki — Binary package guide: <https://wiki.gentoo.org/wiki/Binary_package_guide>
- Linux Mint User Guide — Update Manager: <https://linuxmint-user-guide.readthedocs.io/en/latest/mintupdate.html>
- Pop!_OS APT repositories: <https://apt.pop-os.org/>
- openEuler Repo: <https://repo.openeuler.org/>
- Deepin — Packages / mirrors: <https://www.deepin.org/en/mirrors/packages/>
- Tsinghua TUNA — Fedora 使用帮助: <https://mirrors.tuna.tsinghua.edu.cn/help/fedora/>
- Andrew Nesbitt — Package Manager Mirroring (2026-03-20): <https://nesbitt.io/2026/03/20/package-manager-mirroring.html>
- TUF — Specification: <https://theupdateframework.github.io/specification/latest/>
- TUF — Security: <https://theupdateframework.io/docs/security/>
- MirrorBrain features: <https://mirrorbrain.org/about/features/>
- Mirrorbits: <https://github.com/videolabs/mirrorbits>
- Universal Blue / Bazzite image signing: <https://deepwiki.com/ublue-os/bazzite/2.8-image-signing-and-security-verification>
- Tails — Upgrading a Tails USB stick: <https://tails.net/doc/upgrade/>
