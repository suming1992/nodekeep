# Assertion map at 7d1b3421

A–D refer to the current scenarios in src/scenarios.rs. These are intent mappings, not exact historical equivalence. Manual entries are outside routine automation. The old selectors, pre-protection releases, Vue return route and old command-line modes are retired. Run the manual review in README.md when relevant.

The protected update matrix uses missing, HTML, wrong bytes, truncated WASM and index 503. Index 404, wrong version, wrong index bytes and corrupt octet-stream share rejection paths but are not independently exercised. Root and nested mounts divide coverage. Card tests use stable input, not an already reversed beta order. No forced worker stop, historical unbounded migration or in-page instrumentation.

## app-rust/b/tests/review-address.mjs

| Old line | Call | Route | Replacement or reason |
|---:|---|---|---|
| 282 | assert | A | Aggregate of 32 records now split into mixed import, disabled empty host, saved invalid URL repair and authenticated login. Of ten persisted invalid addresses, only `http:///x/api` is exercised today. No per-URL login, old edit route, exact probe count or single-field feedback. The form and storage model changed. |

## app-rust/b/tests/review-cache-limits.mjs

| Old line | Call | Route | Replacement or reason |
|---:|---|---|---|
| 70 | assert | C | Listener refuses connections before and after restart |
| 77 | assert | BCD | Visible release ID on fresh pages |
| 113 | assert | BCD | Worker registration verified by actual update and cache activation |
| 117 | assert | D | Prior release still served while waiting, no object identity injection |
| 124 | assert | CD | Old tab keeps its release ID |
| 125 | assert | BCD | Visible running app on navigation |
| 126 | assert | BCD | Hash installed entries only, optional assets are not guaranteed offline |
| 159 | assert | D | Count generations and verify new cache identity, no historical name list |
| 164 | assert | BCD | Check 22 required entries against package bytes instead of old icon counts |
| 187 | assert | Manual | Vue sibling deployment retired |
| 189 | assert | D | Compare independent sibling scope instead of Vue and artificial sentinels |
| 200 | assert | C | Reopen after switch instead of refreshing a deliberately stalled tab |
| 213 | assert | C | Serve octet-stream and require WASM hits and successful startup, no in-page header read |
| 234 | assert | Manual | No competing fifth update or artificial ID collision, no exact error text |
| 281 | assert | Manual | No server gate during early install, outside four selected cases |
| 290 | assert | D | Pinned tabs stay on their original release |
| 320 | assert | D | Fourth cache carries rollover marker |
| 332 | assert | D | Waiting inferred from marker and served release, no fifth-version contention |
| 346 | assert | D | Marker survives offline until last outgoing client closes |
| 389 | assert | Manual | ID collision requires inconsistent synthetic assets |
| 401 | assert | Manual | Vue return configuration removed |
| 402 | assert | Manual | No separate return-path release |
| 405 | assert | Manual | Vue return link removed |
| 452 | assert | Manual | Unpublished legacy cache migration retired |
| 518 | assert | Manual | Interrupted marker injection requires a separate fault setup |
| 519 | assert | Manual | Incomplete versus committed entry seeding excluded |
| 523 | assert | Manual | Active state during artificial interruption excluded |
| 524 | assert | Manual | Waiting and installing preconditions belong to interruption setup |
| 545 | assert | Manual | Committed X retention after interruption needs manual reproduction |
| 562 | assert | Manual | Orphan X cleanup with prior generations needs manual reproduction |
| 595 | assert | Manual | Legacy migration CLI mode removed |

## app-rust/b/tests/review-update.mjs

| Old line | Call | Route | Replacement or reason |
|---:|---|---|---|
| 24 | assert | B | Closed five-value fault enum replaces CLI validation |
| 26 | assert | BCD | Unique package IDs checked by manifests |
| 158 | assert | Manual | No Vue sibling installation |
| 163 | assert | B | Initial old page running |
| 165 | check | B | Verify installed asset bytes and package manifest |
| 179 | check | B | Count server fault hits |
| 181 | check | Manual | Unpublished pre-protection worker excluded |
| 186 | check | B | Existing version opens online during failure |
| 187 | check | B | Rejection event, old page and unchanged cache |
| 199 | check | B | Exact snapshot equality including status and hash |
| 205 | check | B | Reject corrupt data by outcome, no dependency on digest error wording |
| 222 | check | B | Stop and probe listener |
| 225 | check | B | Open old version offline |
| 226 | check | B | Old cache bytes preserved, no exhaustive optional resource fetch |
| 234 | check | Manual | Vue offline deployment retired |
| 246 | check | B | Missing WASM only for fresh origin, other first visits omitted |
| 274 | check | B | Repair activates new release and verifies its installed bytes |
| 279 | check | B | Original tab keeps release ID, not every optional byte |
| 285 | check | D | Sibling isolation replaces Vue and sentinel |
| 293 | check | B | Upgraded release opens offline |
| 294 | check | Manual | No exhaustive post-upgrade offline fetch of every old optional asset |
| 308 | assert | B | Each fault fails immediately and five ports required |

