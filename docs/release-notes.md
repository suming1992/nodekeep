# NodeKeep 3.32.1

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Use the dashboard Setup form (or the backend manager's Add backend dialog) to enter the backend address and API secret. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend on the Setup form. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend on the Setup form.

## What's new in 3.32.1

- Fixed mobile Settings subpage back navigation: after opening a Settings category, leaving Settings for another page, and entering a Settings category directly, pressing Back or using browser back could return to the wrong page (for example, Proxies). Leaving Settings or clearing the section now resets the mobile entry marker, and stale, cancelled, or redirected category navigations no longer set it.
- The Settings page Back button, browser history back, and touch right-swipe back now return to the Settings index; rapid taps and repeated back actions stay in Settings without landing on an unrelated page.
- Product code change is limited to `src/composables/use-settings-section.ts`; this release adds only version 3.32.1 and these release notes alongside that fix. No other product, visual, data, or performance changes are included. Existing settings, backends, import/export formats, and legacy paths remain compatible.

## Verification and known limits

- Deterministic navigation regression cases for the reported flow improved from 1/4 on 3.32.0 to 4/4 on this fix, covering stale entry, cancelled navigation, redirected navigation, and normal back behavior.
- Automated mobile 390x844 viewport checks confirmed that the page Back button, browser back, and touch right-swipe all return to the Settings index; rapid taps and repeated back actions stayed in Settings. Desktop Settings categories and main routes were regression-checked, and steady-state screenshots showed no visual regressions beyond dynamic data and sub-pixel anti-aliasing.
- Same-profile rollback checks (3.32.0 -> 3.32.1 -> 3.32.0) restored the previous behavior while keeping saved settings intact.
- Known limits: mobile UI verification uses a headless browser viewport and touch-event emulation, not physical devices; rapid switching between Settings categories and jumping to another route mid-swipe remain untested.

## Updates and manual installation

- The official 3.32.1 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades. Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries.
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
