# NodeKeep

<p align="center">
  <img src="./public/pwa-512x512.png" alt="NodeKeep Logo" width="112" height="112">
</p>

<p align="center"><strong>sing-box native gRPC-Web dashboard (4.0.0-beta.1 pre-release)</strong></p>

NodeKeep is a modern, self-hostable web dashboard for the **sing-box native gRPC-Web API** (sing-box 1.14+, `daemon.StartedService`). It is the MIT-licensed continuation of the zashboard fork by Zephyruso and keeps the NodeKeep name, Logo, and upstream license notices.

> **4.0.0-beta.1 is a pre-release for trial use.** The stable, latest release remains **NodeKeep v3.32.5**, which keeps the v3 series support for existing users. The Beta supports **only the sing-box native gRPC-Web API**. Mihomo/Clash API support, sing-box Clash API compatibility, DAE, and the legacy multi-core drivers are removed in this Beta. Do not deploy the Beta over your stable dashboard path, and do not use it as an in-place upgrade for an existing stable deployment. See [Trial deployment, isolation, and rollback](#trial-deployment-isolation-and-rollback).

## Download and verification

Download the Beta from its GitHub Pre-release assets:

- Pre-release page: <https://github.com/suming1992/nodekeep/releases/tag/v4.0.0-beta.1>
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
- `dist-build-info.txt` records package identity, version (`4.0.0-beta.1`), checkout commit, file count, license and notices hashes, archive manifest hash, and `dist.zip` hash. Check that every field matches the downloaded package and its Pre-release source commit.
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

## Local Rust/WASM proxy-group download speed aggregation

Only the proxy-group download speed aggregation is implemented in Rust and compiled to a small local WebAssembly module bundled in `dist/assets/proxy-group-aggregation-*.wasm` (17,298 bytes, SHA-256 `1b922a3cbacf63361cb59451faed2de7a2e2e4e4f63489891177c13bd1bb1d6f`). The rest of the dashboard remains TypeScript/Vue.

- The module computes per-proxy-group download speed totals locally in the browser from the current active connections. It makes no external requests and sends no telemetry or data to a server.
- The module is loaded with the static package and instantiated locally. It also works on static servers that do not map the `.wasm` extension to a dedicated MIME type, because it is fetched as bytes and compiled with `WebAssembly`.
- A TypeScript implementation of the same aggregation is built in as a fallback. If the WASM module is missing, blocked, fails validation or compilation, or receives inputs outside its bounds, aggregation falls back to TypeScript and the UI continues to work.
- Current WASM input bounds are: up to 32,768 active connections, proxy chain length up to 64, up to 262,144 chain entries, and a 16 MiB WASM memory ceiling; non-finite or negative download speeds also trigger the TypeScript fallback. No cross-origin isolation headers are required.

## Trial deployment, isolation, and rollback

- **Recommended trial layout:** serve the Beta on its own independent subpath of the same origin (for example `https://example.test/beta/`) or on a completely separate origin. Do not overwrite the stable dashboard's files at its existing path, and keep the stable v3.32.5 package intact for rollback.
- **Same-origin subpath boundary:** Beta settings use `nodekeep-beta/` prefixed local storage keys and Beta-scoped IndexedDB/cache names, and the Beta registers its own `nodekeep-beta-sw.js` Service Worker in its own directory scope. Beta only registers or unregisters its own Service Worker and does not remove stable settings, stable IndexedDB stores, stable caches, or a stable Service Worker. On a shared origin, browser local storage and IndexedDB are still shared at the origin level and are not a security boundary; use a separate origin or browser profile if you need completely independent state.
- **Initial settings and old data:** on first use on an origin that also hosts the stable dashboard, compatible native sing-box backend/settings entries may be inherited for convenience; Beta writes to its own prefixed keys. Resetting Beta settings records `nodekeep-beta/reset` and stops further inheritance without deleting stable keys. Old Clash/Mihomo/DAE backends are rejected and not used. Old connection history is not migrated, and a Beta background image that only exists in an unattributed old shared library may need to be uploaded again. Beta's overview-card migration writes a Beta-specific order key, so returning to an older package later does not automatically restore a previous Beta card order.
- **Updates are manual:** the Beta never auto-upgrades itself and never calls `/upgrade/ui` or performs kernel UI upgrades. Panel update queries/indicators are not enabled for the native gRPC-Web path; check the Pre-release page manually and verify the new `dist.zip.sha256` and `dist-build-info.txt` before replacing files. Never retag or move an existing Release.
- **Rollback:** stop serving the Beta path or remove its files, then serve the previous verified stable `dist/` again (or restore your saved stable files) and verify it against that release's own checksum and build info. Beta's writes stay under Beta-prefixed keys and its own Service Worker scope, so stable settings and the stable Service Worker remain in place; if you no longer need Beta data, remove the Beta scope through your static host and clear Beta site data as needed. Keep the stable v3.32.5 files and checksums unchanged; v3.32.5 remains the Latest release and `releases/latest/download/dist.zip` continues to point to the stable package, not this Beta.

## Known limits

- This is a **pre-release** Beta: it supports only sing-box native gRPC-Web (sing-box 1.14+, `daemon.StartedService`). Mihomo/Clash API, DAE, legacy drivers, and multi-core compatibility are not available.
- Automated verification used isolated local loopback mock servers and a headless browser; real devices, routers, real sing-box kernels, production Clash/DAE deployments, and all real network conditions were not tested. Automated desktop/mobile layout checks passed, but real mobile browser/device behavior was not tested.
- The Beta does not auto-update and has no in-app panel update query for the native gRPC-Web capability; update manually from the Pre-release assets. It never calls `/upgrade/ui`.
- The local WASM aggregation has the input bounds listed above and falls back to TypeScript outside those bounds. Performance depends on the device and record count; no performance guarantee is made for all devices.
- Same-origin trials share origin-level browser storage; old Clash/Mihomo/DAE backends and old connection history are not migrated. Old stable settings and Service Worker state are preserved by Beta, but a Beta background that lives only in an unattributed old shared library may need to be re-uploaded.
- The Beta is for trial use with a separate path or origin and is not a drop-in replacement for the stable v3.32.5 multi-core release.

## Documentation and license

- Release notes: [docs/release-notes.md](docs/release-notes.md)
- Migration and old-link mapping: [docs/migration-plan.md](docs/migration-plan.md)
- License: NodeKeep is distributed under the **MIT License**. The upstream copyright notice and full MIT text (`Copyright 2024 Zephyruso`) are preserved verbatim in [LICENSE](LICENSE) and bundled as `dist/LICENSE`.
- Third-party notices: [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md), bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: [Zephyruso/zashboard](https://github.com/Zephyruso/zashboard). NodeKeep keeps the original MIT license text and third-party notices and does not publish a hosted site, GitHub Pages deployment, or container image.
