# NodeKeep 构建、人工批准发布与制品绑定流程

本文件定义 NodeKeep 的自动编译验证与人工批准发布规则。目标：**同一提交 → 同一已测制品 → 人工批准后原样发布**，禁止在发布阶段重建、改名误发或未批准发布。

## 1. 工作流概览

| 工作流 | 触发 | 权限 | 作用 |
|---|---|---|---|
| `.github/workflows/verify.yml`（`Verify NodeKeep`） | `pull_request`、`push` main、`workflow_dispatch`、`workflow_call` | `contents: read` | 自动编译验证：冻结锁文件安装、类型检查、构建、版本/缓存测试、M1–M3 回归、许可/第三方声明/包内校验、打包并上传绑定 SHA 的 artifact。无发布/写入步骤。 |
| `.github/workflows/release.yml`（`Publish NodeKeep release (manual approval)`） | **仅 `workflow_dispatch`**（main） | 顶层 `{}`；job：`contents: write`、`actions: read`，无 PAT/其他 secrets | 人工触发并经确认输入后：核验已成功的 `Verify NodeKeep` main push 运行与同一 artifact、核对摘要/包内容，创建仅指向该 SHA 的标签、先建草稿上传原三份资产并核对，再公开为最新稳定版。**不包含任何安装、构建、打包步骤。** |
| 旧 `deploy.yml` | — | — | 已删除（旧版本含 PAT、release-please、多 gh-pages 分支与 GHCR 镜像发布）；NodeKeep 不自动发布、不启用 Pages、不推送镜像。 |

## 2. 自动编译验证（verify.yml）

- 触发于 PR、main push 或手动/可复用调用；顶层权限仅 `contents: read`，检出 `persist-credentials: false`，不访问 secrets。
- 步骤：`pnpm install --frozen-lockfile --ignore-scripts` → 包身份/许可校验（`package.json` `name=nodekeep`、`LICENSE` 含 Zephyruso MIT 全文标记、存在 `public/THIRD_PARTY_NOTICES.md`）→ `type-check` → `build` → 复制 `dist/LICENSE` 并 `cmp` 校验、校验 `dist/THIRD_PARTY_NOTICES.md` 与源文件一致 → `pnpm run test:unit`（`test/brand.mjs`、`test/panel-update.mjs`、`test/version-compare.mjs`、`test/cache-order.mjs`）→ 桌面/移动本地 mock 回归（M1、M2、M3）与更新安全浏览器回归（`m3-compat --dist dist --update disabled` 及启用态源码模式 `m3-compat --update nodekeep`）→ 打包。
- **默认构建保持面板更新检查禁用**：verify 与 release 工作流均不设置 `VITE_NODEKEEP_UPDATE`（默认 `UPDATE.source='disabled'`，不开启线上检查、不发版本查询）；待测/默认发布包为此模式。未来如需启用自有更新源，属独立决定，需单独验证并在发布说明中写明，不在发布阶段临时注入。
- 打包产物（artifact 名 **`nodekeep-dist-<checkout HEAD SHA>`**）：
  - `dist.zip`：顶层 `dist/`，包含 `dist/LICENSE`（Zephyruso MIT 全文原样）与 `dist/THIRD_PARTY_NOTICES.md`；内层重新解包校验条目安全、许可/声明逐字一致，且 bundle 包含 `package.json` 版本与检出短 SHA。
  - `dist.zip.sha256`：`<sha256>  dist.zip`。
  - `dist-build-info.txt`：`package_name`、`checkout_head`、`short_sha`、`event_sha`、`pr_head`、`ref`、`event_name`、`version`、`dist_file_count`、`license_sha256`、`dist_zip_sha256`、`distributable`、`distribution_note`。
- `distributable=true` **仅在 `push` 到 `refs/heads/main` 时**产生；PR/手动运行产物标记不可分发，仅用于验证。
- artifact 保留 30 天；人工批准发布必须在此期限内引用对应的成功 main push 运行。

## 3. 人工批准发布（release.yml）

### 3.1 前置条件（缺一不可，工作流会逐项拒绝）

1. 远端仓库已获准改名为 `suming1992/nodekeep`；工作流硬性要求 `github.repository == suming1992/nodekeep` 且确认输入一致，否则拒绝（防止在旧 zashboard 仓库名下未改名误发）。
2. `package.json` 的 `name` 为 `nodekeep`，`version` 为待发布版本（如 `3.32.0`），标签为 `v<version>`（如 `v3.32.0`）。
3. 目标 `main` 上存在一次**成功的 `Verify NodeKeep` push 运行**，其 `head_sha` 等于本次发布的完整 40 位 SHA；当前 `main` 仍指向该 SHA。
4. 该运行产出的 artifact `nodekeep-dist-<SHA>` 仍存在且未过期；其 build-info 中 `checkout_head=event_sha=<SHA>`、`short_sha` 为 SHA 前缀、`pr_head` 为空、`ref=refs/heads/main`、`event_name=push`、`package_name=nodekeep`、`version=<package.json version>`、`distributable=true`、`dist_zip_sha256`/`license_sha256` 与实际一致。
5. 标签 `v<version>` 与 Release 尚不存在（已存在则拒绝，不覆盖、不重复发布）。
6. 建议在仓库设置中为 `release` environment 配置 required reviewers，并对 `main` 启用分支保护；`release.yml` 引用 `environment: release`，工作流自身的显式确认输入仍是必需门禁（多位人工确认，而非仅点击一次）。

