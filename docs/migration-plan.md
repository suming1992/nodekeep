# NodeKeep 3.32.0 旧链接与迁移预案

> 本文仅适用于旧版，不适用于 NodeKeep v4。

本文件说明从 zashboard 3.31.0 / 旧仓库链接迁移到 NodeKeep 3.32.0 的链接映射、数据与升级来源兼容策略、用户迁移步骤和回滚办法。

## 1. 范围与当前约束

- NodeKeep 3.32.0 是 zashboard 的重命名延续分支，保留 Mihomo（Clash API）与 sing-box（Clash API + 原生 gRPC-Web API）支持；`LICENSE` 中 Zephyruso 的 MIT 全文与 `public/THIRD_PARTY_NOTICES.md` 原样保留。
- **远端仓库改名、DNS、域名、上线托管、打标、发布及触发远程工作流均需单独明确批准，本迁移准备不执行上述动作**。
- 在仓库正式改名为 `suming1992/nodekeep` 且包名为 `nodekeep` 之前，手动发布工作流会拒绝执行（防止未改名误发）；旧仓库名与新发布链接的最终生效时间以获准的仓库改名为准。

## 2. 旧链接清单与迁移映射

| 旧位置（zashboard） | NodeKeep 目标 | 迁移处理 |
|---|---|---|
| 仓库 `https://github.com/suming1992/zashboard` | 计划 `https://github.com/suming1992/nodekeep` | 获准改名后 GitHub 通常会把旧仓库链接重定向到新名（旧名未被其他仓库占用时）；不要新建同名冲突仓库；旧名若被重新占用则重定向失效，应尽快更新文档与配置中的链接。 |
| Release 页面/资产 `https://github.com/suming1992/zashboard/releases/...` | `https://github.com/suming1992/nodekeep/releases/tag/v3.32.0` 等 | 历史版本（含 `v3.31.0`）资产与标签留作审计，不重打、不覆盖、不移动；新版本使用 NodeKeep Release 页面。 |
| 资产文件名 `dist.zip` / `dist.zip.sha256` / `dist-build-info.txt` | 保持不变 | 为兼容核心的 `external-ui-url`/下载工具，保持文件名、归档结构（顶层 `dist/`）、`dist/LICENSE`、`dist/THIRD_PARTY_NOTICES.md` 不变；`dist-build-info.txt` 增加 `package_name=nodekeep`，并记录提交、版本、文件数、许可证哈希与包摘要。 |
| 配置项 `external-ui-url`（Mihomo/sing-box/dae 等） | 新 Release 资产 URL，或自行伺服解压后的 `dist/` | 用户更新配置；在改名重定向期间旧 URL 可能仍可跳转，但不应依赖长期重定向；建议固定版本标签 URL 或自行托管。 |
| 旧 `deploy.yml` 的部署结果：`gh-pages`、`gh-pages-cdn-fonts`、`gh-pages-firasans-only`、`gh-pages-misans-only`、`gh-pages-pingfang-only`、`gh-pages-sarasa-only`、`gh-pages-no-fonts` 分支及 GHCR 镜像 | NodeKeep 不发布在线托管站点、GitHub Pages、`gh-pages*` 分支或容器镜像 | NodeKeep 删除旧 `deploy.yml`（其中含 PAT、release-please、多分支推送与 GHCR 发布），不迁移旧部署工作流；若仍使用旧静态托管分支，以旧版保留的已验证 `dist.zip` 自建静态服务，或回退到旧版已验证内容；不要依赖自动部署。 |
| 面板更新检查来源 `https://api.github.com/repos/Zephyruso/zashboard/releases/latest` | 官方 3.32.0 发布构建启用仅查自有 Releases（`VITE_NODEKEEP_UPDATE=nodekeep`，仅查 `https://api.github.com/repos/suming1992/nodekeep/releases/latest`）；源码/未设置构建默认禁用（`UPDATE.source='disabled'`）；面板仅保留自有 Releases 手动更新说明 | 官方构建仅对自有 Release 的经确认较新稳定版本且含精确 `dist.zip` 资产显示提示，源码默认构建不发起任何面板更新查询；均不回退上游、不自动升级；面板不能触发内核 UI 升级且不调用 `/upgrade/ui`；细节见 §3。 |
| 设置页“关于/上游项目”链接 `https://github.com/Zephyruso/zashboard`、issue 模板链接 | 品牌与上游归属区分 | 保留对原作者 Zephyruso 的 MIT 归属说明（README、LICENSE、第三方声明）；产品内品牌、关于链接与 issue 模板按 NodeKeep 更新，不删除上游版权与许可。 |
| 旧默认设置/存储标识：`/storage/zashboard`（Clash API storage）、`./zashboard-settings.json`、IndexedDB `zashboard-earth-geoip` / `zashboard-geoip`、缓存库 `zashboard-cache`、PWA 预缓存 | 兼容原数据或平滑迁移 | 不盲目重命名持久化标识；保留旧 key 兼容或提供“读旧→迁移→写新并回退旧 key”的兼容读取；导入/导出格式保持兼容；具体实现与验证在运行时/兼容改造及集成测试中确认（见 §4）。 |
| PWA 清单/Service Worker 的品牌、图标、名称与 scope | NodeKeep 品牌 PWA（同 scope 或兼容 scope） | 品牌项随视觉/PWA 改造更新；跨构建切换需处理旧预缓存（`cleanupOutdatedCaches` / `autoUpdate`），必要时提示刷新或清除站点数据；根路径与子路径 scope 都要验证。 |

