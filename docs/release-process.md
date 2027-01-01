# NodeKeep Rust 正式版的构建、独审与发布

**release.yml 只允许在原仓 main 手动运行 Rust 只读预检。** 顶层权限为空，preflight 仅有 contents 和 actions 读取权，不引用发布环境。检出不保存凭据，编译不注入令牌、不恢复缓存。只有运行预检的步骤接收只读 GH_TOKEN。publish 固定为 `if: false`，权限为空，无检出、令牌或环境，唯一一步提示禁用并退出 1。预检成功不代表获准公开。

## 准备一个新版本

1. 在 app-rust/b/version 填写不带 v 的 X.Y.Z，不加前导零或末尾换行。仓库名另存于 app-rust/b/repository。程序、构建和打包从这里取版本，打包命令显式传入不同版本会失败。无需改Cargo 包版本或固定的 beta.14 字体来源。
2. 文档需同步。用 `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- notices > THIRD_PARTY_NOTICES.md` 刷新根声明，更新 README 英文版的版本说明、Latest release 链接和 docs/release-notes.md 正文。保留 v3.32.5 固定下载地址，提醒 Mihomo、Clash API 和 DAE 用户留在旧版。复核 sing-box 兼容性、迁移与退回、测试范围、大小和校验步骤。历史测量写明原版本。
3. 预检比对锁定提交中的仓库名、版本、README 最新链接、发布说明中的 **NodeKeep vX.Y.Z** 标记和根声明中的版本链接，校验 tag、包内声明和构建信息。未升版本会撞上旧标签或发布。检查只覆盖这些标记，仍需独审所有说明和链接。格式变更也要同步更新检查和反例。不要改动已发布附件。
4. 锁定已审查的 main 完整提交，核对同提交的 verify.yml。它在 PR、main 推送、手动或复用调用时执行，在 7 个任务（policy、tools、workflows、browser-data、panel、globe、panel-wasm，各自在独立机器上运行）里执行源码检查器和反例、核对 app-rust/b/repository 对应的 nodekeep 包名与稳定版本、上游 MIT、声明和说明，按锁取依赖后离线运行 tools 全部测试、三份实际工作流的 YAML 测试、浏览器库的八项纯数据测试（用 `--eight` 核对通过数，不启动浏览器）、面板测试、地球测试和浏览器版的离线编译检查。它不上传制品。不得拿历史 dist.zip、PR、本地包、分支包或预发布包替代正式制品。Beta 如需发布另行审批，标记预发布且不设 Latest。

## 修改面板样式

按输出文件名定位 tools/src/bin/nk-dashboard/styles.rs 中的原始字符串，只改其中的 CSS，留意首尾换行。八份样式随工具编译，仍由原页面链接和样式导入加载。不要放回 web/。检查器也编入这份表，修改后须重新编译。提交后按下节清单逐条运行 package、verify，核对 dist/assets/资源号/ 下八个文件。样式内容变化会改变资源号。

## 本机离线验证

