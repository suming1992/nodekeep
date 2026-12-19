# NodeKeep 3.32.4

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Use the dashboard Setup form (or the backend manager's Add backend dialog) to enter the backend address and API secret. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend on the Setup form. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend on the Setup form.

## What's new in 3.32.4

- Fixed connection data synchronization when pausing and resuming the connection list: while paused, the displayed active connection list, history view, and speeds stay frozen while incoming updates are buffered; resuming now reconciles the views immediately with the latest state even when no new event arrives.
- Native sing-box gRPC zero-speed updates received during pause clear the displayed speeds on resume; connections closed during pause move from the active list into history without missing or duplicate entries. Clash/Mihomo paused frames merge and resume with the adjacent-snapshot speed calculation and backfill connections that disappeared during pause. Batches over 500 closed connections retain the latest 500 in actual closing order without duplicates (including when a same-batch snapshot reports closures in reverse order), and reset or backend/driver switches clear paused cached state so stale events do not leak into the new view.
- Scope is limited to `src/assembly/connections.ts`, `test/m3-regression.mjs`, `package.json` version 3.32.4, and these release notes. No other product, visual, UDP/QUIC classification, or speed-algorithm changes are included. Existing settings, backends, import/export formats, stored preferences, and legacy paths remain compatible.

## Verification and known limits

- Independent isolated verification reproduced the baseline issues (3/3 initial cases and 1/1 reverse-ordered closing-order case) and passed 8/8 initial control scenarios plus 5/5 rework controls, covering native gRPC zero-speed and CLOSED reconciliation, repeated pause/resume cycles, multi-batch closures without misses or duplicates, over-500 closed batches retaining the latest 500 in actual closing order (including reverse-ordered same-batch closures, cross-batch interleaving, and replayed closure events after eviction), history aggregation, reset during pause, Clash/Mihomo paused-frame merge and adjacent-snapshot speed, and same-ID and cross-driver backend switches with zero stale leakage.
- Existing checks passed: unit tests 524/524; type-check; production build; M3 source desktop 101/101 and mobile 100/100, dist desktop 95/95 and mobile 94/94; M1 (source 48/48, dist 50/50, desktop only) and M2 (source desktop/mobile 53/53 each, dist desktop/mobile 49/49 each) results were reused from the prior validated commit because the rework changed only explicit closing order and did not touch those paths.
- Known limits: M1 was run without the mobile option; verification used isolated loopback mocks and a headless browser, not physical devices, routers, or real sing-box/Mihomo kernels; manual pixel-level visual comparison and separate `m3-compat`/`--native-failures` runs were not performed. During pause, the closed-connections persistence batch is recorded immediately while the history tab UI stays frozen; the top download/upload totals still update during pause (existing semantics; only list, history view, and group speeds are frozen). Deduplication of replayed closed IDs relies on the existing sing-box driver `CLOSED_MEMORY=2000` window; beyond 2000 entries, re-sent old closure IDs are an existing driver boundary, not introduced by this release.

## Updates and manual installation

- The official 3.32.4 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades. Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries.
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