## 3. 运行时升级与来源隔离（当前实现行为）

- **源码/未设置构建默认关闭面板更新检查**：`UPDATE.source='disabled'`（未设置 `VITE_NODEKEEP_UPDATE` 或值不等于 `nodekeep`）。`checkUIUpdate` 直接返回 `source-disabled`，不等待内核探测、不访问缓存、不发版本/Release 查询、不显示更新提示，也不会自动调用 `/upgrade/ui`。
- **官方 3.32.0 发布构建启用仅查自有 Release**：`verify.yml` 官方构建显式设置 `VITE_NODEKEEP_UPDATE=nodekeep`；查询地址只由 `BRAND.repo` 派生为 `https://api.github.com/repos/suming1992/nodekeep/releases/latest`，绝不回退上游 `Zephyruso/zashboard` 或其他来源。仅对经 SemVer 确认较新的稳定版本且 assets 含精确 `dist.zip` 显示提示；不可达、非 2xx、响应非法、tag 不可解析、缺资产或无需更新一律不提示。结果按 `[url, version]` 缓存，因此旧上游缓存条目不会被新源读取；若最新结果写入失败，已有有效缓存值仍可能被命中（不承诺旧缓存绝不触发请求）。
- **仅在确认较新稳定版本且有资产时提示**：响应不可达、非 2xx、JSON 非法/非对象、tag 不能按 SemVer 解析、`assets` 中没有精确名为 `dist.zip` 的资产、版本不比本地新（含远端预发布/较旧等价版本）时均不提示，也不自动升级。
- **不自动升级、不回退上游、不调用 `/upgrade/ui`**：即使启用检查并提示可用，面板也不会自动升级；面板仅保留 NodeKeep 自有 Releases 手动更新说明与 Releases 链接，**不能从面板触发内核 UI 升级，也不调用 `/upgrade/ui`**；旧 `autoUpgradeDashboard` 设置键仅保留兼容（不再有自动升级/内核升级触发），设置页只显示手动更新指引。
- **内核 UI 升级不在面板内触发**：Mihomo/sing-box/dae 的内核侧 UI 下载/升级不通过 NodeKeep 面板发起；若用户/核心需要更新 UI，应由用户在核心配置（如 `external-ui-url` 指向已验证的发布资产或自建静态服务）中自行管理，并自行核对目标与版本；面板不假定目标仓库或域名已上线，也不宣称已升级。旧 `config/`、`setup/`、`cache/`、`/storage/zashboard`、`zashboard-settings.json`、导入导出与 `zashboard-cache` 等旧存储标识保持不变（见 `src/config/brand.ts` 的 `LEGACY` 与 `test/brand.mjs`）。
- 版本比较：仅预发布中**纯数字标识**的前导零非法（例如 `3.32.0-01`、`3.32.0-rc.01`）；其他预发布标识与构建元数据保持既有规则（不夸大兼容性）。
- 上述行为由 `test/brand.mjs`、`test/panel-update.mjs`、`test/version-compare.mjs`、`test/cache-order.mjs`、`test/m1/m2/m3-regression.mjs` 与 `test/m3-compat.mjs`（`--update disabled|nodekeep`）覆盖；`verify.yml` 验证官方启用构建与默认禁用构建的四组合；真实 GitHub Releases 网络连通及未来上线状态仍以实际发布为准。

