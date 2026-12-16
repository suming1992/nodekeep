# NodeKeep

<p align="center">
  <img src="./readme/pc.png" height="300">
  <img src="./readme/mobile.png" height="300">
</p>

NodeKeep is the renamed continuation of this fork of [zashboard](https://github.com/Zephyruso/zashboard) by Zephyruso (MIT). It keeps both **Mihomo (Clash API)** and **sing-box** support, including sing-box Clash API backends and the native gRPC-Web API service (`daemon.StartedService`, sing-box 1.14+).

## Quick start

1. Download `dist.zip` from this repository's [GitHub Releases](https://github.com/suming1992/nodekeep/releases/latest) (migration status and old-link mapping: [docs/migration-plan.md](docs/migration-plan.md)).
2. Verify the download before use: `dist.zip` SHA-256 must match `dist.zip.sha256` and `dist-build-info.txt` (PowerShell: `Get-FileHash -Algorithm SHA256 .\\dist.zip`; Linux/macOS: `sha256sum dist.zip`).
3. Extract `dist.zip` and serve the extracted `dist/` directory with an HTTP static server (relative asset paths support subpath hosting). This repository does not publish a hosted site, GitHub Pages, or a container image.
4. Open the dashboard and add your backend in the **Settings** page. Enter API secrets in the password/secret field; avoid putting real secrets in URLs or shared bookmarks.

### sing-box native API (sing-box 1.14+)

Start sing-box with an `api` service bound to loopback, for example:

```json
"services": [
  {
    "type": "api",
    "tag": "api",
    "listen": "127.0.0.1",
    "listen_port": 18080,
    "secret": "<random-secret>",
    "access_control_allow_origin": ["http://127.0.0.1:<dashboard-port>"]
  }
]
```

Then add a backend of type **sing-box** with host `http://127.0.0.1:18080` and password set to the API `secret`. Keep `listen` on loopback, use a non-empty random secret, and restrict `access_control_allow_origin`; do not expose the API to untrusted networks.

### Mihomo / Clash API

Configure the Clash API (`external-controller` and `secret`), serve `dist/` or set `external-ui-url` to the release zip, then add a backend pointing at `http://<host>:<port>` with the secret in the Settings page.

## Updates

- **Update checks are disabled by default in this build** (`UPDATE.source = 'disabled'`; `VITE_NODEKEEP_UPDATE` unset). NodeKeep sends no panel version/release query on startup, shows no update indicator, performs no automatic UI upgrade, and makes no `/upgrade/ui` request unless you explicitly click the manual upgrade button.
- Optional builds may enable panel update checks with `VITE_NODEKEEP_UPDATE=nodekeep` (not enabled in the default release package). When enabled, NodeKeep queries only its own release metadata (`https://api.github.com/repos/suming1992/nodekeep/releases/latest`) and only shows an update indicator for a confirmed newer stable release that provides a `dist.zip` asset. Unreachable, non-2xx, invalid, older/equivalent, unparsable-tag or missing-asset responses never prompt and never fall back to upstream zashboard.
- Even when an update is indicated, NodeKeep does **not** auto-upgrade or call `/upgrade/ui`. Updates are manual. The separate **Upgrade dashboard** button in Settings (Mihomo-family cores only) is an explicit kernel action that asks the core to download UI from the core's configured `external-ui-url`; the panel cannot verify that target, and sing-box/dae do not support it.
- To update manually, download `dist.zip` from this repository's Releases, verify its SHA-256, and replace/serve the extracted `dist/` (or point your core's `external-ui-url` at the release asset). Release filenames remain `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt`. Details and compatibility notes: [docs/migration-plan.md](docs/migration-plan.md).

## Migrating from zashboard 3.31.0

See [docs/migration-plan.md](docs/migration-plan.md) for the full old-link inventory, stored-settings/PWA compatibility notes, update-source migration, release process, and rollback steps. In short: keep/export your settings, clear stale PWA cache when switching builds, update any `external-ui-url` or bookmarks to NodeKeep release links, and keep the previous verified `dist/` for rollback.

## Requirement

Browser support:

- Chrome 111 (released March 2023)
- Firefox 128 (released July 2024)
- Safari 16.4 (released March 2023)
- Not supported on iOS 16.4 jailbroken version.

## Docker (local build only)

No container image is published. To build and run locally from the included `Dockerfile`:

```bash
docker build -t nodekeep .
docker run -d -p 80:80 nodekeep
```

## Tips

1. The connection table can be dragged with the left mouse button, and right-clicking can copy cell content.
2. Right-clicking on a node / node group card will perform a speedtest for the node / node group.
3. Proxy group sorting follows the node order in the GLOBAL group (configuration file order); override the GLOBAL group order if you need custom ordering.
4. The dashboard supports PWA (Progressive Web App) for an app-like mobile experience via "Add to Home Screen".
5. The dashboard's upgrade button and auto-upgrade functionality require the core's UI download path (e.g. Mihomo's `external-ui-url`) to point at the matching release; otherwise clicking update may install the core's default panel. Check whether your core expects `dist.zip` or an extracted `dist/`.

## URL parameters (legacy compatibility)

> Do not share or bookmark URLs containing a real backend secret; enter secrets in the Settings page whenever possible. URL secret parameters remain supported only for backward compatibility.

Example without a secret: `http://host:port/#/setup?hostname=ipordomain&port=9090`

1. **`protocol`** — `http` or `https`; default is the current page protocol. Legacy `http`/`https` flags remain supported, with `protocol` taking precedence.
2. **`hostname`** — Clash API IP or domain.
3. **`port`** — Clash API port.
4. **`secondaryPath`** — optional base-URL path; default empty.
5. **`secret`** — legacy password parameter; prefer entering it in Settings.
6. **`disableUpgradeCore`** — set `1` to hide the upgrade-core button.
7. **`disableTunMode`** — set `1` to hide the TUN switch.

### Automatic backend connection

When no backends have been saved and `hostname` is not specified in the URL query, NodeKeep tries to connect to the Clash API at the page's origin (same protocol, hostname, and port). This works over HTTP or HTTPS; `protocol` and `port` URL parameters do not change this address. Other URL parameters (`secret`, `label`, `type`, `disableUpgradeCore`, `disableTunMode`) also apply to the detected backend.

For example, with this Mihomo configuration on remote server `192.168.1.1`:

```yaml
external-ui: ui
external-ui-url: https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip
external-controller: 0.0.0.0:9090
secret: ''
```

Opening `http://192.168.1.1:9090/ui` automatically connects to `http://192.168.1.1:9090` and saves the backend if the API probe succeeds. For a secret-protected API, enter the secret in the Settings form (avoid URL secrets in shared links). `http://127.0.0.1:9090` with an empty secret is probed as a fallback, with the same-origin backend taking priority. If a candidate rejects the secret, the form keeps that address so you only need to enter the secret. Editing or submitting the form during detection cancels automatic connection.

Saved backends and explicit URL backend parameters retain their existing behavior. Automatic same-origin detection does not override them.

## License and attribution

- NodeKeep is distributed under the **MIT License**; the upstream copyright notice and full MIT text are preserved verbatim in [LICENSE](LICENSE) (`Copyright 2024 Zephyruso`).
- Third-party notices are preserved in [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md) and included in release archives as `dist/THIRD_PARTY_NOTICES.md`; upstream `LICENSE` is included as `dist/LICENSE`.
- Upstream project: [Zephyruso/zashboard](https://github.com/Zephyruso/zashboard).
- Migration and old-link plan: [docs/migration-plan.md](docs/migration-plan.md). Release process and artifact verification: [docs/release-process.md](docs/release-process.md).
