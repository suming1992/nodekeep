# NodeKeep 构建、人工批准发布与制品绑定流程

> 本文仅适用于旧版，不适用于 NodeKeep v4。

本文件定义 NodeKeep 的自动编译验证、人工批准发布、同一制品绑定与归档校验规则。目标：**只读预检锁定显式对象 → 受保护环境批准 → 仅按锁定的制品 ID 取回同一已测制品、复验绑定并在首次写前重核 main → 原样发布**。禁止在发布阶段重建、按同名工作流/自填字段放行、覆盖或重复发布。

## 1. 工作流概览

| 工作流 | 触发 | 权限 | 作用 |
|---|---|---|---|
| `.github/workflows/verify.yml`（`Verify NodeKeep`） | `pull_request`、`push` main、`workflow_dispatch`、`workflow_call` | `contents: read` | 自动编译验证：离线发布/归档反例自测、冻结安装、类型检查、构建、品牌/更新安全/版本/缓存单测、M1–M3 与 m3-compat 回归、许可/第三方声明校验、**先由专用脚本完整验归档再解包比对**、打包上传绑定 SHA 的 artifact。无发布/写入步骤。 |
| `.github/workflows/release.yml`（`Publish NodeKeep release (manual approval)`） | **仅 `workflow_dispatch`**（main） | 顶层 `{}`；`preflight`：`contents: read` + `actions: read`（无 environment）；`publish`：`contents: write` + `actions: read`，`environment: release` | 两阶段：只读预检锁定明确对象并输出审批摘要；受保护环境批准后由 `publish` 按锁定输出/制品 ID 复验并发布。29 项 `steps.lock.outputs` 逐项映射为同名 `jobs.preflight.outputs` 并由 `publish` 的 `needs.preflight.outputs` 消费；无任何安装、构建、打包步骤，无 PAT/secrets。 |
| 旧 `deploy.yml` | — | — | 已删除（旧版含 PAT、release-please、多 gh-pages 分支与 GHCR 镜像发布）；NodeKeep 不自动发布、不启用 Pages、不推送镜像。 |

## 2. 自动编译验证（verify.yml）

- 触发于 PR、main push 或手动/可复用调用；顶层权限仅 `contents: read`，检出 `persist-credentials: false`，不访问 secrets。
- 步骤：`pnpm install --frozen-lockfile --ignore-scripts` → 包身份/许可校验（`package.json` `name=nodekeep`、`LICENSE` 含 Zephyruso MIT 全文标记、存在 `public/THIRD_PARTY_NOTICES.md` 与 `docs/release-notes.md`）→ **`node scripts/nk-release-selftest.mjs` 离线发布/归档反例自测** → `type-check` → `build`（官方构建，`VITE_NODEKEEP_UPDATE=nodekeep`，仅查自有 Releases/dist.zip 的只读版本提示、无升级写入）→ 复制 `dist/LICENSE` 并 `cmp`、校验 `dist/THIRD_PARTY_NOTICES.md` 与源文件一致 → `pnpm run test:unit`（brand、panel-update、version-compare、cache-order）→ 桌面/移动本地 mock 回归（M1、M2、M3，带 `VITE_NODEKEEP_UPDATE=nodekeep` 按官方启用态断言）与更新安全浏览器回归（`m3-compat` 四种组合：主作业官方 dist `--dist dist --update nodekeep`、源码 `--update disabled`、源码 `--update nodekeep`；只读 `verify-update-disabled` 负对照作业构建默认禁用 dist 并运行 `--dist dist --update disabled`，该验证产物**不上传 artifact、不打包、不发布**）→ 打包官方启用态产物。
- **面板更新检查实际状态**：官方 3.32.0 发布构建在 `verify.yml` 中显式设置 `VITE_NODEKEEP_UPDATE=nodekeep`，仅 GET 自有 `https://api.github.com/repos/suming1992/nodekeep/releases/latest`，仅在确认较新稳定版本且含精确 `dist.zip` 时显示提示；源码/未设置构建默认禁用（`UPDATE.source='disabled'`，零查询），由负对照作业验证；任何构建都不自动升级、不触发内核 UI 升级/不调用 `/upgrade/ui`、不回退上游。发布说明 `docs/release-notes.md` 与实际官方构建状态一致。
- **先验归档后解包**：打包步骤先用 `zip -qr dist.zip dist`、生成单条精确 `dist.zip.sha256`，然后调用 `node scripts/nk-archive-verify.mjs verify-dist ...` 完整检查（见 §6）后才读取/比对归档内容；不再使用裸 `unzip -q` 先解包。
- 打包产物（artifact 名 **`nodekeep-dist-<checkout HEAD SHA>`**）：
  - `dist.zip`：顶层 `dist/`，包含 `dist/LICENSE`（Zephyruso MIT 全文原样）与 `dist/THIRD_PARTY_NOTICES.md`。
  - `dist.zip.sha256`：必须**恰好一行** `<64位小写hex>  dist.zip`。
  - `dist-build-info.txt`：标准键集合为 `package_name`、`checkout_head`、`short_sha`、`event_sha`、`pr_head`、`ref`、`event_name`、`version`、`dist_file_count`、`license_sha256`、`third_party_notices_sha256`、`dist_manifest_sha256`、`dist_zip_sha256`、`distributable`、`distribution_note`。仅下述 Beta 制品额外包含 `distribution_channel`，各键不得重复。`dist_manifest_sha256` 为 `dist/` 下所有文件按相对路径升序的 `<rel>\t<bytes>\t<sha256>\n` 串的 SHA-256。
