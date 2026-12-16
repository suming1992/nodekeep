# NodeKeep 3.32.0

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Open the dashboard Settings page and enter the backend address and API secret there. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend in Settings. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend in Settings.

## What's new

- Renamed and rebranded product experience as NodeKeep, with an original NodeKeep logo and icons for light/dark favicons, PWA, Android maskable and iOS touch icons.
- Unified single brand configuration: NodeKeep is the only product name in every language; existing Chinese and other localized interface translations and feature descriptions are preserved.
- Existing storage keys, stored settings, backend configurations, import/export formats and legacy paths remain compatible.
- The official 3.32.0 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades.

## Updates and manual installation

- Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries. The official 3.32.0 release build enables only the read-only own-Releases check described above; no build performs automatic upgrades or kernel UI upgrade requests (`/upgrade/ui`), and the panel never falls back to upstream zashboard releases.
- To update, download the newer `dist.zip` from this repository's Releases, verify its checksum and build info, then replace or serve the extracted `dist/` (or point the core's `external-ui-url` at the verified release asset).
- This fork does not publish a hosted site, GitHub Pages site, or container image; updates are manual.

## Migration and rollback

- Migration notes and old-link mapping are in `docs/migration-plan.md` in the repository.
- Keep the previous verified release files for rollback. To roll back a manual static deployment, serve the previous verified `dist/` again and verify it against that version's own checksum and manifest information (file counts and hashes are version-specific).

## License and attribution

- NodeKeep is distributed under the MIT License. The upstream copyright notice and full MIT text from Zephyruso are preserved verbatim in `LICENSE` and bundled as `dist/LICENSE`.
- Third-party notices are preserved in `public/THIRD_PARTY_NOTICES.md` and bundled as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: https://github.com/Zephyruso/zashboard