首次准备或锁文件变化时，分别对 app-rust/b、tools、tools/tests/workflows、tools/tests/browser 的 Cargo.toml 执行 `cargo +1.101.0 fetch --locked --manifest-path <清单路径>`。工作流解析器和浏览器测试库的锁仅用于测试，打包机不取这两份锁。准备 Rust 1.101.0、wasm32-unknown-unknown、wasm-bindgen 0.2.130，将 NODEKEEP_FONT_ARCHIVE 指向已核摘要的 v4.0.0-beta.14 dist.zip。提交前手动执行 `git diff --cached --check` 并审查排版，已取消自动格式化。使用干净检出，在仓库外输出。

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/workflows/Cargo.toml
(cd app-rust/b && cargo test --offline --locked --lib)
cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml
out=$(mktemp -d)/dashboard
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package "$out"
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- verify "$out"
```

本机包的 distributable=false，仅供验证。历史 Vue 构建和测试见 [a10d6f5e](https://github.com/suming1992/nodekeep/tree/a10d6f5e3af456ac2321056fed8ca3863d852722)。vue-legacy 分支保留在该提交，只用于修严重问题。

源码检查器 tools/src/bin/policy.rs 默认核对固定仓库名、无换行的三段十进制版本、三项 MIT 文字、两份声明和发布说明。verify 用同一程序的 --eight 核对测试日志。正式流程先无令牌编译检查器，以 --target 核对仓库和 HEAD，仅字体下载步骤显式传入 GH_TOKEN。准备工具时用 --rustc 核对版本，打包时在解包前核字体摘要。流程变动后旧锁失效，须在新 main 提交重跑验证、手动正式构建并重新预检锁定。

## 官方构建和独立核对

仅接受 suming1992/nodekeep 的 main 手动触发的 .github/workflows/dashboard-local.yml（Build stable Rust dashboard）。该流程使用固定摘要的 beta.14 字体来源，在准备好工具和依赖后，先在 `Package and officialize offline` 步骤离线打包并转换正式信息，再上传 rust-dashboard-&lt;完整提交&gt;-&lt;尝试号&gt;（保留 30 天），最后在 `Test offline after upload` 步骤离线运行面板和工具测试；测试失败则整次运行失败。记录工作流 ID、路径和文件摘要、运行 ID、尝试号、任务、制品 ID、外层 SHA-256 和字节数。运行和指定尝试均须成功，唯一 package 任务须属于该运行、尝试和提交。制品创建时间须落在任务窗口内（不早于任务开始，最晚到任务结束后五分钟）。整个运行只接受一份未过期的匹配制品。重跑留下多份时另开新运行，重新测试、独审和申请批准。

手动构建完成后的锁定前核对，逐条执行并记录所见：

1. 整次运行成功以后才能下载和锁定制品。应当看到：运行和唯一的 package 任务都显示成功、整次运行已完成；即使刚上传完就能在页面上看到制品，也要等到整次运行成功后再下载、记入锁定记录。
2. 测试没通过时不要点重跑，另开一次新的构建。应当看到：失败的运行里即使已有上传的制品也不下载、不锁定；在 main 上重新手动触发后，运行页面出现一个新的运行编号（和失败的运行不同），尝试号是 1，这次运行只有一份制品且名称以 -1 结尾，记录新的运行编号、尝试号和制品编号。
3. 锁定前核对上传步骤记录和制品记录里的制品信息。在哪里看：上传字节数、外层摘要、制品编号和最终大小看运行页面 `package` 任务的上传步骤日志；上传步骤的开始和结束时间看该上传步骤的步骤记录（或运行步骤记录里该步骤的 Started 和 Completed 时间）；制品编号、外层摘要、大小和创建时间看运行摘要 Artifacts 区域里的该制品记录（或只读查询 GitHub 的 `actions/artifacts/<制品编号>` 记录里的 `digest`、`size_in_bytes`、`created_at`）。应当看到：制品记录里的制品编号、外层摘要和大小，与上传步骤日志里打印的制品编号、外层摘要和最终大小逐项一致；制品记录里的创建时间落在上传步骤的开始和结束时间之间（含两端），例如上次正式构建上传步骤是 08:15:30 到 08:15:33，制品创建于 08:15:33，能对上。只以上传步骤的日志和制品记录为准，测试步骤里打印的文字不能当作依据；不要拿整个任务的起止或结束后五分钟宽限来核对这一条，那只是发版检查里更宽的时间窗口。
4. 锁定前人工确认同一提交的 Verify NodeKeep 全部成功，并查看正式构建日志里的测试数目。应当看到：同一提交的 Verify NodeKeep 运行 7 个任务全部成功，其中 panel、tools 两个任务都通过并记下各自的通过数；正式构建最后一步 `Test offline after upload` 的日志里，面板和工具两组测试的通过数分别与 Verify NodeKeep 的 panel、tools 任务相同，两组都是 0 失败。

质量审查官在公开前按该 ID 重新独立下载归档，核对外层摘要与大小，先验归档再读取内容。外层只允许根目录三份常规文件。对每一份的原始字节分别算 SHA-256，记录在独审报告。

| 文件 | 核对内容 |
| --- | --- |
| nodekeep-dist.zip | dist/ 全集、Rust 入口与资源、两份相同离线脚本、文件数、清单、LICENSE 和 THIRD_PARTY_NOTICES.md |
| nodekeep-dist.zip.sha256 | 小写摘要、两空格、nodekeep-dist.zip 和单个 LF。此文件自身另算摘要 |
| dist-build-info.txt | 严格字段集合、仓库、版本、提交及短号、事件、main、空 PR、stable、可分发标志和说明、文件名及各摘要 |

### 公开前由审查官独立复核

群主于 2026-12-31 决定移除独立 JS 核包脚本，改用系统工具和锁定原件人工复核。Rust 核包与预检照常，自动公开仍禁用。**逐行执行并记录结果，失败、不符或无法确认就停。**

审查官在全新空目录中使用自己的只读 GitHub 登录。将示例编号 `123456789` 换成锁定的制品 ID，将 `/Volumes/Release/LOCK` 换成发布工程师独立锁定的三份原件所在目录。禁止用审查官本次下载包的解压件或其副本充当原件。

先从发布工程师的首次交接回执抄录运行及尝试号、制品 ID、外层摘要和字节数、三件原件各自的 SHA-256。锁定目录只有三件原件，包的校验文件只给出面板包的摘要。回执缺项先补齐，不能把本次下载的计算结果当作预期值。

| 单独执行的命令 | 人工核对 |
| --- | --- |
| `gh api repos/suming1992/nodekeep/actions/artifacts/123456789/zip > outer.zip` | 成功取得指定制品 |
| `shasum -a 256 outer.zip` | 与锁定的外层 SHA-256 一致 |
| `wc -c < outer.zip` | 与锁定的外层字节数一致 |
| `unzip -t outer.zip` | 完整性检查无错误 |
| `unzip -Z -v outer.zip` | 仅上表三件，根目录常规文件，无重名 |
| `mkdir review` | 成功新建空目录 |
| `unzip outer.zip -d review` | 仅解出三件 |
| `cd review` | 进入新解压目录 |
| `shasum -a 256 nodekeep-dist.zip` | 与锁定的面板包摘要一致 |
| `shasum -a 256 nodekeep-dist.zip.sha256` | 与校验文件自身的锁定摘要一致 |
| `shasum -a 256 dist-build-info.txt` | 与锁定的构建信息摘要一致 |
| `unzip -t nodekeep-dist.zip` | 全部条目通过 |
| `unzip -Z -t nodekeep-dist.zip` | 文件数与锁定数一致（v4.0.1 为 242） |
| `unzip -Z -l nodekeep-dist.zip` | 每件一行。逐项核对路径限于 dist/，权限首字符为 `-`，类型为小写 b 或 t，方法为 stor，存储与原始字节数相同，无重复或大小写冲突 |
| `cmp nodekeep-dist.zip /Volumes/Release/LOCK/nodekeep-dist.zip` | 无输出且成功 |
| `cmp nodekeep-dist.zip.sha256 /Volumes/Release/LOCK/nodekeep-dist.zip.sha256` | 无输出且成功 |
| `cmp dist-build-info.txt /Volumes/Release/LOCK/dist-build-info.txt` | 无输出且成功 |
| `cat dist-build-info.txt` | 按文件核对表核全 18 项，版本、完整提交和短号、事件提交、文件数及摘要与锁定记录一致，原仓 refs/heads/main、workflow_dispatch、空 PR、stable、distributable 为 true |

单靠系统解压和条目检查可能漏掉包尾多一字节、只改本地头文件名、只改中央目录文件名。与可信原件逐字节比较能发现这些变化，但不能排除原件自身已有的结构缺陷。

### 可选的手工清单复算

通常以 Rust 核包和发版检查的清单摘要为准。仅在需要独立复算时执行本节，跳过本节不影响其他必查项目。

按 `tools/src/lib.rs` 的顺序，去掉每条路径开头的 `dist/` 后按 UTF-16 码元升序排列，区分大小写。以下命令在上面的核对目录逐条执行。以 LICENSE 为例，对每个文件重复两条测量命令并手工记录一行。

| 单独执行的命令 | 人工核对 |
| --- | --- |
| `unzip -q nodekeep-dist.zip -d unpacked` | 先确认 unpacked 不存在，解压后仅有 dist 目录 |
| `wc -c < unpacked/dist/LICENSE` | 原始字节数，写十进制，不带空格或分隔符 |
| `shasum -a 256 unpacked/dist/LICENSE` | 只取首列 64 位小写十六进制摘要 |
| `wc -l < manifest.tsv` | 手工保存为无 BOM 的 UTF-8，每行依次为相对路径、一个制表符、字节数、一个制表符、文件摘要、一个 LF，末行也有 LF。行数等于 dist_file_count |
| `shasum -a 256 manifest.tsv` | 与 dist-build-info.txt 的 dist_manifest_sha256 逐位一致 |

内层不得越出 dist/。许可证保留 Zephyruso MIT 全文，包内许可和声明逐字节比对锁定提交。正式构建在 dashboard-local.yml 的 `Package and officialize offline` 步骤依次调用 nk-dashboard package 和 nk-dashboard official：package 将 dist/LICENSE 与根 LICENSE、包内声明与渲染结果、两份附加许可与 app-rust/b/licenses 原件逐字节比对，拒绝正式面板 ZIP 中任何压缩条目；official 转换前重新核对托管机、原仓、main 手动流程、检出提交、三件产物和全部 18 个字段，仅原子替换事件、可分发标记和说明。随后上传三件产物，最后在 `Test offline after upload` 步骤离线运行面板和工具测试，测试失败则整次运行失败。核验功能、升级回退和发布说明后，归档测试证据、独审结论和群主授权引用。任何缺项都停止。

## 手动预检

仅在本仓 main 手动选择 release.yml。输入 confirm_repository、confirm_tag、confirm_sha（40 位完整提交）、verify_run_id、verify_run_attempt，以及独审给出的三个 64 位小写十六进制摘要 expected_dist_sha256、expected_sha256_file_sha256、expected_build_info_sha256，顺序同表。approval_record 为 4 到 256 字符的单行记录索引，不能证明批准。

Rust 命令为 `tools/target/debug/nk-release preflight`。预检核实 main、跟踪文件、运行来源、活动工作流、尝试和任务，按名称与 ID 交叉比对制品。制品接口使用只读令牌，HTTPS 跳转匿名下载，禁止记录签名地址。核包完成后复读 main、查标签和可见发布（含草稿），任何冲突都失败，不输出锁定结果或摘要。发布说明固定为 docs/release-notes.md，拒绝非普通文件、非法编码和控制字符。只读身份可能看不到隐藏草稿。

成功时仅 preflight 作业输出 29 项。首次真实发版由审查官和发布工程师逐项人工核对步骤输出、作业映射和摘要所列内容。依次为仓库、main SHA、标签、包名、版本、标题，工作流 ID、路径、blob SHA、SHA-256，运行 ID、尝试、网址，制品 ID、名称、外层摘要、大小，三件独立摘要，说明路径、blob SHA、SHA-256，许可与声明摘要，文件数、清单摘要，批准索引、目标提交。另核有序键值对 JSON 的 SHA-256 并绑定预检运行与尝试，任何变化重新审批。

## 发布工程师手动公开

release.yml 只做检查。独审通过且群主批准同一份锁定摘要后，发布工程师方可手动公开。先用能查看草稿的账号另查同名草稿，复查标签、发布和 main。存在冲突、无法核实或锁定内容变化时立即停止。

发布工程师在锁定提交上创建新标签和新草稿，从锁定的制品 ID 取出上表三份文件，逐一核对摘要后原样上传，不重建、不改名。发布正文必须与锁定提交中的 `docs/release-notes.md` 完全一致。公开前再次核对草稿 ID、目标提交、正文和附件，确认没有其他同名草稿。先用下面的单条命令留存旧版清单，满 100 条时递增页码并另存各页，直到最后一页。完成后手动公开为正式 Latest。

`curl -q -fsS --proto '=https' 'https://api.github.com/repos/suming1992/nodekeep/releases?per_page=100&page=1' -o before-1.json`

公开后另在全新空目录中逐条匿名下载。将三处 `v4.0.1` 换成本次锁定标签。每条命令均应成功取得同名文件，无法匿名访问就停，不带凭据重试，不更改公开锁。

| 单独执行的命令 | 预期文件 |
| --- | --- |
| `curl -q -fsSL --proto '=https' --proto-redir '=https' -O https://github.com/suming1992/nodekeep/releases/download/v4.0.1/nodekeep-dist.zip` | nodekeep-dist.zip |
| `curl -q -fsSL --proto '=https' --proto-redir '=https' -O https://github.com/suming1992/nodekeep/releases/download/v4.0.1/nodekeep-dist.zip.sha256` | nodekeep-dist.zip.sha256 |
| `curl -q -fsSL --proto '=https' --proto-redir '=https' -O https://github.com/suming1992/nodekeep/releases/download/v4.0.1/dist-build-info.txt` | dist-build-info.txt |