- 正式发布的制品仍只来自 `push` 到 `refs/heads/main` 的成功运行，使用上述固定键集合并标记 `distributable=true`。artifact 保留 30 天，正式发布必须引用该成功运行的精确 attempt 与 artifact ID。除下述 Beta 例外，其他运行沿用原有分发判定。

### rust-beta 预发布制品

- 仅当手动触发 `verify.yml`（`workflow_dispatch`）、ref 精确为 `refs/heads/rust-beta`，且显式填写可选字符串 `prerelease_version` 时才判断 Beta 资格。输入必须是 `X.Y.Z-beta.N`，四段均为无多余前导零的十进制整数，并与该次检出提交的 `package.json` 版本逐字匹配（例如 `4.0.0-beta.1`）。目标分支的手动运行留空时仍不可分发，非空但格式非法或版本不匹配时打包步骤失败。push、PR（包括来源分支同名的 PR）及其他 ref 的手动运行均不取得 Beta 资格。
- 合格制品的 `dist-build-info.txt` 标记 `distributable=true`，额外写入 `distribution_channel=prerelease`，并写入 `distribution_note=prerelease_only: rust-beta manual verify; must publish with prerelease=true and make_latest=false`。
- Beta 仅可用 `prerelease=true` 和 `make_latest=false` 发布。禁止使用 `release.yml` 或其强制设置 Latest 的正式发布脚本 `scripts/nk-release.mjs` 发布 Beta。独立审查仍须核验成功运行与绑定制品，由项目总监放行。正式发布继续执行 §3 的全部规则。

## 3. 人工批准发布（release.yml）

### 3.1 外部前提（工作流无法验证，不得声称已配置）

以下前提必须由仓库管理员/群主在 GitHub 上另行落实；本仓库与工作流**不申请真实授权、不配置远端**，也无法在 YAML/脚本中证明它们已生效：