## test/overview-card-order.mjs

| Old line | Call | Route | Replacement or reason |
|---:|---|---|---|
| 15 | assert | A | Require checked local base package |
| 58 | assert | A | DOM and storage waits replace old Vue selectors |
| 113 | assert | A | Original card key preserved, other stable sentinels omitted |
| 135 | assert | A | Five saved cards in order and matching switch states, one inheritance direction |
| 141 | assert | A | Verify old key after each state and reload |
| 142 | assert | Manual | Same-value attempts cannot be observed without injection |
| 166 | assert | A | Raw old card key after reload instead of separate fixture navigation |

## Daily connection page scenarios (main 280)

`scenarios::pages::connections_list_and_filters` checks the initial list and
pushed add/update/close events, search with case-insensitive matching, no-match
empty state and clear, table sort order and stored `sorts` without changing
card sort keys, source filtering including `Inner`, active/all/closed tabs and
the reload behavior (reload returns to active and keeps only the closed
choice), pause/resume with the live sidebar connection count as proof the
panel received data, and table grouping expansion.

`scenarios::pages::connections_disconnect` checks complete disconnect request
lists (method, id, count, authorization and status) for single close success
and failure notice, unfiltered close-all (exactly one `CloseAllConnections`,
no per-row requests), filtered batch by partial search, search matching all
rows, source matching all rows, `Inner` matching all rows, and navigating to
another page and back with the filter intact, plus an 80-row list scrolled
before closing a visible row.

`scenarios::pages::connections_detail_settings_layout` checks detail overview,
raw JSON and proxies tabs with an internal destination and no external lookup;
column removal/re-addition persistence with the re-added host column last and
quick hide persistence across reload; and automatic narrow card layout with
field rendering, card sort selection and direction stored across reload, and
disconnecting a visible non-first card. Run the daily page tests after changing
the connections or proxy page, shared controls, notices, settings or stream
handling they use, the browser-test mock, and before a release. All three tests
run on restricted loopback HTTP pages with a fixed preload script removing the
listed secure context APIs and push periodic status frames to avoid silence
probes. Each scenario checks backend requests recorded after its last
request-history clear for no probe or reconnect request and no non-loopback
request, and all scenario failures are collected in one launch; scenarios that
reload clear the request history only after the new document is confirmed, so
the period before the reload is not covered by that check.

Not automated here: search-scope toggle, card grouping/presets/field editing,
`isSecureContext=false`, real LAN/sing-box/GeoIP/external icons, clipboard,
downloads, file import, drag resize/reorder, press-during-update races, real
device touch/IME, visual checks, animations, multi-tab sync, close-all failure
and large list performance. The existing 20 Manual entries above remain
manual.

## Daily proxy page scenarios (main 284)

`scenarios::pages::proxy::proxy_switch_and_disconnect` checks node switch
requests (group and outbound) and selected state with a held response, switch
failure and backend-unconfirmed notices with unchanged selection and no
disconnects before a successful retry, automatic disconnect of only the
connections whose chain matches the group (including empty-chain fallback and
nested chains) with no close-all, and pushed group selection and node delay
updates.

`scenarios::pages::proxy::proxy_speed_tests` checks single-node,
selector-group and native-group URLTest requests, the all-test disabled spinner
state while responses are held, success and failure notices, exact concurrent
request multisets, and restored delays after failed all-tests.

