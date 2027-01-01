# NodeKeep Rust application

The application shell builds its page markup with plain Rust code and mounts
it directly into the DOM without a UI framework. It serves five main pages and
`#/setup`. The overview mounts the Rust Canvas traffic chart.
The app owns its sing-box streams and keeps their data while views are mounted
and released. Connections use a virtual table or card list with up to 500
closed entries alongside the active rows. Search, source selection and the
current tab survive navigation within a session. Logs use a measured
window with 24 extra rows on each side and retain 1,000 entries by default.
The logs page supports cards, sortable tables, browser regular expressions,
source labels, pausing, clearing and full-history UTF-8 downloads. Log settings
are stored independently in `nodekeep-rust-b/logs-v1`. Import fills missing
fields once and leaves the Vue keys untouched. Search text, type and pause
state are session-only.

## Display

[charts.rs](src/charts.rs) keeps its own immutable metric snapshots and graph rows. Canvas callbacks never borrow the dashboard session. [curves.rs](src/curves.rs) caches paths between samples. [flow.rs](src/flow.rs) holds new rows during hover. [display_math.rs](src/display_math.rs) contains the curve and flow calculations, wallpaper brightness, size validation, endpoint defaults and visible-time clock. [deadline.rs](src/deadline.rs) pauses checks while hidden. [paint.rs](src/paint.rs) renders themes and decodes wallpaper. Picture storage transactions live in [pictures.rs](src/pictures.rs).

The boot module strips login material before starting WebAssembly and displays recovery instructions if loading fails. The Rust application refreshes installed copies and registers the offline worker. Keep login stripping and recovery instructions working when WebAssembly fails. No new browser permissions are required.

From the repository root, run each command separately with the cached toolchain below.

1. `cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib`
2. `cargo +1.101.0 check --offline --locked --manifest-path app-rust/b/Cargo.toml --target wasm32-unknown-unknown`
3. `cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib --no-run`

