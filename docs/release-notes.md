# NodeKeep 3.32.2

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Use the dashboard Setup form (or the backend manager's Add backend dialog) to enter the backend address and API secret. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend on the Setup form. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend on the Setup form.

## What's new in 3.32.2

- Removed the old website link from the Settings panel and the first-visit Setup page; these surfaces now show only the NodeKeep tagline next to the logo.
- Removed the `homepage` field from the brand configuration (`src/config/brand.ts`). The GitHub repository link (`suming1992/nodekeep`) and the existing query-only own-Releases update mechanism are unchanged. There is still no one-click update, no automatic upgrade, and no kernel UI upgrade request.
- Updated the brand unit test and migration documentation references to match. No other product, visual, data, or performance changes are included.
- Existing settings, backends, import/export formats, stored preferences, and legacy paths remain compatible.

## Verification and known limits

- Patch scope is limited to five files: the Settings panel, first-visit Setup page, brand configuration, brand test, and migration plan. This release also updates `package.json` to version 3.32.2 and these release notes. The source tree and the official build contain zero references to the removed website domain.
- GitHub Actions Verify NodeKeep runs the existing package identity, license, release-selftest, type-check, official build, unit tests, M1-M3/m3-compat mock regressions, archive validation, and artifact packaging checks; the verified artifact is bound to the final main commit and version 3.32.2.
- Known limits: the removal affects displayed links and brand metadata only; no hosted website is launched or used for downloads or hosting.

## Updates and manual installation

- The official 3.32.2 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades. Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries.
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
