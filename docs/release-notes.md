# NodeKeep 3.32.5

NodeKeep is the renamed continuation of this fork of zashboard by Zephyruso (MIT). It keeps both Mihomo (Clash API) and sing-box support, including sing-box Clash API backends and the native gRPC-Web API service.

## Download and use

1. Download `dist.zip` from this repository's GitHub Releases.
2. Verify `dist.zip` against `dist.zip.sha256` and the build metadata in `dist-build-info.txt` before use.
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP with a static web server; then open the served URL.
4. Use the dashboard Setup form (or the backend manager's Add backend dialog) to enter the backend address and API secret. Do not pass real secrets in URLs or shared bookmarks.

For sing-box 1.14+, run an API service bound to loopback with a random secret and restrict `access_control_allow_origin` to the dashboard origin; then add a sing-box backend on the Setup form. For Mihomo / Clash API, configure the Clash API endpoint and secret and add the backend on the Setup form.

## What's new in 3.32.5

- **UDP idle detection**: idle UDP connection disconnection is now based on the last observed real traffic instead of only the connection creation time. This covers sing-box native gRPC, Clash/Mihomo, and DAE backends, including DAE auto-disconnect compatibility and updated localized hint text; active traffic, TCP connections, backend switches, and reconnects are not falsely disconnected.
- **sing-box QUIC label**: the sing-box connection list now uses the protocol reported by the backend to mark UDP connections as QUIC only when that protocol is `quic`. UDP DNS on port 53 or UDP port 443 without QUIC protocol evidence is no longer mislabeled as QUIC; TCP port 443 and Clash/Mihomo behavior are unchanged.
- **Stream speed reset**: when a sing-box connection stream ends, enters retry/backoff, or hits a fatal error, connection and proxy-group speeds are cleared instead of lingering; when the status stream ends, only the overview speed is cleared (an unavailable traffic flag alone does not mean the stream ended). Clash disconnects also clear old speeds without a reconnect first-packet spike; normal silence, unrelated connection events, and explicit zero updates do not clear speeds incorrectly; backend switches and reconnects avoid duplicate history entries.
- Scope: candidate changes span 16 files (+1014/-96) covering the three fixes, a new UDP idle helper, DAE/sing-box/Clash adapters, four-language hint text (en/ru/zh/zh-tw), regression tests, and DAE mock-server support; this release also updates `package.json` to version 3.32.5 and these release notes. No other product, visual, or unrelated optimization changes are included; existing settings, backends, import/export formats, stored preferences, and legacy paths remain compatible.

## Verification and known limits

- Independent isolated verification reproduced the baseline issues (3/3 UDP idle, 5/5 QUIC label, 6/6 stream speed) and passed the patched controls: 31/31 UDP idle checks (including DAE compatibility and distribution end-to-end), 30/30 QUIC label checks (white-box and distribution end-to-end), and stream-speed probes 11/11 and 7/7; earlier controls were re-run with no regressions.
- Existing checks passed: unit tests 524/524; type-check; production build; M1 source 48/48 and dist 50/50 (desktop only; reused for later increments); M2 source desktop/mobile 53/53 each and dist desktop/mobile 49/49 each (reused for later increments); final M3 source desktop/mobile 160/159 and dist desktop/mobile 153/152, with earlier increments at 123/122/117/116 and 129/128/123/122.
- Known limits: verification used isolated loopback mocks and a headless browser, not physical devices, real routers, or real kernel network conditions; long-duration wall-clock timers and M1 mobile were not tested. Clash backlog frames can produce high instantaneous rates. If a UDP disconnect request succeeds but the backend does not remove the connection, and that situation is observed repeatedly, automatic retries stop; if the request is rejected, retries remain possible. QUIC labeling relies on the protocol string reported by sing-box (empty or non-matching values remain UDP). For stream health, an omitted zero update does not falsely clear speed; a status disconnect clears speeds without changing connection status.

## Updates and manual installation

- The official 3.32.5 release build enables a query-only panel update indicator limited to this repository's latest GitHub Release metadata (never upstream zashboard releases). It shows an indicator only when a confirmed newer stable release provides a `dist.zip` asset; it never performs automatic upgrades and never triggers kernel UI upgrades. Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no panel update/release queries.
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