## 4. 存储、配置、导入导出与 PWA 兼容

- 用户的已保存后端（含类型、地址、密钥）、界面设置、主题/语言、自定义 CSS/背景等必须保留；升级后首次加载不得丢失或重复要求录入（除密钥由用户本机管理的安全提示外）。
- 兼容策略：优先保留既有持久化 key/格式；若确需改名，必须同时支持读取旧值并迁移，旧 key 保留回退，不得让旧数据变成不可见。
- 导入/导出与默认设置文件（`zashboard-settings.json` 等）保持格式兼容；如新增 NodeKeep 字段，需对旧格式向后兼容。
- Clash API 存储（`/storage/zashboard`）与本地存储（localStorage/IndexedDB）读写路径需在回归中覆盖；浏览器离线/在线切换、PWA 预缓存更新（旧缓存清理）与根/子路径部署需验证。
- 上述项由前端/运行时兼容改造与集成验证确认；在测试证据齐全前，本预案不宣称已完成实测。

## 5. 用户从 zashboard 3.31.0 迁移到 NodeKeep 3.32.0

1. **备份**：导出/记录现有设置与后端配置（注意密钥只保存在本机，勿写入共享 URL 或公开记录）。
2. **下载与验真**：从 NodeKeep 仓库 Release 下载 `dist.zip`、`dist.zip.sha256`、`dist-build-info.txt`；核对 `dist.zip` SHA-256、字节数与 `dist-build-info.txt` 的 `checkout_head`/`version`/`package_name`/`dist_file_count`/`license_sha256`/`distributable`。
3. **替换部署**：解压 `dist.zip` 得到 `dist/`，通过 HTTP 静态服务托管（保留原有根路径/子路径），或把核心配置的 `external-ui-url` 更新为 NodeKeep Release 资产 URL；不要通过 URL 参数传递真实密钥。
4. **清理旧 PWA/缓存**：若沿用同一站点源，刷新后确认 Service Worker 已更新且预缓存为 NodeKeep 版本；若旧品牌/图标或缓存残留，清除该站点数据/旧 SW 后重新加载。
5. **验证**：版本号显示 `3.32.0` 与提交短 SHA；已保存后端/设置仍在，导入/导出可用；Mihomo 与 sing-box 三条接入路径（Mihomo Clash API、sing-box Clash API、sing-box 原生 gRPC-Web API）可用；官方 3.32.0 构建仅查自有 Releases 版本，且仅在确认较新的稳定版本含 `dist.zip` 时提示（源码默认禁用不发查询）；均不回退上游、不自动升级；面板仅保留自有 Releases 手动更新说明，不能从面板触发内核 UI 升级或调用 `/upgrade/ui`。
6. **保留回滚包**：保留旧版已验证的 `dist.zip`（例如 zashboard 3.31.0 的 9,637,789 字节、SHA-256 `5594d7b5…`、324 文件）用于回滚；该数值仅适用于 3.31.0。

## 6. 回滚

- 静态部署回滚：重新伺服上一版已验证的 `dist/`（如保留的 zashboard 3.31.0 Release 包）；用**目标旧版自身的清单与摘要**核对，不把 3.32.0 的文件数/摘要套用到旧版，反之亦然。
- 不重写 `main`、不移动/重用旧标签；若 3.32.0 发布后发现缺陷，发布修复版（如 `3.32.1`），不重打 `v3.32.0`。
- 不使用旧 `deploy.yml` 或 `gh-pages*`/GHCR 作为回滚；不手动触发部署或镜像工作流。
- 数据回滚：兼容策略下新版本读取旧数据；若用户清除站点数据，需从备份恢复设置/后端。

## 7. 发布与核验入口

- 发布流程与制品绑定规则见 [release-process.md](release-process.md)：手动触发官方构建，产出 `rust-dashboard-<完整提交 SHA>-<尝试号>`。独审通过且群主批准后，发布工程师仅手动发布该制品中已核验的三份文件，不重建、不改名。
- 旧版 zashboard 3.31.0 的发布说明与回滚记录仍为其版本自身依据；NodeKeep 3.32.0 发布前需完成本地验证、独立测试与人工批准。
