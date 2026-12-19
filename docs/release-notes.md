# NodeKeep 3.32.3

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Use the dashboard Setup form (or the backend manager's Add backend dialog) to enter the backend address and API secret. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend on the Setup form. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend on the Setup form.

## What's new in 3.32.3

- Fixed sing-box native gRPC connection speed display: each connection's download and upload speeds are now calculated directly from its latest sampled downlink/uplink values for the 1-second status interval (negative values clamped to 0), instead of comparing adjacent snapshots of the whole connections list. Unrelated connection creation, closure, reset, or group-switch events no longer clear active connection or proxy-group speeds; true zero-traffic samples, connection close, reset, and group or backend switches clear speeds correctly. The Mihomo/Clash path keeps its existing delta-based behavior.
- Scope is limited to `src/assembly/connections.ts`, `src/assembly/driver/singbox.ts`, `src/assembly/driver/types.ts`, and `test/m3-regression.mjs` (+52/-6), plus `package.json` version 3.32.3 and these release notes. Existing settings, backends, import/export formats, stored preferences, and legacy paths remain compatible; the existing own-Releases update mechanism is unchanged.
- No other product, visual, data, or performance changes are included.

## Verification and known limits

- Independent isolated functional verification passed 14/14 scenarios, covering unrelated connection creation/closure during sustained download, true zero-traffic samples, close/reset/reconnect, group and backend switches, multi-connection aggregation, Clash regression, negative deltas, empty lists, duplicate IDs, and out-of-order timestamps; the baseline reproduced the unintended speed reset before the fix.
- Existing checks passed: unit tests 524/524 (brand, panel-update, version-compare, cache-order); type-check; production build; M3 source regression desktop 94/94 and mobile 93/93; M3 dist regression desktop 89/89 and mobile 88/88.
- Known limits: verification used isolated loopback mock services and a headless browser, not physical devices or real sing-box/Mihomo kernels. If the server omits an explicit zero-delta UPDATE during idle after a burst, the connection's last sampled rate persists until an explicit zero UPDATE, CLOSED, or reset; multiple updates for the same connection inside one 100ms batch use the last sample (normal 1-second subscription avoids this).

## Updates and manual installation

- The official 3.32.3 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades. Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries.
- To update, download the newer `dist.zip` from this repository's Releases, verify its checksum and build info, then replace or serve the extracted `dist/` (or point the core's `external-ui-url` at the verified release asset).
- This fork does not publish a hosted site, GitHub Pages site, or container image; updates are manual.

## Migration and rollback

- Migration notes and old-link mapping are in `docs/migration-plan.md` in the repository.
- Keep the previous verified release files for rollback. To roll back a manual static deployment, serve the previous verified `dist/` again and verify it against that version's own checksum and manifest information (file counts and hashes are version-specific).
- Do not retag or move an existing Release; if a defect is found after publishing, release a new patch version instead.

## License and attribution

- NodeKeep is distributed under the MIT License. The upstream copyright notice and full MIT text from Zephyruso are preserved verbatim in `LICENSE` and bundled as `dist/LICENSE`.
- Third-party notices are preserved in `public/THIRD_PARTY_NOTICES.md` and bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: https://github.com/Zephyruso/zashboard