### 3.2 人工触发输入（全部必填，除可选的发布说明文件）

| 输入 | 必须等于 |
|---|---|
| `verify_run_id` | 成功的 `Verify NodeKeep` main push run 数字 ID |
| `confirm_repository` | `suming1992/nodekeep` |
| `confirm_tag` | `v<package.json version>`（如 `v3.32.0`） |
| `confirm_sha` | 待发布提交完整 40 位 SHA（等于本次 `main` 引用） |
| `release_notes_file`（可选） | 仓库内相对路径的发布说明文件；为空时使用工作流自动摘要 |

示例（仅在获准改名/批准发布后使用）：

```bash
gh workflow run release.yml --ref main \
  -f verify_run_id=<run-id> \
  -f confirm_repository=suming1992/nodekeep \
  -f confirm_tag=v3.32.0 \
  -f confirm_sha=<full-40-char-sha> \
  -f release_notes_file=docs/release-notes-v3.32.0.md
```

### 3.3 工作流执行的防错校验

1. **身份与批准**：校验事件为 `workflow_dispatch`、ref 为 `refs/heads/main`、仓库与 `confirm_repository` 均为 `suming1992/nodekeep`、检出 HEAD 与 `github.sha`/`confirm_sha` 一致、`package.json` 包名 `nodekeep`、`confirm_tag=v<version>`、远端 main 仍等于该 SHA；校验 `LICENSE` 保留 Zephyruso MIT 全文标记与 `public/THIRD_PARTY_NOTICES.md`。
2. **测试运行绑定**：调用 GitHub API 核验 `verify_run_id` 的 `workflowName=Verify NodeKeep`、`event=push`、`headBranch=main`、`headSha=<SHA>`、`status=completed`、`conclusion=success`。
3. **同一制品、禁止重建**：通过 `gh run download` 下载该运行同名 artifact 到 `release/`，确认恰好三份文件；**无 checkout 构建、无 pnpm install、无 zip 重建**。校验：`sha256sum -c dist.zip.sha256`；zip 摘要等于 build-info 的 `dist_zip_sha256`；`package_name/version/checkout_head/event_sha/short_sha/pr_head/ref/event_name/distributable` 全部符合；`license_sha256` 等于检出 `LICENSE` 的 SHA-256；解包后文件数等于 `dist_file_count`、含 `dist/LICENSE` 与 `dist/THIRD_PARTY_NOTICES.md` 且与仓库根/`public` 逐字一致；zip 条目均为 `dist/` 下安全路径；bundle 含版本号与短 SHA。
4. **防冲突/防重复**：查询 tag 与 Release 必须均为 404（非预期错误会终止）；存在任一即拒绝，不覆盖、不强制移动。
5. **先草稿后公开**：创建轻量标签 → API 校验标签解引用等于 SHA → 创建草稿 Release 并上传原三份资产 → 用 API 校验草稿资产恰为三份且名称、大小、`sha256:` digest、state=uploaded 全部匹配 → 再 `gh release edit --draft=false --prerelease=false --latest=true` 公开 → 复核 `draft=false`、`prerelease=false`、`published_at` 非空、`/releases/latest` 为该 tag、标签解引用等于 SHA。
6. **最小权限**：顶层 `permissions: {}`；发布 job 仅申请 `contents: write`（创建标签/Release/上传资产）与 `actions: read`（下载该运行 artifact）；无 PAT、无 packages/pages/deployments/id-token 等权限；`concurrency` 防止并发重复发布。

### 3.4 失败/冲突处理

- 任何校验失败都必须在产生写入前停止；若写入阶段失败（例如标签已建但草稿上传未完成），**先核实际状态再安全续办**：不得删除/覆盖他人或旧资产、不得重复创建同名 Release 或重跑导致重复发布；保留已有标签/草稿并按流程完成或经批准清理后使用新的补丁版本。
- 不重打/移动已公开标签；发现制品缺陷时发布新补丁版本（如 `3.32.1`）。
- 旧 `v3.31.0`/旧仓库 Release 资产保持不变，不回写、不替换。

## 4. 发布后核验与回滚

- 发布后以匿名方式（无认证、无 Cookie）核对三份稳定直链的状态/字节/SHA-256 与 API 的 asset id/size/digest 一致，并复核标签解引用与 Release 最新稳定状态；记录时只保留稳定 URL 与摘要，**不保留重定向签名查询串**。
- 入口可用性验证在隔离浏览器/回环静态服务上完成，不改动用户配置/凭据/代理流量。
- 回滚按 [migration-plan.md](migration-plan.md) §6：保留旧版已验证包，恢复旧 `dist/`，按目标旧版自身清单与摘要校验；不重写 `main`、不移动标签、不触发旧部署流程。

## 5. 许可与包内校验摘要

- `LICENSE`：保留 Zephyruso 2024 MIT 全文，不改写、不删减；`dist/LICENSE` 由 CI 逐字复制校对。
- `public/THIRD_PARTY_NOTICES.md`：保留第三方声明原文并随构建进入 `dist/THIRD_PARTY_NOTICES.md`；verify 与 release 均与源文件逐字比对。
- 每份正式发布包同时提供 `dist.zip`、`dist.zip.sha256`、`dist-build-info.txt`，并在 `dist-build-info.txt` 记录 `license_sha256`、`dist_zip_sha256`、`dist_file_count`、提交与版本；release 工作流在上传前后核对这些值及 GitHub 资产 digest。