The third command only compiles the fixtures. See [display comparison](../../tools/tests/browser/README.md#display-comparison) before any launch.

## Editing styles

Find the output filename in [styles.rs](../../tools/src/bin/nk-dashboard/styles.rs).
Edit only the CSS inside the raw string. Preserve newlines and the existing imports.
After committing, run these commands individually from the root with the font archive
and toolchain described below. Use the same new output path for both commands.

1. `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package /tmp/nodekeep-style-check`
2. `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- verify /tmp/nodekeep-style-check`

Cargo recompiles the tool and emits eight static stylesheets under the asset ID.
Do not add CSS files back to web/. Recompile the source checker after edits too.

## Build

Run from the repository root with Git, Rust 1.101.0, `wasm32-unknown-unknown`, cached
dependencies and an existing `wasm-bindgen 0.2.130` executable. Use a new output
directory for a clean independent build. The Rust tool runs Cargo from
this directory so that rustup selects the local toolchain. Install the existing
wasm-bindgen executable on PATH, copy it to
`app-rust/b/target/tools/wasm-bindgen`, or specify its path with
`WASM_BINDGEN`. Release builds trim object paths. Packaging rejects local
user paths before publishing the entry points. Only the optional preview server below uses Python.

```sh
mkdir -p /path/to/site/vue
cp -R /path/to/beta14-dist/. /path/to/site/vue/
export NODEKEEP_FONT_ARCHIVE=/path/to/beta14/dist.zip
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- build /path/to/site/rust
python3 -m http.server 8766 --bind 127.0.0.1 --directory /path/to/site
```

Check `$HOME/nodekeep-verify/86/MEASURING.lock` before builds, tests and
browser launches. Set `CARGO_TARGET_DIR` to direct Cargo output elsewhere.
Serve beta.14 at `/vue/` and Rust at `/rust/` as sibling directories on the
same origin. Open `http://127.0.0.1:8766/rust/`. Use trailing slashes or
redirect directory requests to the trailing-slash URL. The sibling layout
also works under a common path prefix.

Each app's service worker must be scoped to its own directory. A beta.14
worker registered at the root or another shared parent can apply its
navigation fallback to a nested Rust URL. Nested deployments are unsupported.
For a local coexistence test, use a fresh browser profile or an origin without
that parent registration.

## State and storage

- The shell accepts a sing-box HTTP(S) URL and an optional token. It opens one
  socket each for groups, status, connections and logs. Failed authentication
  requests new credentials. Network interruptions retry with a backoff.
- The browser stores the backend records, selected backend, language, theme
  and import markers under `nodekeep-rust-b/preferences-v1`. Each token stays
  with its backend record. On reload or a new tab, the selected record connects
  automatically. An authentication failure leaves the connection stopped.
  A saved address that fails validation remains available in the connection
  form for repair and stays disconnected.
- The connection form keeps a saved token when the address is unchanged and
  the masked field is empty. Use **Clear saved token** to remove it. Deleting a
  backend removes its stored record. If it was selected, the first remaining
  record becomes active.
- Explicit import reads the supported language, theme and sing-box profiles
  from beta.14 or its supported inherited keys. It pairs each token with its
  own record, skips malformed values and keeps existing Rust profiles. B
  stores the imported values in its own preference record.
- Development and acceptance profiles that imported old settings with a local
  build at `e47b3e2` or earlier should clear only
  `nodekeep-rust-b/preferences-v1` and import again. Those builds could save an
  ambiguous address in a form identical to a valid address. Keep the Vue
  storage keys. The first external release already validates on import.
- A service worker can install on HTTPS or trusted loopback. It uses the Rust
  application path as its scope and incorporates that scope in its cache
  names. Packaging embeds SHA-256 checksums of the rendered HTML and every
  release asset in the worker. The worker checks readable, successful WASM
  responses by their bytes, including `application/octet-stream`. The
  generated wasm-bindgen loader can initialize from bytes when streaming
  requires a different media type. HTML, JS and CSS also require their
  expected media types. The worker verifies the whole release before writing
  its cache and writes the verified HTML last. Serve `sw.js` without a long
  cache lifetime and publish it after the matching HTML and versioned assets.
- Each Rust scope keeps up to **three release caches** in steady state,
  including the active release and any retained verified or legacy releases.
  Within that limit an update can activate in the background while existing
  tabs keep their original HTML and read their exact versioned asset URLs.
  A failed or incomplete update leaves the installed version available.
  Open or refresh the Rust app after activation to see the new version.
  A navigation or refresh before activation still opens the old version.
- When the next verified release would exceed the limit, its cache occupies
  one temporary slot. The browser holds that worker in its native waiting
  state until the outgoing worker has released all of its clients. Close all
  Rust tabs and installed app windows for this scope, then reopen the app.
  At activation the worker removes the previous release caches, including
  their icons. This also brings inherited collections of more than three
  caches back to one. A waiting update blocks additional candidates. The
  wait survives a worker restart and works with older tabs that cannot report
  their release. After an interrupted write, a later verified release can
  reclaim a staged cache that lacks its final HTML entry once the registration
  has no earlier worker waiting or activating. A complete cache with a
  leftover marker still counts toward the limit and remains available to
  older tabs. If an interruption leaves extra complete caches, the next
  rollover collects them when the outgoing worker releases its clients.
  The rollover leaves bypassed, uncontrolled pages alone. Browser storage
  quota and eviction still apply.
- Cleanup recognizes the exact Rust cache name formats for this scope,
  including the format used by `e47b3e2` and earlier builds. Other scopes
  and sibling Vue caches stay separate. A cached release can be reused only
  with matching bytes.
- The pre-verification worker used by `e47b3e2` and earlier builds needs to
  receive and activate the new script before it can provide verified offline
  updates. On a first visit before any install, the origin supplies the entry.
  On ordinary HTTP the app runs online without a service worker.
- The PWA manifest resolves its start URL and scope to the Rust directory. Its
  effective app ID defaults to that start URL, so sibling Vue and prefixed Rust
  deployments have their own identities.

The chart publishes `data-chart-canvas`, `data-chart-timer`,
`data-chart-observer` and `data-chart-listeners` on `<html>`. Each counter is
zero after leaving the overview. Product proxy operations, all settings and
connection details are later migration work.

## Dashboard input limits

A WebSocket message can contain any number of frames. The browser buffers that
message before delivery. Rust reads views of the received bytes, one header
and body at a time. It never joins the entire message to a previous fragment.

The shared gRPC-Web body limit is 67,108,864 bytes, excluding the five-byte
header. This allows 8,388,609 three-byte Chinese characters (25,165,827 bytes)
plus protobuf fields and other rows, while bounding one partial envelope to
67,108,869 bytes. No additional line or retention limit follows from this rule.
Rejecting larger frames is an intentional difference from beta.14. Browser
buffers, decoded records and rendered text are outside the envelope budget.

An oversized declaration closes the affected stream immediately. Logs keep
their history and show one localized warning. Automatic retries wait 1, 2, 4
and 8 seconds. A fifth consecutive violation stops them. Valid data clears the
streak, but only four automatic retries caused by oversized frames are allowed per rolling 120 seconds.
Ordinary failures retry after 1, 2, 4, 8 and then 15 seconds independently. They
leave the oversize streak and retry budget intact.
Retry manually or switch backends to reset. Other streams retain their policy.

Run cargo test --offline --locked for split headers, partial bodies, unsupported
compression, boundary sizes, allocation and retry behavior. In isolated headless
Edge, use a loopback fixture for L-1/L/L+1, a tiny u32::MAX declaration, split
input, multiple frames totaling more than L, normal batches, five violations,
recovery after three, manual reset, truncated disconnect and malformed data.
Compare JS heap plus WASM growth during rejection against 128 MiB. Verify the
long Chinese line in both views and byte-for-byte export with the logs page.

## Recovery

Incoming log batches are decoded, labelled and reserved before commit. If
validation fails, the entire batch is discarded, including any reset. A malformed
message or failed replacement cannot be repaired by replaying the same bytes.
An allocation failure cannot be resolved by immediately requesting the same
space. The stream reconnects independently. A WASM trap invokes the bilingual
recovery screen. Reloading recovers saved preferences and begins a new stream.
In-memory log history is volatile and may be lost.

## Dashboard typography and icons

The build verifies the complete beta.14 archive before extracting the
font files and stylesheets. The package includes MiSans VF subsets under
Xiaomi's agreement (see `licenses/MiSans-License.pdf`). Twemoji Mozilla
ships as flag-only WOFF2. Its font code uses Apache 2.0 and the artwork
uses CC BY 4.0. It excludes PingFang files. Font subsets load on
demand and use the browser HTTP cache. Without a cached font or network,
system fonts may wrap differently. Log cards are measured again when fonts
load. See [asset notices](web/THIRD_PARTY_NOTICES.md).

### Navigation preferences

Settings provides the overview and connection controls.
The overview also opens directly at `#/overview`. The optional separate
overview link and the collapsed desktop sidebar use the keys
`nodekeep-rust-b/config/split-overview-page` (default false) and
`nodekeep-rust-b/config/is-sidebar-collapsed` (default true). Missing values
fall back to the corresponding read-only Vue keys, respecting the beta
reset marker. The mobile dock does not change the desktop preference.

## 正式版构建和本机复核

web/index.html 中的 `@RELEASE@` 版本占位符固定为 12 处。增删带版本路径的资源时，同步调整 tools/src/bin/nk-dashboard/assets.rs 中 index.html 的预期数量，否则打包会停止。

仓库名和不带 v 的版本号分别保存在 app-rust/b/repository 和 app-rust/b/version，各为单行纯文本，不加末尾换行。设置页的“查看发布”打开发布列表，不检查更新。

本机预备 Rust 1.101.0、wasm32-unknown-unknown、锁文件对应的 Cargo 缓存、wasm-bindgen 0.2.130 和 Git。将 NODEKEEP_FONT_ARCHIVE 指向已有的 v4.0.0-beta.14 正式 dist.zip。在干净提交执行 `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package 新目录` 和 `cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- verify 新目录`。本机始终不可分发。解压目录 dist/、符号目录 app-rust/b/target/symbols/ 不上传。ZIP 按路径排序、时间与权限固定、不压缩，避免系统压缩库差异。字体按需加载，苹方仅用设备已有字体。

verify 由 tools/src/bin/policy.rs 核对稳定版本、仓库、许可、声明、发布说明和八项纯数据测试结果。正式构建先在无显式令牌的步骤编译检查器、核对仓库和提交，仅下载字体时设置 GH_TOKEN。打包工具在解包前检查摘要。

仅在目标仓库 main 上手动运行 dashboard-local.yml。GitHub 托管机器准备工具与依赖后，先在 `Package and officialize offline` 步骤离线打包并转换正式信息，再上传 nodekeep-dist.zip、nodekeep-dist.zip.sha256、dist-build-info.txt 三件制品，最后在 `Test offline after upload` 步骤离线测试。流程只读仓库。正式渠道标记不代替独立核验和发布批准。不得用 Vue 的 verify.yml 制品发布 v4。release.yml 保持发布锁定。

字体只取本仓 v4.0.0-beta.14 的 dist.zip，解包前按 tools/src/bin/nk-dashboard/fonts.rs 中 BETA 核整包 SHA256。若迁仓，新仓没有该附件将直接失败。须先确认授权并在新仓提供同一份已核验附件，或另行审查并修改工作流的来源仓库、标签及附件名。若换包，须重核完整摘要、许可、字体清单和 CSS 提取规则，禁止跳过核验。
