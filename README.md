# NodeKeep

<p align="center">
  <img src="./public/pwa-512x512.png" alt="NodeKeep Logo" width="112" height="112">
</p>

<p align="center"><strong>sing-box native gRPC-Web dashboard (4.0.0-beta.14 pre-release)</strong></p>

NodeKeep is a modern, self-hostable web dashboard for the **sing-box native gRPC-Web API** (sing-box 1.14+, `daemon.StartedService`). It is the MIT-licensed continuation of the zashboard fork by Zephyruso and keeps the NodeKeep name, Logo, and upstream license notices.

> **4.0.0-beta.14 is a pre-release for trial use.** The stable, latest release remains **NodeKeep v3.32.5**, which keeps the v3 series support for existing users. The Beta supports **only the sing-box native gRPC-Web API**. Mihomo/Clash API support, sing-box Clash API compatibility, DAE, and the legacy multi-core drivers are removed in this Beta. Do not deploy the Beta over your stable dashboard path, and do not use it as an in-place upgrade for an existing stable deployment. See [Trial deployment, isolation, and rollback](#trial-deployment-isolation-and-rollback).

## Download and verification

Download the Beta from its GitHub Pre-release assets:

- Pre-release page: <https://github.com/suming1992/nodekeep/releases/tag/v4.0.0-beta.14>
- Assets: `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt`
- The Beta is published as a Pre-release, not as Latest; `releases/latest` continues to point to the stable v3.32.5 release.

Verify the downloaded files before extracting them:

```powershell
# PowerShell (Windows)
Get-FileHash .\dist.zip -Algorithm SHA256
Get-Content .\dist.zip.sha256
Get-Content .\dist-build-info.txt
```

```bash
# macOS
shasum -a 256 dist.zip
cat dist.zip.sha256
cat dist-build-info.txt
```

```bash
# Linux
sha256sum dist.zip
cat dist.zip.sha256
cat dist-build-info.txt
```

- `dist.zip.sha256` contains exactly one line: `<64 lowercase hex characters>  dist.zip`, matching the actual SHA-256 of `dist.zip`.
- `dist-build-info.txt` records package identity, version (`4.0.0-beta.14`), checkout commit, file count, license and notices hashes, archive manifest hash, and `dist.zip` hash. Check that every field matches the downloaded package and its Pre-release source commit.
- Extract `dist.zip` and serve the extracted `dist/` directory over HTTP. Do not open the HTML through `file://`. Supported browsers: Chrome 111+, Firefox 128+, Safari 16.4+ (jailbroken iOS 16.4 is not supported).
- After extraction, verify that `dist/LICENSE` and `dist/THIRD_PARTY_NOTICES.md` are present.
- Do not pass real API secrets in URLs, shared configurations, or bookmarks. Enter secrets in the Setup form or backend manager so they stay in local browser storage.

## Connect sing-box native gRPC-Web

### sing-box API configuration

Enable a sing-box 1.14+ `api` service on loopback with a non-empty secret and a restricted dashboard origin. The allowed origin is the scheme, host, and port of the page that hosts the dashboard (without a path):

```json
{
  "services": [
    {
      "type": "api",
      "tag": "api",
      "listen": "127.0.0.1",
      "listen_port": 18080,
      "secret": "<your-api-secret>",
      "access_control_allow_origin": ["http://127.0.0.1:<dashboard-port>"]
    }
  ]
}
```

Keep `listen` on loopback, use a random non-empty secret, and list only the dashboard origin(s) you actually use. Never expose the API to untrusted networks. If the dashboard is served over HTTPS while the core listens only on HTTP loopback, configure TLS or local access according to your browser's mixed-content and private-network policy.

### Dashboard setup

1. Open the Beta URL where you serve the extracted `dist/` directory. On the first visit without a saved backend, the **Setup** form appears.
2. The Beta backend is the sing-box native gRPC-Web backend. Enter the protocol (`HTTP` or `HTTPS`), host (for example `127.0.0.1`), port (for example `18080`), optional secondary path, optional label, and the non-empty secret in the password field; then submit.
3. Use the backend selector or **Settings -> Backend** / **Manage backends** to add, edit, or remove backends later. Only native sing-box gRPC-Web backends are supported in this Beta.
4. When using a setup URL, specify `type=singbox-grpc` explicitly. Do not put the secret in the URL; enter it in the password field. Legacy Clash/Mihomo/DAE backend types and old core upgrade actions are not supported in this Beta.
5. If you previously used the stable dashboard on the same origin, compatible native sing-box backend entries may be inherited on first use until you save or reset Beta settings. Old Clash/Mihomo/DAE entries are not used. See the trial boundaries below.
6. After connecting, the dashboard shows the native API version and uses the native gRPC-Web streams for connections, traffic, logs, proxies, and status.

## Local Rust/WASM modules and TypeScript fallbacks

Four local WebAssembly modules are implemented in Rust and bundled with the static package: three small numeric calculations and one shared log module covering the unified headless Rust log core (ingestion, buffering, sequencing, and publish timing) plus card rendering, batch filtering, category counts, and full export formatting. Everything else, including fetching, connection history storage, the log table view UI, and the desktop connection table, remains TypeScript/Vue. The three numeric modules only receive numbers (group indexes, speeds, byte counts, or sort keys) prepared by TypeScript; the log module only receives the log records (sequence numbers, levels, wire levels, timestamps, and payloads), subscription/filter terms, and precomputed search match slices for log operations. Credentials are not passed as separate authentication fields to WASM, though log payload text itself may contain sensitive content. The modules make no external requests and send no telemetry.

| Module                                               | Bundled file                                       | Size         | SHA-256                                                            |
| ---------------------------------------------------- | -------------------------------------------------- | ------------ | ------------------------------------------------------------------ |
| Proxy-group speed aggregation                        | `dist/assets/proxy-group-aggregation-*.wasm`       | 17,552 bytes | `82ee3ccecf71bafd187af71f45d2d06b762e09a1a901284a7bfc5e58933c47d8` |
| Connection card numeric sort                         | `dist/assets/connection-card-sort-*.wasm`          | 21,743 bytes | `9363b6eb9fb4654b1a37d8f0cfde62c15e6d7a819dad5399970ad4f36e0776f5` |
| Overview active-connection aggregation               | `dist/assets/active-connection-aggregation-*.wasm` | 16,779 bytes | `2bcfd28ecdecf57fd398c7da8d3a67f66df1ec3719197dcfcf642155d714d741` |
| Unified log core, card renderer, and batch operations | `dist/assets/log-card-render-*.wasm`              | 46,031 bytes | `6ca760b50e33f9150cd795e821de64cca9674d073ec1216f667c4712f79a4ca6` |

- **Proxy-group speed aggregation** (`proxy-group-aggregation`): sums the current download and upload speeds of active connections for every proxy group in each connection's chain, counting a group once per connection and skipping connections whose speeds are both zero. The built-in TypeScript implementation of the same aggregation is used until the module is ready, if it fails to load or throws (the session then stays on TypeScript), and for inputs outside the WASM bounds: more than 32,768 active connections, a chain longer than 64 entries, more than 262,144 chain entries in total, WASM memory above 16 MiB, or a non-finite or negative speed in either direction.
- **Connection card numeric sort** (`connection-card-sort`): when connections are shown as cards and sorted by download speed, upload speed, total download, total upload, or connection time, TypeScript passes the selected numeric key of each row and WASM returns the sorted row positions. Rows with equal keys are then ordered by connection ID with `localeCompare` in TypeScript, reversed for descending order, matching the previous comparator. Text sort fields, the default host order, and desktop table column sorting stay in TypeScript. The existing TypeScript comparator is used until the module is ready, if any key is not a finite number, and if the module fails to load or returns invalid, duplicate, or out-of-range positions (the session then stays on TypeScript).
- **Overview active-connection aggregation** (`active-connection-aggregation`): for the dimension selected in the overview connection statistics card (source IP, destination, process, outbound, or proxy group), TypeScript maps each active connection to a group index and passes its total download and upload bytes; WASM returns per-group download, upload, and connection count, and zero-traffic connections still count. Key extraction and labels, merging with history, cleanup, and IndexedDB writes stay in TypeScript, and the history written for closed connections still uses the TypeScript aggregation. The TypeScript aggregation is used for the current view until the module is ready, if it fails to load, if there are more than 100,000 active connections, if any byte count is not finite, or if a call throws or returns totals that do not add up to the connection count.
- **Unified log core, card renderer, and batch operations** (`log-card-render`): a single shared WASM instance hosts the unified headless Rust log core (subscription admission, sequencing, buffering, retention, and publish timing) together with log card rendering, batch filtering by selected type, category/level counts computed directly from committed log history, and full export formatting. For card rendering, TypeScript performs search matching and passes the sequence number, level, timestamp, payload, and match slices (as UTF-16 code units) for each card; WASM builds the card's VNode tree (row wrapper, sequence number, level badge, timestamp, payload, and search highlights) via synchronous host callbacks. Card and table views share this single WASM instance, which is released when leaving the log page (unmount) or when a call fails or throws. TypeScript keeps a synchronized mirror state and automatically falls back to the built-in TypeScript/Vue implementations until the module is ready, if an input exceeds the memory cap (8,388,608 UTF-16 code units), or if loading fails, a call throws, or a result is invalid or incomplete (releasing the failed instance and running the same log-core command once on TypeScript from the pre-failure mirror).
- The modules are fetched as bytes and compiled with `WebAssembly`, so they also work on static servers that do not map `.wasm` to a dedicated MIME type. No cross-origin isolation headers are required. Rebuild instructions and source hashes are in [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md).

## Trial deployment, isolation, and rollback

- **Recommended trial layout:** serve the Beta on its own independent subpath of the same origin (for example `https://example.test/beta/`) or on a completely separate origin. Do not overwrite the stable dashboard's files at its existing path, and keep the stable v3.32.5 package intact for rollback.
- **Same-origin subpath boundary:** Beta settings use `nodekeep-beta/` prefixed local storage keys and Beta-scoped IndexedDB/cache names, and the Beta registers its own `nodekeep-beta-sw.js` Service Worker in its own directory scope. Beta only registers or unregisters its own Service Worker and does not remove stable settings, stable IndexedDB stores, stable caches, or a stable Service Worker. On a shared origin, browser local storage and IndexedDB are still shared at the origin level and are not a security boundary; use a separate origin or browser profile if you need completely independent state.
- **Initial settings and old data:** on first use on an origin that also hosts the stable dashboard, compatible native sing-box backend/settings entries may be inherited for convenience; Beta writes to its own prefixed keys. Resetting Beta settings records `nodekeep-beta/reset` and stops further inheritance without deleting stable keys. Old Clash/Mihomo/DAE backends are rejected and not used. Old connection history is not migrated, and a Beta background image that only exists in an unattributed old shared library may need to be uploaded again. Beta's overview-card migration writes a Beta-specific order key, so returning to an older package later does not automatically restore a previous Beta card order.
- **Updates are manual:** the Beta never auto-upgrades itself and never calls `/upgrade/ui` or performs kernel UI upgrades. Panel update queries/indicators are not enabled for the native gRPC-Web path; check the Pre-release page manually and verify the new `dist.zip.sha256` and `dist-build-info.txt` before replacing files. Never retag or move an existing Release.
- **Rollback:** stop serving the Beta path or remove its files, then serve the previous verified stable `dist/` again (or restore your saved stable files) and verify it against that release's own checksum and build info. Preserve browser localStorage and the stable Service Worker. Do not clear all site data on a shared origin, since that also removes stable data. Keep the stable v3.32.5 files and checksums unchanged; v3.32.5 remains the Latest release and `releases/latest/download/dist.zip` continues to point to the stable package, not this Beta.

## Known limits

- This is a **pre-release** Beta: it supports only sing-box native gRPC-Web (sing-box 1.14+, `daemon.StartedService`). Mihomo/Clash API, DAE, legacy drivers, and multi-core compatibility are not available.
- The M2 regression suite passed in desktop and mobile viewports using isolated loopback mock servers and a headless browser. Real devices, routers, sing-box kernels, production Clash/DAE deployments, and real network conditions were outside that verification.
- The Beta does not auto-update and has no in-app panel update query for the native gRPC-Web capability; update manually from the Pre-release assets. It never calls `/upgrade/ui`.
- The local WASM modules have the input limits listed above and fall back to TypeScript outside those limits. Performance depends on the device and record count; no performance guarantee is made for all devices.
- Same-origin trials share origin-level browser storage; old Clash/Mihomo/DAE backends and old connection history are not migrated. Old stable settings and Service Worker state are preserved by Beta, but a Beta background that lives only in an unattributed old shared library may need to be re-uploaded.
- The Beta is for trial use with a separate path or origin and is not a drop-in replacement for the stable v3.32.5 multi-core release.

## Documentation and license

- Release notes: [docs/release-notes.md](docs/release-notes.md)
- Migration and old-link mapping: [docs/migration-plan.md](docs/migration-plan.md)
- License: NodeKeep is distributed under the **MIT License**. The upstream copyright notice and full MIT text (`Copyright 2024 Zephyruso`) are preserved verbatim in [LICENSE](LICENSE) and bundled as `dist/LICENSE`.
- Third-party notices: [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md), bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: [Zephyruso/zashboard](https://github.com/Zephyruso/zashboard). NodeKeep keeps the original MIT license text and third-party notices and does not publish a hosted site, GitHub Pages deployment, or container image.