1. 远端仓库已获群主/管理员批准并改名为 `suming1992/nodekeep`（工作流硬性要求 `GITHUB_REPOSITORY` 与 `confirm_repository` 均为 `suming1992/nodekeep`，防止未改名误发）。
2. 群主已另行给出明确的发布批准记录（在触发时以 `approval_record` 传入并锁定到审批摘要；工作流只能校验格式并展示，不能验证其真实性/授权范围）。
3. `release` environment 已配置**必要审核人（required reviewers）**、开启**禁止自批（prevent self-review）**并**禁用旁路/管理员绕过**；`main` 启用分支保护；工作区 Actions 默认权限只读、不授予无关写权限。
4. **环境未受保护或无法证明时默认不放行**：不得触发或批准；工作流本身无法探测环境保护配置，如需硬门禁请依赖受保护 environment 的审核人机制并在运行前人工确认。

**本地可保证 vs 上线待核**：本地脚本/离线自测仅保证上述代码路径、参数校验、归档/摘要校验、预检对象锁定、按 ID 发布与冲突/中断处理逻辑；GitHub 远端实际环境配置、环境是否真的受保护、群主批准记录真实性、远端改名与仓库权限、真实 Actions API 行为均属上线前/运行时人工核实项，当前未配置也未实测。

### 3.2 输入（全部必填）

| 输入 | 必须等于/满足 |
|---|---|
| `verify_run_id` | 成功的 `Verify NodeKeep` main push run 数字 ID |
| `verify_run_attempt` | 该 run 的精确成功 attempt 数字（须等于当前 run 的最新 attempt；重跑换 attempt 会被拒绝） |
| `expected_dist_sha256` | 独立提供的 `dist.zip` 期望 SHA-256（64 位小写 hex） |
| `expected_sha256_file_sha256` | 独立提供的 `dist.zip.sha256` 期望 SHA-256 |
| `expected_build_info_sha256` | 独立提供的 `dist-build-info.txt` 期望 SHA-256 |
| `confirm_repository` | `suming1992/nodekeep` |
| `confirm_tag` | `v<package.json version>`（如 `v3.32.0`） |
| `confirm_sha` | 待发布提交完整 40 位 SHA（须等于当前 `main` 与触发时 `GITHUB_SHA`） |
| `approval_record` | 群主另行批准记录引用：单行可打印字符 4–256 字符，不含控制字符/制表/换行 |

发布说明**不是输入**：固定读取受审的受跟踪常规文件 `docs/release-notes.md`（见 §6）。

示例（仅在获准改名、落实环境与批准记录后使用）：

```bash
gh workflow run release.yml --ref main \
  -f verify_run_id=<run-id> \
  -f verify_run_attempt=<attempt> \
  -f expected_dist_sha256=<64-hex> \
  -f expected_sha256_file_sha256=<64-hex> \
  -f expected_build_info_sha256=<64-hex> \
  -f confirm_repository=suming1992/nodekeep \
  -f confirm_tag=v3.32.0 \
  -f confirm_sha=<40-char-sha> \
  -f approval_record='<owner-approval-record>'
```

### 3.3 阶段一：只读预检（`preflight` job，无 environment，无写入）

`node scripts/nk-release.mjs preflight` 只执行 GET 类读取（下载 artifact 也仅 GET），完成并锁定：

