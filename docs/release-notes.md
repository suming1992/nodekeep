# NodeKeep 4.0.0-beta.2

NodeKeep is the MIT-licensed continuation of this fork of zashboard by Zephyruso. **4.0.0-beta.2 is a GitHub Pre-release for trial use (`prerelease=true`, `make_latest=false`).** The stable, Latest release remains **NodeKeep v3.32.5**; this Beta does not replace the v3 series for existing users.

## Pre-release download and verification

1. Download `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt` from the `v4.0.0-beta.2` GitHub Pre-release.
2. Verify `dist.zip` against `dist.zip.sha256` (one line: `<64 lowercase hex characters>  dist.zip`) and check every field in `dist-build-info.txt` (`package_name=nodekeep`, `version=4.0.0-beta.2`, source commit, file count, license/notices/manifest/zip hashes, `distribution_channel=prerelease`).
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server. Do not open it through `file://`. Supported browsers: Chrome 111+, Firefox 128+, Safari 16.4+.
4. This Pre-release is published strictly with `prerelease=true` and `make_latest=false`. It is not marked Latest. The `releases/latest` endpoint and `releases/latest/download/dist.zip` continue to point to the stable **v3.32.5** release.

## What's new in 4.0.0-beta.2

- **Proxy-group card upload speed:** proxy group cards now display both download speed and upload speed on the right side of the header (desktop and mobile) via the shared `ProxyGroupSpeed` component. Both totals are computed locally by the bundled Rust/WASM module (`src/helper/proxy-group-aggregation.wasm`, SHA-256 `82ee3ccecf71bafd187af71f45d2d06b762e09a1a901284a7bfc5e58933c47d8`, normalized to git mode `100644`) with the equivalent TypeScript fallback.
- **Inherited from 4.0.0-beta.1:**
  - **sing-box native gRPC-Web only:** supports the sing-box native gRPC-Web API (sing-box 1.14+, `daemon.StartedService`). Mihomo/Clash API, sing-box Clash API compatibility, DAE, and legacy multi-core drivers are removed. Configure a native sing-box gRPC-Web backend in Setup and specify `type=singbox-grpc` explicitly when using a setup URL. Never put secrets in URLs or bookmarks.
  - **Local Rust/WASM aggregation with TypeScript fallback:** runs completely locally in the browser with no external requests, no telemetry, and no cross-origin isolation headers. Falls back to the equivalent TypeScript implementation if missing, blocked, failing validation/compilation, or outside its bounds (32,768 active connections, chain length 64, 262,144 chain entries, 16 MiB memory, non-finite/negative speeds).
  - **Trial isolation:** Beta settings use `nodekeep-beta/` prefixed local storage keys and Beta-scoped IndexedDB/cache names, and register `nodekeep-beta-sw.js` in its own directory scope without removing stable settings, stores, caches, or Service Worker.

## Trial boundaries: same-origin subpath and independent origin

- Serve the Beta on its own independent subpath (for example `https://example.test/beta/`) or on a completely separate origin. Do not overwrite the stable dashboard's files or deploy the Beta as an in-place upgrade over the stable path; keep the stable v3.32.5 package intact for rollback.
- A same-origin subpath trial keeps Beta keys, IndexedDB/cache names, and Service Worker scope separate from the stable UI, but browser localStorage and IndexedDB are still shared at the origin level and are not a security boundary. Use an independent origin or browser profile if you need completely independent state.
- Old Clash/Mihomo/DAE backends are rejected and not used. Old connection history is not migrated. A Beta background image that only exists in an unattributed old shared library may need to be re-uploaded. Beta's overview-card migration writes a Beta-specific order key, so returning to an older package later does not automatically restore a previous Beta card order.
- On a shared origin, compatible native sing-box backend/settings entries may be inherited initially; stable keys, stable IndexedDB data, and the stable Service Worker remain intact after Beta use and reset.

## Known limits

- Pre-release only: the Beta supports only sing-box native gRPC-Web. Mihomo/Clash API, DAE, legacy drivers, and multi-core compatibility are not available.
- Updates are manual: the Beta never auto-upgrades and never calls `/upgrade/ui` or performs kernel UI upgrades. Panel update queries/indicators are not enabled for the native gRPC-Web capability; check the Pre-release page manually and verify new assets before replacing files.
- Proxy-group download and upload speed aggregation is local to the browser. The WASM module has the input bounds above and falls back to TypeScript outside them; performance depends on the device and record count, and no performance guarantee is made for all devices.
- The Beta is for trial use with a separate path or origin; it is not a drop-in replacement for the stable v3.32.5 multi-core release.

## Rollback

- **Source baseline rollback point:** `57475b4` (`57475b4859c0041e7f3713e1fec95578cdca2d91`, `rust-beta` prior to proxy-group upload speed).
- Keep the previous verified stable v3.32.5 files (or your saved stable package) for rollback. Verify any rollback package against that release's own checksum and build info; file counts and hashes are version-specific.
- To roll back, stop serving the Beta path or remove its files, then serve the previous verified stable `dist/` again at the stable path or origin. Preserve browser localStorage and the stable Service Worker. Do not clear all site data on a shared origin, since that also removes stable data.
- Do not retag or move an existing Release. **v3.32.5** remains the Latest stable release and `releases/latest/download/dist.zip` continues to point to the stable package, not this Beta. If a defect is found, publish a new version instead of moving existing tags.

## License and attribution

- NodeKeep is distributed under the MIT License. The upstream copyright notice and full MIT text from Zephyruso are preserved verbatim in `LICENSE` and bundled as `dist/LICENSE`.
- Third-party notices are preserved in `public/THIRD_PARTY_NOTICES.md` and bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: https://github.com/Zephyruso/zashboard