在此目录逐条重做公开前清单中从 `shasum -a 256 nodekeep-dist.zip` 到 `cat dist-build-info.txt` 的检查。三份摘要分别与锁定值一致，三次 `cmp` 均无输出且成功。归档核验结果。

### 公开后核对发布页和旧版本

继续匿名执行，每行一条命令。将示例标签、带注释标签的对象号和锁定检出路径换成本次记录。`gh` 直接输出正文字段时可能多一个末尾换行。保存完整 JSON，再用 `plutil -n` 提取原文，不要手工删去原文的换行。

| 单独执行的命令 | 人工核对 |
| --- | --- |
| `curl -q -fsS --proto '=https' https://api.github.com/repos/suming1992/nodekeep/releases/latest -o latest.json` | ID 和 tag_name 对应本次公开记录 |
| `curl -q -fsS --proto '=https' https://api.github.com/repos/suming1992/nodekeep/releases/tags/v4.0.1 -o release.json` | 与最新版为同一 ID，draft、prerelease 均为 false，name 与预检 release_title 完全一致 |
| `plutil -extract assets raw -o - release.json` | 正好 3 件，再逐一核对名称、附件 ID 和大小 |
| `plutil -extract body raw -n -o body.md release.json` | 保留正文原始换行 |
| `cmp body.md /Volumes/Release/CHECKOUT/docs/release-notes.md` | 对照锁定提交的干净检出，无输出且成功 |
| `curl -q -fsS --proto '=https' https://api.github.com/repos/suming1992/nodekeep/git/ref/tags/v4.0.1 -o ref.json` | 核对引用名及 object.type、object.sha。轻量标签直接核对提交，带注释标签继续下一行 |
| `curl -q -fsS --proto '=https' https://api.github.com/repos/suming1992/nodekeep/git/tags/标签对象号 -o tag.json` | 标签名、署名与批准记录一致，object.type 为 commit，完整 SHA 与锁定提交一致 |
| `curl -q -fsS --proto '=https' 'https://api.github.com/repos/suming1992/nodekeep/releases?per_page=100&page=1' -o after-1.json` | 同样逐页取全，按发布 ID 对照公开前记录。仅新增本次发布，旧版的标签、标题、正文、状态与附件 ID、名称、大小均未改动 |

