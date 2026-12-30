# NodeKeep Rust 正式版的构建、独审与发布

**当前只开放手动只读预检，工作流的真实发布入口锁死。** 仓库没有受保护的 release 环境。release.yml 不引用环境，不能触发环境创建。顶层权限为空，两项作业只有 contents 和 actions 读取权。publish 固定为 false，脚本在真实发布入口发出任何请求前拒绝。模拟入口只接受指定的本机回环地址。没有输入、密钥或变量可以开启真实发布。预检成功不代表获准发布。

## 准备一个新版本

1. 在 app-rust/b/version 填写不带 v 的 X.Y.Z，不加前导零或末尾换行。仓库名另存于 app-rust/b/repository。程序、构建和打包从这里取版本，打包命令显式传入不同版本会失败。无需改根目录工具清单 package.json、Cargo 包版本或固定的 beta.14 字体来源。
2. 文档需同步。用 `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- notices > THIRD_PARTY_NOTICES.md` 刷新根声明，更新 README 英文版的版本说明、Latest release 链接和 docs/release-notes.md 正文。保留 v3.32.5 固定下载地址，提醒 Mihomo、Clash API 和 DAE 用户留在旧版。复核 sing-box 兼容性、迁移与退回、测试范围、大小和校验步骤。历史测量写明原版本。
3. 预检比对锁定提交中的仓库名、版本、README 最新链接、发布说明中的 **NodeKeep vX.Y.Z** 标记和根声明中的版本链接，校验 tag、包内声明和构建信息。未升版本会撞上旧标签或发布。检查只覆盖这些标记，仍需独审所有说明和链接。格式变更也要同步更新检查和反例。不要改动已发布附件。
4. 在受保护的 main 审查并锁定完整提交。核对同提交的 verify.yml 结果。该流程在 PR、main 推送、手动或复用调用时先输出 Rust 版本，执行仓库源码检查和反例测试，再冻结安装依赖，检查工具包身份和上游 MIT，对 public 旧声明和固定说明只检查文件是否存在，运行离线发布模拟、归档拒绝用例和 29 项映射检查。它不构建或上传制品。不得拿旧 dist.zip、PR、本地包、分支包或预发布包替代正式制品。Beta 如需发布另行审批，必须标记预发布且不设 Latest。

## 本机离线验证

首次准备或锁文件变化时，在能获取依赖的环境中，从仓库根目录执行 `cargo +1.101.0 fetch --locked --manifest-path tools/Cargo.toml`。面板和核包工具使用独立锁文件，两边都要提前取齐。下列测试和打包以 Cargo 离线模式使用缓存。

正式打包由 Rust 工具 `nk-dashboard package` 调用同一核包库，在落盘后重读三件并逐项核对 dist。日志应显示 Cargo 的 Running 行。保留旧工具 `scripts/nk-archive-verify.mjs` 供打包、发布自测和预检独立复核。回退切换提交后仍可执行旧脚本。

verify.yml 用 rustc 直接编译仓库检查器和反例测试。旧脚本改动须同步更新 tools/policy.tsv 并由人审查，禁止新增脚本。新增或修改 HTML、SVG 也须登记和人审。工作流、检查器和依赖锁变更须独立核对。

准备 Node.js 24、pnpm 11.20.0、Rust 1.101.0（含 wasm32-unknown-unknown）、wasm-bindgen 0.2.130 与已缓存的锁定依赖。将 NODEKEEP_FONT_ARCHIVE 指向本地 v4.0.0-beta.14 的 dist.zip。使用干净检出，新输出目录放在仓库外。根 package.json 和 pnpm 锁保留真实 YAML 解析器和提交工具，版本号不参与正式包命名。

```sh
pnpm install --offline --frozen-lockfile --ignore-scripts
node scripts/nk-release-selftest.mjs
(cd app-rust/b && cargo test --offline --locked --lib)
cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml
out=$(mktemp -d)/dashboard
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package "$out"
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- verify "$out"
node scripts/nk-archive-verify.mjs verify-dashboard --zip "$out/nodekeep-dist.zip" --sha256-file "$out/nodekeep-dist.zip.sha256" --expected-dir "$out/dist" --license LICENSE --notices THIRD_PARTY_NOTICES.md
```

