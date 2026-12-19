# NodeKeep 4.0.0-beta.1

NodeKeep is the MIT-licensed continuation of this fork of zashboard by Zephyruso. **4.0.0-beta.1 is a GitHub Pre-release for trial use.** The stable, Latest release remains **NodeKeep v3.32.5**; this Beta does not replace the v3 series for existing users.

## Pre-release download and verification

1. Download `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt` from the `v4.0.0-beta.1` GitHub Pre-release.
2. Verify `dist.zip` against `dist.zip.sha256` (one line: `<64 lowercase hex characters>  dist.zip`) and check every field in `dist-build-info.txt` (`package_name=nodekeep`, `version=4.0.0-beta.1`, source commit, file count, license/notices/manifest/zip hashes).
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server. Do not open it through `file://`. Supported browsers: Chrome 111+, Firefox 128+, Safari 16.4+.
4. This Pre-release is published with `prerelease=true` and is not marked Latest. The `releases/latest` endpoint and `releases/latest/download/dist.zip` continue to point to the stable v3.32.5 release.

## What's new in 4.0.0-beta.1

- **sing-box native gRPC-Web only:** the Beta supports the sing-box native gRPC-Web API (sing-box 1.14+, `daemon.StartedService`). Mihomo/Clash API, sing-box Clash API compatibility, DAE, and legacy multi-core drivers are removed. Old Clash/Mihomo/DAE backend entries are rejected and not used; configure a native sing-box gRPC-Web backend in Setup and specify `type=singbox-grpc` explicitly when using a setup URL. Never put secrets in URLs or bookmarks.
- **Local Rust/WASM proxy-group download speed aggregation with TypeScript fallback:** proxy-group download speed totals are computed locally in the browser by a small bundled Rust-compiled WebAssembly module (`dist/assets/proxy-group-aggregation-*.wasm`). It performs no external requests, sends no telemetry, needs no cross-origin isolation headers, and works on static hosts without a special WASM MIME mapping. If the module is missing, blocked, fails validation/compilation, or receives inputs beyond its bounds (32,768 active connections, chain length 64, 262,144 chain entries, 16 MiB memory, non-finite/negative speeds), aggregation falls back to the equivalent TypeScript implementation and the UI continues to work.
- **Trial isolation:** Beta settings use `nodekeep-beta/` prefixed local storage keys and Beta-scoped IndexedDB/cache names, and the Beta registers its own `nodekeep-beta-sw.js` Service Worker in its own directory scope. It only manages its own Service Worker and does not remove stable settings, stable IndexedDB stores, stable caches, or a stable Service Worker. Compatible native sing-box backend/settings entries may be inherited on first use on a shared origin; resetting Beta settings records `nodekeep-beta/reset` and stops inheritance without deleting stable keys.

## Trial boundaries: same-origin subpath and independent origin

- Serve the Beta on its own independent subpath (for example `https://example.test/beta/`) or on a completely separate origin. Do not overwrite the stable dashboard's files or deploy the Beta as an in-place upgrade over the stable path; keep the stable v3.32.5 package intact for rollback.
- A same-origin subpath trial keeps Beta keys, IndexedDB/cache names, and Service Worker scope separate from the stable UI, but browser localStorage and IndexedDB are still shared at the origin level and are not a security boundary. Use an independent origin or browser profile if you need completely independent state.
- Old Clash/Mihomo/DAE backends are rejected and not used. Old connection history is not migrated. A Beta background image that only exists in an unattributed old shared library may need to be re-uploaded. Beta's overview-card migration writes a Beta-specific order key, so returning to an older package later does not automatically restore a previous Beta card order.
- On a shared origin, compatible native sing-box backend/settings entries may be inherited initially; stable keys, stable IndexedDB data, and the stable Service Worker remain intact after Beta use and reset.

## Known limits

- Pre-release only: the Beta supports only sing-box native gRPC-Web. Mihomo/Clash API, DAE, legacy drivers, and multi-core compatibility are not available.
- Automated verification used isolated local loopback mock servers and a headless browser; real devices, routers, real sing-box kernels, and all real network conditions were not tested. Automated desktop/mobile layout checks passed, but real mobile browser/device behavior was not tested.
- Updates are manual: the Beta never auto-upgrades and never calls `/upgrade/ui` or performs kernel UI upgrades. Panel update queries/indicators are not enabled for the native gRPC-Web capability; check the Pre-release page manually and verify new assets before replacing files.
- Proxy-group download speed aggregation is local to the browser. The WASM module has the input bounds above and falls back to TypeScript outside them; performance depends on the device and record count, and no performance guarantee is made for all devices.
- The Beta is for trial use with a separate path or origin; it is not a drop-in replacement for the stable v3.32.5 multi-core release.

## Rollback

- Keep the previous verified stable v3.32.5 files (or your saved stable package) for rollback. Verify any rollback package against that release's own checksum and build info; file counts and hashes are version-specific.
- To roll back, stop serving the Beta path or remove its files, then serve the previous verified stable `dist/` again at the stable path or origin. Beta writes stay under Beta-prefixed keys and its own Service Worker scope, so stable settings and the stable Service Worker remain in place; remove the Beta static path and clear Beta site data as needed.
- Do not retag or move an existing Release. v3.32.5 remains the Latest stable release and `releases/latest/download/dist.zip` continues to point to the stable package, not this Beta. If a defect is found, publish a new version instead of moving existing tags.

## License and attribution

- NodeKeep is distributed under the MIT License. The upstream copyright notice and full MIT text from Zephyruso are preserved verbatim in `LICENSE` and bundled as `dist/LICENSE`.
- Third-party notices are preserved in `public/THIRD_PARTY_NOTICES.md` and bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: https://github.com/Zephyruso/zashboard