## 自动公开仍锁定

启用自动公开须另案审批、重新设计和独立审查。禁止直接翻转作业条件。

## 预检失败和回退

检查 run、尝试号、证书、跳转、制品与可见冲突。没有完整成功结果就停止，不得临时忽略错误。若需回退，先恢复已删除的旧脚本和登记，再逆序撤销流程切换、固定值、流程测试和预检顺序等关联提交，恢复旧工作流与原 234 自测一起验证。按新 main 重新构建、核包和审批。两个旧发版脚本已退出仓库，历史版本仅供整组回退，旧自测不适用于新工作流。如需恢复独立核包脚本，须连同禁止恢复名单、登记和文档整笔回退。

冲突、中断、回读不符或公开后异常均停止并通知负责人。记录已产生的标签、草稿、发布和资产 ID，禁止续传、重试覆盖、删改旧版或自动回滚。公开后核验失败时版本可能已可下载，另请群主决定处置。部署者可按 [升级与退回说明](offline-switch.zh-CN.md) 恢复上一整包。

## 仓库检查和人工复核

从仓库根目录运行检查器，保留基线 `d684c264` 的完整历史。检查器读取检出文件和 Git 索引，拒绝时退出 1。先按提示核对路径、类型和权限。需要登记时，用 `git hash-object --no-filters -- 文件路径` 计算摘要，在 `tools/policy.tsv` 用制表符分隔路径、40 位摘要和理由，连同实际差异交给独立审查人。登记本身不代表批准。