1. **身份与输入**：`GITHUB_REPOSITORY == suming1992/nodekeep`、`GITHUB_EVENT_NAME == workflow_dispatch`、`GITHUB_REF == refs/heads/main`；`confirm_sha == GITHUB_SHA`；`confirm_tag == v<package.json version>`；`approval_record` 与三份摘要格式严格；`package.json` 为 `nodekeep`；`LICENSE` 保留 Zephyruso MIT 全文与免责声明；`public/THIRD_PARTY_NOTICES.md` 非空。
2. **目标仓库与 main**：`GET git/ref/heads/main` 必须等于 `GITHUB_SHA/confirm_sha`；标签 `v<version>` 与同 tag 的 Release/草稿必须不存在。说明：预检使用只读令牌，GitHub 可能不向无 push 权限令牌列出草稿；预检未发现草稿不代表不存在，`publish` 阶段使用写权限令牌会再次列出并拒绝/安全续办冲突草稿，不得仅凭预检通过假定无冲突。
3. **固定文稿与受跟踪文件**：通过 `GET git/trees/<main_sha>?recursive=1` 证明 `docs/release-notes.md`、`LICENSE`、`public/THIRD_PARTY_NOTICES.md`、`.github/workflows/verify.yml` 均为受跟踪常规 blob（mode `100644`，拒绝 symlink `120000`/子模块/目录/缺失）；通过 `GET git/blobs/<sha>` 校验 blob SHA 并读取内容：本地检出文件与 API blob 逐字节一致；发布说明通过 UTF-8/控制字符/大小校验；`LICENSE` 保留 MIT 全文；记录各 blob SHA/文件 SHA-256。
4. **Verify 运行身份（不只看同名工作流）**：获取 run 与 attempt；要求 `run.id == run_id`、`run.run_attempt == attempt`、`name == Verify NodeKeep`、`path == .github/workflows/verify.yml`、`event == push`、`head_branch == main`、`head_sha == main_sha`、`repository/head_repository == 目标仓`、`status == completed`、`conclusion == success`；`GET actions/workflows/<workflow_id>` 证明同一 workflow id 的 name/path/state 与上述一致；attempt 记录同样成功；attempt jobs 全部成功且时间戳有效；同时锁定 `verify.yml` 在 main SHA 的 blob SHA/SHA-256。
5. **artifact ID 与独立预期摘要**：run artifacts 必须恰好 1 个且 name 为 `nodekeep-dist-<main_sha>`、未过期、`digest` 为 `sha256:<hex>`、`size_in_bytes` 有效、`created_at` 位于锁定 attempt 的 job 时间窗内；按 ID 再次查询一致；按 artifact ID 下载归档（不转发 Authorization 到签名下载 URL、不记录签名查询串），复算外层归档 SHA-256 与 `size` 必须匹配 API 元数据；校验外层归档恰为 3 个根级常规文件；校验三份文件实际 SHA-256 分别等于**独立输入**的三份预期摘要；校验 `dist.zip.sha256` 单条精确指向 `dist.zip`、内层 `dist.zip` 严格归档规则与两份声明逐字一致、build-info 键集合与字段绑定。
6. **输出**：把上述全部 29 个对象写入步骤 `GITHUB_OUTPUT`，再在 `release.yml` 中逐项映射为同名 **`jobs.preflight.outputs.<key>`**（`${{ steps.lock.outputs.<key> }}`），由 `publish` 的 `LOCKED_<KEY>` 环境变量以 **`${{ needs.preflight.outputs.<key> }}`** 消费；并写入人类审批摘要 `GITHUB_STEP_SUMMARY`（仓库、main SHA、tag、工作流路径/id/blob、run/attempt/URL、artifact ID/name/外层摘要/大小、三份预期摘要、固定文稿路径/blob/sha256、LICENSE/声明/文件数/manifest、`approval_record`、外部前提警告）。任一输出缺失或 job/publish 映射缺失、错配都会使 `publish` 收不到/收到错误 `LOCKED_*` 并在写前拒绝，不能靠手填环境绕过工作流映射；离线自测以真实 YAML 解析逐项校验三层传递并注入缺失/错映射反例。预检不写 GitHub、不打标、不建 Release。

### 3.4 阶段二：受保护环境批准后发布（`publish` job）

`publish` 依赖 `preflight` 并绑定 `environment: release`（受保护环境的审核人应先核对预检摘要中的明确对象再批准）。`node scripts/nk-release.mjs publish` 仅在批准后运行，且全程**不重建**：