本机包的 distributable=false，仅供验证。历史 Vue 构建和测试见 [a10d6f5e](https://github.com/suming1992/nodekeep/tree/a10d6f5e3af456ac2321056fed8ca3863d852722)。vue-legacy 分支保留在该提交，只用于修严重问题。

## 官方构建和独立核对

仅接受 suming1992/nodekeep 的 main 手动触发的 .github/workflows/dashboard-local.yml（Build stable Rust dashboard）。该流程使用固定摘要的 beta.14 字体来源，在准备好工具和依赖后离线测试打包。上传 rust-dashboard-&lt;完整提交&gt;-&lt;尝试号&gt;，保留 30 天。记录工作流 ID、路径和文件摘要、运行 ID、尝试号、任务、制品 ID、外层 SHA-256 和字节数。运行和指定尝试均须成功，唯一 package 任务须属于该运行、尝试和提交。制品创建时间须落在任务窗口内（结束后最多宽限五分钟）。整个运行只接受一份未过期的匹配制品。重跑留下多份时另开新运行，重新测试、独审和申请批准。

独审人从该 ID 独立取得归档，核对外层摘要与大小，先验归档再读取内容。外层只允许根目录三份常规文件。对每一份的原始字节分别算 SHA-256，记录在独审报告。

| 文件 | 核对内容 |
| --- | --- |
| nodekeep-dist.zip | dist/ 全集、Rust 入口与资源、两份相同离线脚本、文件数、清单、LICENSE 和 THIRD_PARTY_NOTICES.md |
| nodekeep-dist.zip.sha256 | 小写摘要、两空格、nodekeep-dist.zip 和单个 LF。此文件自身另算摘要 |
| dist-build-info.txt | 严格字段集合、仓库、版本、提交及短号、事件、main、空 PR、stable、可分发标志和说明、文件名及各摘要 |

scripts/nk-archive-verify.mjs 检查路径、重复和大小写碰撞、目录冲突、符号链接、特殊文件、范围和资源上限、压缩方法、加密、ZIP64、长度和 CRC。内层不得越出 dist/。许可证保留 Zephyruso MIT 全文，包内许可和声明逐字节比对锁定提交。旧版 verify-dist 仍由离线归档自测覆盖。正式构建在 dashboard-local.yml 的 Test and package offline 步骤调用 nk-dashboard package，将 dist/LICENSE 与根 LICENSE、包内声明与渲染结果、两份附加许可与 app-rust/b/licenses 原件逐字节比对，再由 Node 独立执行 verify-dashboard。nk-dashboard official 转换前重新核对托管机、原仓、main 手动流程、检出提交、三件产物和全部 18 个字段，仅原子替换事件、可分发标记和说明。核验功能、升级回退和发布说明后，归档测试证据、独审结论和群主授权引用。任何缺项都停止。

## 手动预检

仅在本仓 main 手动选择 release.yml。输入 confirm_repository、confirm_tag、confirm_sha（40 位完整提交）、verify_run_id、verify_run_attempt，以及独审给出的三个 64 位小写十六进制摘要 expected_dist_sha256、expected_sha256_file_sha256、expected_build_info_sha256，顺序同表。approval_record 为 4 到 256 字符的单行记录索引，不能证明批准。

预检按 API 核实当前 main、运行及来源仓库、活动工作流身份、尝试和任务，按名称与 ID 交叉比对制品，按 ID 下载复算。发布说明固定为 docs/release-notes.md，拒绝非普通文件、非法编码和控制字符。发现同名标签或已公开的发布就停止。只读预检看不到草稿，发布工程师须在公开前另查。摘要展示 29 项锁定输出及其整体 SHA-256，逐项经步骤、作业传到禁用的发布作业。独审和授权应绑定这份摘要及预检运行和尝试，任何变化重新审批。

## 发布工程师手动公开

release.yml 只做检查。独审通过且群主批准同一份锁定摘要后，发布工程师方可手动公开。先用能查看草稿的账号另查同名草稿，复查标签、发布和 main。存在冲突、无法核实或锁定内容变化时立即停止。

发布工程师在锁定提交上创建新标签和新草稿，从锁定的制品 ID 取出上表三份文件，逐一核对摘要后原样上传，不重建、不改名。发布正文必须与锁定提交中的 `docs/release-notes.md` 完全一致。公开前再次核对草稿 ID、目标提交、正文和附件，确认没有其他同名草稿后，手动公开为正式 Latest。公开后匿名从固定版本地址重新下载三份文件，与锁定文件逐字节比较并归档核验结果。

## 自动公开仍锁定

启用自动公开须另行申请群主批准，并对流程变更另做独立审查，验证拒绝路径。不得直接翻转作业条件。审批服务、双签和短时凭证均为可选方案。当前模拟服务的固定角色和返回值只用于测试。

## 离线模拟的发布次序与异常处理

运行 `node scripts/nk-release-selftest.mjs`，使用锁文件中的 YAML 解析器和回环模拟服务。无需真实令牌。模拟复核 29 项传递，按原 ID 重新下载，重复来源、三摘要、归档和文本校验，全程不重建。检查独审、群主放行与锁定摘要。首次写前再查构建尝试、制品、main、标签与发布。只创建新标签和新草稿，按创建响应 ID 回读，只用验证过的上传地址上传三份，每份一次。按 ID 核实资产、摘要、目标、说明和 main 后公开为正式 Latest。

公开后按 ID 核实发布、标签、Latest 和资产，再匿名从固定版本地址下载三份逐字节比较。匿名比对前后公开列表中的旧发布 ID 和附件元数据，包含 v3.32.5、beta.14 和已发布的 v4.0.0。保留旧版和测试版。实际启用时归档公开链接、运行和审批记录、回下载摘要及旧版核对结果。

冲突、中断、回读不符或公开后异常均停止并通知负责人。记录已产生的标签、草稿、发布和资产 ID，禁止续传、重试覆盖、删改旧版或自动回滚。公开后核验失败时版本可能已可下载，另请群主决定处置。部署者可按 [升级与退回说明](offline-switch.zh-CN.md) 恢复上一整包。

## 仓库检查和人工复核

从仓库根目录运行检查器，保留基线 `d684c264` 的完整历史。检查器读取检出文件和 Git 索引，拒绝时退出 1。先按提示核对路径、类型和权限。需要登记时，用 `git hash-object --no-filters -- 文件路径` 计算摘要，在 `tools/policy.tsv` 用制表符分隔路径、40 位摘要和理由，连同实际差异交给独立审查人。登记本身不代表批准。

- 三份工作流、根 package.json、pnpm 锁和工作区清单、tools 的 Cargo.toml 和 Cargo.lock 固定，禁止直接改动或删除。检查器和登记表必须保留。其他文件可删除，删除后仍须通过编译、测试和发布检查。
- 常规 Rust 源码、Markdown、样式、着色器、合规图片和字体可新增、修改和改名。普通 Cargo 清单和锁、版本、仓库名按内容检查。.gitignore 和 .editorconfig 自由编辑。Markdown 不扫描正文，代码示例可以保留。旧脚本改名到其他脚本路径仍被拒绝。
- 旧脚本和钩子只准原路径，改动须登记。HTML、SVG 新增或改动须登记。其他已有非脚本文件如 rust-toolchain.toml、主题 JSON、应用清单、LICENSE、协议和 Issue 模板改动也须登记。未知新类型、可执行位、链接和大小写冲突会被拒绝。

人工审查须逐项检查以下情况，静态检查无法覆盖所有变体。

1. Markdown 可容纳脚本，包括改名或稍改内容的脚本。核对文档是否被当作程序执行。
2. TXT 文件开头的注释可能掩盖脚本。
3. 旧脚本改动后换成 TXT 可能绕过原始摘要检查。
4. PNG 文字块可以包含程序文本。
5. JPEG 数据中可夹带程序，图片和字体只检查部分结构，未完整解码。
6. CSS 注释可以藏入脚本。
7. Rust 可通过别名调用系统命令。审查宏、引入文件、子进程和生成物，字符串匹配也可能误报。
8. Rust 可通过 js_sys::Function 动态执行脚本。
9. Cargo.toml 单引号等写法可能漏过构建脚本检测。面板可以引入新依赖，另审许可、构建脚本和过程宏。
10. 登记后的 HTML 或 SVG 仍可含脚本、事件属性和外部引用。
11. 工作流、检查器和登记表都来自候选提交。若同时修改或移除检查步骤，检查可能根本不运行。独立核对三者差异及实际日志，不能据此假定已设置必过保护。
12. 删除核包测试不会触发文件缺失告警，剩余测试仍可能全绿。复核测试文件、用例数及拒绝原因。
13. 旧脚本改名为 CSS 后稍改内容可绕过原始摘要和部分样式检查。逐项核查删除、改名和新样式的实际用途。

打包子进程只允许 tools/src/bin/nk-dashboard/process.rs 的固定 Git 对象。变更时独审程序、参数、路径、环境变量和调用者，再同步检查器固定摘要。文本类型的提前放行也须先排除空字节，合法二进制按自身格式检查。

### 核包限制

本机独测 v4.0.1 时，当前调试构建核包约 0.85 秒，旧工具约 0.057 秒。64 MiB 边界样本约 3.78 秒。用法提示保留旧文件名 `nk-archive-verify.mjs` 以兼容旧输出。两版均接受 DEFLATE 压缩流内部的尾随字节，拒绝 ZIP 末尾额外数据；个别不合规距离码表只有旧版拒绝，须保留旧工具复核。通用构建信息解析只检查语法，打包工具和预检另比实际内容。没有指定参照目录时，不能靠核包命令排除所有额外文件。核包失败后可能留下不完整产物，缺少构建信息的输出不得使用，应在新目录重试。

本机结果不覆盖 GitHub 干净机预取和时限、跨平台差异、系统断网、全部异常压缩流和极端文件读写故障。仍须另验托管构建、浏览器与真机表现及正式发布条件。