- 三份工作流、测试启动器、打包和预检的进程入口、全部 Cargo.toml 和 Cargo.lock（app-rust/b、tools、tools/tests/workflows 和 tools/tests/browser 四套）固定，禁止直接改动或删除。确需改动时，在同一笔提交里更新 `tools/src/bin/policy.rs` 中 PINS 的摘要，并提交独审。在其他路径新增这两种文件，也须先写入 PINS。检查器和登记表必须保留。其他文件可删除，删除后仍须通过编译、测试和发布检查。
- 常规 Rust 源码、Markdown、样式、着色器、合规图片和字体可新增、修改和改名。版本、仓库名按内容检查。.gitignore 和 .editorconfig 自由编辑。Markdown 不扫描正文，代码示例可以保留。旧脚本改名到其他脚本路径仍被拒绝。
- 已移除的根 Node 清单、锁、工作区、格式配置和提交钩子禁止恢复。已移除的独立核包脚本也禁止恢复。保留的旧脚本只准原路径，改动须登记。HTML、SVG 新增或改动须登记。其他已有非脚本文件如 rust-toolchain.toml、主题 JSON、应用清单、LICENSE、协议和 Issue 模板改动也须登记。未知新类型、可执行位、链接和大小写冲突会被拒绝。

人工审查须逐项检查以下情况，静态检查无法覆盖所有变体。