1. **锁定输出完整性与输入一致性**：逐一要求 29 个 `LOCKED_*` 输出非空、单行、无控制字符，并与输入/本地 package/目标仓/main SHA/tag/三份摘要/批准记录/nodekeep 包名严格一致；任一缺失/空值/篡改/映射错配即拒绝，且发生在任何写操作前。
2. **写前复验（全部通过才进入写入）**：
   - 重新检查 main 仍等于锁定 SHA；重新通过 API tree/blob 验证固定发布说明、LICENSE、第三方声明、verify 工作流的 blob/hash 与锁定值一致，固定说明无控制字符；
   - 重新解析 run/attempt：必须是当前最新 attempt、成功、同一 workflow id/path、main SHA、仓库一致；artifact 仍为同一 ID/name/外层 digest/size、未过期、仍在 attempt 窗口；
   - **按 artifact ID 重新下载**同一归档，重算外层摘要，严格验归档后提取，三份文件分别匹配锁定独立预期摘要与 build-info，内层 dist.zip 严格归档/声明校验；
   - 重新检查 tag/同 tag Release 状态；确认外部对象状态可安全继续或已完成；**在首次写之前再次读取 main**，若漂移则零写入退出。
3. **写入顺序（按 ID，不按 tag 发布）**：
   - 标签：不存在则 `POST git/refs` 创建指向锁定 main SHA 的轻量标签并回读验证；已存在则必须指向同一 SHA（否则冲突拒绝，不覆盖/不移动）。
   - 草稿 Release：不存在则 `POST releases` 创建非预发布草稿，**直接取本次创建响应中的唯一整数 ID**（缺失、null、非正整数立即失败，不再上传/发布）；按 ID 回读校验 tag/target、draft/prerelease、固定发布说明正文与标题，并确认同 tag 仅此一个 Release/草稿。已有草稿只能按 ID 验证后继续。
- 资产：仅上传缺失的预期三份文件（`dist.zip`、`dist.zip.sha256`、`dist-build-info.txt`），严格使用**本次草稿响应/按 ID 回读返回的 `upload_url` 模板**上传到独立上传主机（绝不向 API 主机上传）：校验模板为 HTTPS 且主机为 `uploads.github.com`（离线自测仅允许显式指定的本地上传源）、路径仓库/Release ID/`/assets` 与草稿一致、模板尾缀 `{?name,label}` 完整、无凭据/额外查询/片段，资产名用 `encodeURIComponent` 编码；上传前按 ID 再回读草稿并复核 `upload_url`；禁止跟随重定向（遇到 3xx 直接失败，不向重定向目标转发凭据），错误目标/重定向目标不发起请求；每份上传响应校验 id/name/size/digest/state；已存在同名资产必须已符合锁定大小/摘要/uploaded 状态并被复用，不重复上传、不覆盖、不删除。
   - 复核：按 ID 重读草稿，确认 tag 指向锁定 SHA、draft/prerelease、正文/标题、恰好三份资产（名称/大小/digest/state/id 唯一）。
- 公开：在 PATCH 前做**最后一次完整回读**：重核 main 仍为锁定 SHA、标签存在且轻量指向锁定 main SHA、按 ID 读取的 Release 对象 `id`/`tag_name`/`target_commitish`/标题/锁定正文/`draft=true`/`prerelease=false` 与三份资产 `id`/名称/大小/摘要/`uploaded` 状态逐项未漂移（任何一项漂移，包括仅在该最后回读出现的漂移，都零 PATCH 失败）；随后**按 release ID** `PATCH releases/{id}`（`draft=false, prerelease=false, make_latest=true`），绝不按 tag 编辑；随后按 ID 复核 `draft=false`、`prerelease=false`、`published_at`、正文/标题/三份资产 ID/大小/摘要、tag 指向、`/releases/latest` 为该 release ID（保留发布后复核，**不宣称最后回读消除平台侧竞态**）。摘要只输出 release URL、资产 ID/大小/摘要与锁定对象，不含 token 或签名查询参数。
4. **空值/冲突/中断与安全续办**：
   - 空值/畸形：空/缺失/非整数的草稿 ID、缺失/空 `LOCKED_*`、缺失输入、畸形 JSON、非 2xx 均失败关闭；不猜测、不继续写。
   - 冲突：标签指向其他 SHA、同 tag 多个 Release/草稿、已有 Release/草稿字段/正文/资产大小/摘要不匹配、额外资产、草稿无 tag、主分支漂移、重跑 attempt 变化、artifact ID/摘要漂移、无批准/篡改预期摘要 → 一律拒绝且不覆盖/不删除/不强制移动。