`scenarios::pages::proxy::proxy_layout_search_mobile_and_options` checks
expand/collapse and stored collapse state across reload, case-insensitive group
search, node search mode, empty state and clear, mobile panel selection and
Escape close, latency sorting with reorder after pushed delays and speed tests,
the hide-unavailable toggle, and paused connection-page automatic disconnect:
with the connections page paused, two new connections arrive (one matching
`Proxy`, one not) and a third is closed; switching `Proxy` to `Node-B`
disconnects only the live matching connections (including the new matching
one), skips the new nonmatching connection and the already closed one, never
sends close-all, and returning to the connections page still shows `Resume` and
the frozen three-row snapshot. The same layout test covers paused proxy group
rates following live traffic: with the connections page paused, an update and
a new connection arrive (sidebar live count 1 to 2) while the frozen list stays
one row, the proxy page shows exact live rates `3.2 kB/s` and `9 kB/s`, and a
further update while the proxy page is open changes them to distinct exact
rates `6.1 kB/s` and `17.6 kB/s`; returning to the connections page still
shows `Resume` and the frozen one-row list. The panel unit tests cover the new
live-list, live-start and live-speeds helpers; they cannot catch the
auto-disconnect call sites or the `proxy_render` call site reverting to the
frozen list. Those call-site regressions are caught only by manually running
this proxy layout browser test; the GitHub automatic checks (unit tests and
`browser-data`) do not run it and cannot catch it. A break experiment with the
pre-fix package cannot prove the update while the proxy page is already open,
because it fails at the earlier wait for the first live upload rate. The Proxy
tab inside connection details shares the same node-switch and rate-display
code and is fixed by the same changes, including live group rates while
paused, with no separate browser scenario. All three proxy
tests start Chrome once each (three launches for a full run) and run on
restricted loopback HTTP pages with fixed preload, continuous status frames,
reduced motion and fresh pages/mocks per scenario;
switch/disconnect/mobile/paused-auto-disconnect scenarios check both browser
request events and the mock request list, and successful request lists are
rechecked in full before each scenario ends. A single launch longer than about
20 seconds may log blocked GoogleUpdater launch attempts from the test Chrome;
blocked attempts are known, while an updater process that actually starts
remains an anomaly to report.

Not automated here: folder management tabs, create/rename/delete, automatic
rules, manual selection and drag ordering; display preference changes (two
columns, truncation, preview type, card size, icon size/margins and latency
thresholds); animations and layout transitions (proxy scenarios force reduced
motion); real sing-box switching, real URLTest results and timeouts, real LAN
or phone devices, `isSecureContext=false`, HTTPS/offline/PWA; press-during-
reorder races; right-click/long-press; chain path dialogs; loadbalance/fallback
group kinds and `speedtest-mode=core`; concurrent switches across groups;
detail-page Proxy tab node switching while connections are paused (same code
path, fixed, not separately automated); hover tooltips; multi-tab sync;
localized failure text. Mutation checks are not part of this suite; A5
(server push), B3 (speed-test failure notices) and C1 (expand/collapse reload)
have no mutation proof. The existing 20 Manual entries above remain manual.

## Daily settings page scenarios (main 299)

`scenarios::pages::settings::settings_backends` checks adding a backend after
waiting for its automatic check result to be shown and then saving, form
validation messages and disabled save, wrong path/password/unreachable notices,
editing the active backend's password and reconnecting, switching between two
mock backends with old subscriptions closing and new ones opening, deletion
cancel and confirmed deletion of the active backend with fallback, deleting the
last backend and returning to setup, and persistence across reload. It keeps
authenticated requests, subscriptions and saves exact while allowing variable
unauthenticated preview attempts; deleting the last backend requires exactly
one `127.0.0.1:9090` request, accepting either a test-library block or the
panel's own dialog-close cancellation, with no response received, and the
add-backend scenarios allow zero or one request to that same URL with either
outcome while filling the port first.

`scenarios::pages::settings::settings_export_import` checks export cancel and
confirmation, the downloaded `zashboard-settings.json` content and absence of
backend addresses, ids and passwords, export followed by import round trip and
import cancel, malformed JSON and invalid-value files rejected with settings
unchanged, and an old-version file whose legacy keys migrate (including the
connection-page `connections-v1` mode) while unrelated settings remain and the
skip notice survives reload. It uses the test-created export and fixture
subdirectories inside the temporary browser profile, test-only download
placement and file-input CDP helpers, never clicks `#st-file`, and clears the
download behavior after each export. Requests are compared on both the mock
and browser sides.

`scenarios::pages::settings::settings_reset_defaults` checks the confirmation
dialog and that cancel changes nothing, then confirms a reset: settings slots
are removed, language and theme keys are removed from preferences, backends and
the active selection remain, connection and log history arrays are kept without
other fields, cache keys and the traffic-order marker remain, and language- or
theme-dependent display assertions use storage and language-independent
selectors/attributes. All three settings tests start Chrome once each (three
launches for a full settings run), use restricted loopback HTTP pages with fixed
preload, continuous status frames and reduced motion, and create fresh
page/origin/mock state per scenario.

Not automated here: URL import and automatic URL import; the real system file
chooser and manual file selection; real browser Downloads directory, overwrite
prompts and quarantine behaviour; restore-default background picture removal
and IndexedDB history; backend drag ordering, timeout and other failure
branches such as HTTP 403; other settings page areas (search, customization,
appearance, advanced dialogs, mobile layout, animations and visual checks);
real sing-box and network authentication; and copy actions (none exist in these
three blocks). Existing 20 Manual entries above remain manual.
