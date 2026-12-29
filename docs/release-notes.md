> **Supports sing-box 1.14+ native gRPC-Web API only** (no Mihomo/Clash API, sing-box Clash compatibility, or DAE).
>
> **Using Mihomo or Clash API?** Stay on **[NodeKeep v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5)** ([direct `dist.zip`](https://github.com/suming1992/nodekeep/releases/download/v3.32.5/dist.zip)). The v4.0.0 archive is named `nodekeep-dist.zip`, so the legacy `releases/latest/download/dist.zip` URL now returns `404`. Pin any `external-ui-url` or script to the `v3.32.5` URL above.
>
> **Verification status:** Tested locally on an Apple Silicon Mac against official sing-box 1.14.12 (logs, connections/closing, proxy switching, latency tests, reconnect, and upgrade/rollback from `beta.14` and `v3.32.5`). UI checked in Microsoft Edge, macOS Safari, and iPhone Simulator. Not yet tested on a real iPhone, Windows, Android, Firefox, mobile landscape, phone home-screen installation, or remote/public proxy nodes.

## What changed

- **NodeKeep v4.0.0** ships the full Rust/WASM edition as `nodekeep-dist.zip` (about 9.8 MB archive stored uncompressed, 9.7 MB extracted; final sizes follow the published package). Existing backends, passwords, language, theme, background, and icon settings carry over automatically without clearing browser data.
- Log messages, search, and exports no longer include terminal color codes (ANSI escape sequences), and log type filtering works properly.
- Shows offline state with the last updated timestamp instead of "Connected" while LAN backends keep working; prompts and auto-reconnects after ~15 s when a backend stops responding.
- For installed apps, clicking the **Refresh** button once updates to the new version (reloads when offline).
- Removed the initial loading/dark-mode flash and the "Back to Vue" switch.
- Bundles MiSans, Sarasa UI SC, Fira Sans, and flag fonts (PingFang is not bundled); notices are under **Settings -> General -> About -> Licenses and third-party notices**.

## Before switching

- Replace the entire `dist/` directory at once, keep missing scripts returning HTTP 404, and do not let proxies rewrite HTML.
- After switching online, wait a few seconds and refresh 1 to 2 times (do not clear site data).
- In the **Earth** view, download the city database once (~62 MB); the old database (~130 MB) stays in browser storage.
- Keep your previous verified directory for rollback (changes made in `v4.0.0` are not written back to older versions).

NodeKeep is based on [zashboard](https://github.com/Zephyruso/zashboard) by Zephyruso (MIT License).