- 中断后安全续办：**必须保留同一次已核预检锁定**，只重试 `publish` job（例如仅重跑失败作业，消费同一 run 的 `needs.preflight.outputs`；不重新预检、不手填/替换锁定环境）。仅标签已建（草稿无/ID 响应无效）→ 复用匹配标签并创建草稿；草稿已建但资产未齐或部分已上传 → 复用匹配草稿与已上传匹配资产，仅补缺失资产；资产齐但 PATCH 未应用/失败 → 复用草稿按 ID 公开；PATCH 已应用但响应丢失 → 重跑识别 `published` 且与锁定对象完全一致，作为幂等 no-op 成功，不重复创建/上传；所有续办前仍复验 main/artifact/说明与冲突状态。**整次重跑工作流**会重新执行只读预检并遇到中断遗留的旧标签/草稿，按冲突规则拒绝（必须停下人工核清，不得删除/覆盖旧对象）；若状态不匹配，则保留现场并失败，禁止自动删除或覆盖。
5. **不重建/不换包**：`publish` 作业无 install/build/zip 命令，仅下载按 ID 锁定的 verify artifact；三份上传字节与验证时字节完全一致。

## 4. 失败/冲突与回滚

- 任何校验失败都必须在产生写入前停止；若写入阶段失败（例如标签已建或草稿部分上传），**先核实际状态再安全续办**：不得删除/覆盖旧资产或他人对象、不得重复创建同名 Release、不得强推/移动旧标签；不匹配或不可安全续办的冲突保留现场并停下报告。
- 不重打/移动已公开标签；发现制品缺陷时发布新补丁版本（如 `3.32.1`）。
- 旧 `v3.31.0`/旧仓库 Release 资产保持不变，不回写、不替换。
- 发布后以匿名方式（无认证、无 Cookie）核对三份稳定直链的状态/字节/SHA-256 与 API 的 asset id/size/digest 一致，并复核标签解引用与 Release 最新稳定状态；记录只保留稳定 URL 与摘要，**不保留重定向签名查询串**。入口可用性验证在隔离浏览器/回环静态服务上完成。
- 回滚按 [migration-plan.md](migration-plan.md) §6：保留旧版已验证包，恢复旧 `dist/`，按目标旧版自身清单与摘要校验；不重写 `main`、不移动标签、不触发旧部署流程。

## 5. 许可与包内校验摘要

- `LICENSE`：保留 Zephyruso 2024 MIT 全文，不改写、不删减；`dist/LICENSE` 由 CI 逐字复制校对，并由归档校验器与仓库 blob 逐字比对。
- `public/THIRD_PARTY_NOTICES.md`：保留第三方声明原文并随构建进入 `dist/THIRD_PARTY_NOTICES.md`；verify 与 release 均与源/受跟踪 blob 逐字比对。
- 每份正式发布包提供 `dist.zip`、`dist.zip.sha256`、`dist-build-info.txt`，build-info 记录提交、版本、文件数、LICENSE/第三方声明哈希、dist manifest 哈希与包摘要；release 预检/发布阶段逐项绑定并在上传后核对 GitHub 资产 digest；`docs/release-notes.md` 作为固定受审发布说明被锁定 blob/SHA 并作为 Release 正文。

## 6. 归档、摘要与发布说明校验（`scripts/nk-archive-verify.mjs`）