1. Markdown 可容纳脚本，包括改名或稍改内容的脚本。核对文档是否被当作程序执行。
2. TXT 文件开头的注释可能掩盖脚本。
3. 旧脚本改动后换成 TXT 可能绕过原始摘要检查。
4. PNG 文字块可以包含程序文本。
5. JPEG 数据中可夹带程序，图片和字体只检查部分结构，未完整解码。
6. CSS 注释可以藏入脚本。
7. Rust 可通过别名调用系统命令。审查宏、引入文件、子进程和生成物，字符串匹配也可能误报。
8. Rust 可通过 js_sys::Function 动态执行脚本。
9. 检查器只核对 Cargo.toml 和 Cargo.lock 的摘要，不看内容。更新摘要时，逐项审查新增或换版本的依赖、许可、构建脚本和过程宏。
10. 登记后的 HTML 或 SVG 仍可含脚本、事件属性和外部引用。
11. 工作流、检查器和登记表都来自候选提交。若同时修改或移除检查步骤，检查可能根本不运行。独立核对三者差异及实际日志，不能据此假定已设置必过保护。
12. 删除核包测试不会触发文件缺失告警，剩余测试仍可能全绿。复核测试文件、用例数及拒绝原因。
13. 旧脚本改名为 CSS 后稍改内容可绕过原始摘要和部分样式检查。逐项核查删除、改名和新样式的实际用途。

打包子进程只允许 tools/src/bin/nk-dashboard/process.rs 的固定 Git 对象。变更时独审程序、参数、路径、环境变量和调用者，再同步检查器固定摘要。文本类型的提前放行也须先排除空字节，合法二进制按自身格式检查。

### 核包限制

本机独测 v4.0.1 时，当前调试构建核包约 0.85 秒，旧工具约 0.057 秒。64 MiB 边界样本约 3.78 秒。用法提示保留旧文件名 `nk-archive-verify.mjs` 以兼容旧输出。正式面板内包只接受存储模式，读取字体源、外层归档及通用 verify-dist 仍支持压缩。通用核包的两版均接受 DEFLATE 压缩流内部的尾随字节，拒绝 ZIP 末尾额外数据；个别不合规距离码表只有旧版拒绝，旧工具已退出，不能宣称系统工具具有同等检错能力。通用构建信息解析只检查语法，打包工具和预检另比实际内容。没有指定参照目录时，不能靠核包命令排除所有额外文件。核包失败后可能留下不完整产物，缺少构建信息的输出不得使用，应在新目录重试。

本机结果不覆盖 GitHub 干净机预取和时限、跨平台差异、系统断网、全部异常压缩流和极端文件读写故障。仍须另验托管构建、浏览器与真机表现及正式发布条件。