- **先验归档后解包**：纯 Node 解析中央目录/本地头/EOCD，先完成路径、边界、类型、重名、目录冲突、条目数/大小上限、方法/加密/zip64 等拒绝判断，再解压并校验 CRC/长度；`verify.yml` 用 `verify-dist` 对 `dist.zip` 与构建 `dist/` 逐项比对（文件集合、字节、两份声明）；`release.mjs` 复用同一库校验外层 artifact 归档与内层 `dist.zip`。
- **严格规则**：拒绝绝对路径/盘符、`..`/`.`/空段、反斜杠、控制字符名、路径穿越、重复条目（含大小写不敏感重名）、符号链接与特殊文件、越界条目（内层必须全部在 `dist/` 下，外层仅允许精确三份根级常规文件）、冲突的文件/目录路径、额外目录/条目、不支持压缩/加密/zip64、损坏 CRC/长度/畸形归档；内层必须含 `dist/LICENSE` 与 `dist/THIRD_PARTY_NOTICES.md` 且与仓库 tracked blob 逐字一致。
- **摘要文件**：`dist.zip.sha256` 必须恰好一条 `<64 位小写 hex>  dist.zip`（可选单个 LF，不允许 CRLF、多行、其他文件名、星号二进制标记或多余空格），并与 `dist.zip` 实际 SHA-256 相等。
- **发布说明**：固定路径 `docs/release-notes.md`；必须是 main SHA 下的受跟踪常规 blob（mode `100644`，拒绝 symlink/子模块/未跟踪/任意输入路径/链接），有效 UTF-8、非空、≤64 KiB，拒绝 NUL/CR/LF 以外 C0/C1 控制字符、制表符、DEL、双向/零宽控制字符与 BOM；内容在预检锁定 blob SHA/SHA-256 并在发布阶段复验一致，作为 Release 正文发送。

## 7. 离线自测与未测边界

- `scripts/nk-release-selftest.mjs`（verify.yml 自动运行；仅本地 mock HTTP API/独立本地上传主机与合成归档，无外网、无真实打标/发布）覆盖：归档/摘要/发布说明正常与拒绝反例；预检正常/拒绝（未改名、错 ref/SHA、PR、同名异工作流、重跑换 attempt、artifact ID/摘要漂移、外部文件/链接/控制字符、缺失预期摘要等）；**真实 YAML 解析 + 离线样本逐项验证 29 个 step 输出→job 输出→publish 消费三层传递，缺失/错映射（含删键、错表达式、缺步骤输出）零写入拒绝**；上传目标（独立上传主机、API 主机零上传、`upload_url` 模板主机/仓库/ID/路径/协议/凭据/模板缺失拒绝、上传前 fresh 回读、302 重定向不跟随且不泄露凭据/不触碰探测目标、资产名编码）与三件原样上传/部分中断只补缺件；**PATCH 前最后一次回读漂移仅在最后出现**（标题/正文/tag/target、草稿/预发布、三资产 ID/名称/大小/摘要/状态/多缺、标签指向）零 PATCH 反例与发布后复核；中断续办与整次重跑遇旧标签/草稿拒绝；草稿创建返回 null/缺失 ID、上传 422、PATCH 前/后中断；工作流接线/权限/禁重建/固定文稿/先验归档静态核对。**它只证明本地逻辑与拒绝路径，不证明 GitHub 远端环境已受保护、群主批准已存在或真实仓库已改名/可访问。**
- 未在远端执行任何真实发布工作流/打标/Release；未配置或验证 GitHub `release` environment 保护/分支保护；未做真实 Actions 运行；**真实 GitHub Actions artifact 外层 zip 格式适配为非阻断未测项**（工作流按“精确三份根级常规文件”严格校验，若实际平台布局不同将失败关闭，需上线前首跑人工核实）；待 A/B 面板路径修订合并后仍需按后续授权流程另行验证。
