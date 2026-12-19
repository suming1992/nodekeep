# NodeKeep

<p align="center">
  <img src="./public/pwa-512x512.png" alt="NodeKeep Logo" width="112" height="112">
</p>

<p align="center"><strong>Multi-core proxy dashboard for Mihomo and sing-box</strong></p>

<p align="center"><strong>Latest stable release: <a href="https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip">Download dist.zip</a></strong> | <a href="https://github.com/suming1992/nodekeep/releases/latest">GitHub Releases</a> | <a href="https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip.sha256">SHA-256</a> | <a href="https://github.com/suming1992/nodekeep/releases/latest/download/dist-build-info.txt">Build info</a></p>

NodeKeep is a modern web dashboard for **Mihomo** and **sing-box**, offering proxy groups, rules, connections, logs, and settings in a clean, self-hostable static UI. NodeKeep is the renamed continuation of the zashboard fork by Zephyruso (MIT): NodeKeep is the only product name, while existing UI translations, storage keys, import/export formats, and legacy compatibility paths are preserved.

- **Mihomo**: connect through the Clash API.
- **sing-box**: use either the **sing-box Clash API** or the **native gRPC-Web API** (sing-box 1.14+, `daemon.StartedService`).
- The backend form also offers a `dae` backend type. Only static GitHub Release packages are published; there is **no hosted site, GitHub Pages deployment, or container image**.

> **4.0.0-beta.1 development branch.** This branch connects through native sing-box gRPC-Web only. Use the [native sing-box configuration](#sing-box-native-grpc-web-api-sing-box-114), serve the Beta on its own path, and enter the native API address in Setup. When using a setup URL, specify type=singbox-grpc explicitly. The release links and multi-core examples below describe the stable series.

## Quick Start

1. Download `dist.zip` from the direct link at the top of this page (or from [GitHub Releases](https://github.com/suming1992/nodekeep/releases/latest)), together with the matching `dist.zip.sha256` and `dist-build-info.txt`.
2. Verify `dist.zip`: macOS `shasum -a 256 dist.zip`; Linux `sha256sum dist.zip`; Windows PowerShell `Get-FileHash .\dist.zip -Algorithm SHA256`. Compare the result with the single-line `dist.zip.sha256` and the fields in `dist-build-info.txt` (see [Download and Verification](#download-and-verification) for the current checksum table and build-info fields).
3. Extract `dist.zip` and serve the extracted `dist/` directory over HTTP (root or subpath). Do not open it through `file://`; use a supported browser (Chrome 111+, Firefox 128+, Safari 16.4+).
4. On first visit with no saved backend, NodeKeep shows the **Setup** form. Choose **Backend type** (`Clash API` for Mihomo or the sing-box Clash API, or `sing-box gRPC` for the native sing-box gRPC-Web API on sing-box 1.14+), set **Protocol**, **Host**, **Port**, optional **Secondary path** and **Label**, enter a non-empty secret in **Password**, and click **Submit**. Never put real secrets in URLs or bookmarks.
5. To add or manage backends later, open the backend selector menu from the Proxies toolbar or **Settings -> Backend** and choose **Manage backends** (or **Add backend** when no backend is saved). In the backend manager, click **Add backend** to create another backend, use the pencil icon (**Edit backend**) to edit an entry, or the trash icon to delete one. The **Setup** page also shows **Manage backends** once a backend is saved.
6. Updates are manual: download and verify the new `dist.zip` from GitHub Releases, then replace or re-serve `dist/`. The official 3.32.0 build enables a query-only own-Releases update indicator; NodeKeep never auto-upgrades, never triggers kernel UI upgrades (`/upgrade/ui`), and never falls back to upstream releases.

## Download and Verification

- Latest stable release: **[GitHub Releases / Latest](https://github.com/suming1992/nodekeep/releases/latest)**
- Current stable release **v3.32.0**: [Release page](https://github.com/suming1992/nodekeep/releases/tag/v3.32.0)
- Direct assets: [dist.zip](https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip) - [dist.zip.sha256](https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip.sha256) - [dist-build-info.txt](https://github.com/suming1992/nodekeep/releases/latest/download/dist-build-info.txt)

**Checksums for the current stable release v3.32.0** (for later releases, use the `dist.zip.sha256` and `dist-build-info.txt` from that release):

| File | Size | SHA-256 |
| --- | ---: | --- |
| `dist.zip` | 9,847,417 bytes | `c7dd8df232f39b6eed30b17a44e8271bc2b2ecf81c5fa790c22ab5a919551e85` |
| `dist.zip.sha256` | 75 bytes | `3cb595a8957342b7da32a76092edd787699be2b273099dd0f9263d2fb3874575` |
| `dist-build-info.txt` | 673 bytes | `3bc5411d41da8dd6e0a51b81541ebfd41ee92c89985710dd411da7bdd6da4677` |

Verification commands:

```powershell
# PowerShell (Windows)
Get-FileHash .\dist.zip -Algorithm SHA256
Get-Content .\dist.zip.sha256
Get-Content .\dist-build-info.txt
```

```bash
# macOS
shasum -a 256 dist.zip
cat dist.zip.sha256
cat dist-build-info.txt
```

```bash
# Linux
sha256sum dist.zip
cat dist.zip.sha256
cat dist-build-info.txt
```

- `dist.zip.sha256` must contain exactly one line `<64 lowercase hex chars>  dist.zip`, matching the actual SHA-256 of `dist.zip`.
- `dist-build-info.txt` is bound to that release package: verify `package_name=nodekeep`, `version`, `checkout_head`/`short_sha`, `dist_file_count`, `license_sha256`, `third_party_notices_sha256`, `dist_manifest_sha256`, `dist_zip_sha256`, and `distributable=true`. For v3.32.0: 324 files, `checkout_head=1f1c7057bbbfd67cf32c668e0ccba66d0c6f0cf8`, `distributable=true`.
- Serve `dist/` with any static HTTP server; root and subpath hosting both work with relative asset paths. Never open HTML directly through `file://`.
- API secrets stay in local browser storage when entered in the **Password** field; never put real secrets in URLs, shared configurations, or bookmarks.
- After extraction, verify `dist/LICENSE` and `dist/THIRD_PARTY_NOTICES.md` inside the package.

## Connect a Backend (Actual UI Options)

On first visit with no saved backend, NodeKeep shows the **Setup** form. After a backend is saved, open the backend selector menu from the Proxies toolbar or **Settings -> Backend** and choose **Manage backends** or **Add backend**; in the backend manager, click **Add backend**, use the pencil icon (**Edit backend**) to edit a backend, or use the trash icon to remove it. **Settings -> Backend** (**Backend settings**) shows the current backend and core operations.

The **Backend type** control offers `Clash API`, `sing-box gRPC`, and `dae`. The form fields are **Protocol** (`HTTP` or `HTTPS`), **Host**, **Port**, optional **Secondary path**, **Label**, and **Password**. The three supported core paths are:

| Access path | Backend type | UI hint | Loopback example (host:port) | Password field |
| --- | --- | --- | --- | --- |
| Mihomo (Clash API) | `Clash API` | Works with Mihomo and sing-box Clash API | `127.0.0.1:9090` (HTTP) | `<your-api-secret>` |
| sing-box (Clash API) | `Clash API` | Works with Mihomo and sing-box Clash API | `127.0.0.1:9090` (HTTP; use your actual `external_controller`) | `<your-api-secret>` |
| sing-box (native gRPC-Web API) | `sing-box gRPC` | Native sing-box gRPC-Web API (supports optional path and secret) | `127.0.0.1:18080` (HTTP; use your actual `api` service port) | `<your-api-secret>` |

- Examples bind to loopback (`127.0.0.1`) and use the non-empty secret placeholder `<your-api-secret>`. Use your own host, port, protocol, and a non-empty secret; do not expose an unauthenticated API to untrusted networks.
- Set `Secondary path` only when the core or reverse proxy actually uses a path prefix.
- The `dae` backend type keeps its own authentication mode and is not detailed here.

### Mihomo (Clash API)

Configure Mihomo's Clash API (example on loopback with a non-empty placeholder secret):

```yaml
external-controller: 127.0.0.1:9090
secret: "<your-api-secret>"
external-ui: ui
external-ui-url: https://github.com/suming1992/nodekeep/releases/latest/download/dist.zip
```

On the **Setup** form (or in the **Add backend** / **Edit backend** dialog), select **`Clash API`**, protocol `HTTP`, host `127.0.0.1`, port `9090`, and enter the same non-empty secret (`<your-api-secret>` placeholder). If your Mihomo build cannot install the Release asset directly from `external-ui-url`, place the extracted `dist/` in the core UI directory or serve it statically and point the core UI path there. Do not commit or share a real secret.

### sing-box (Clash API)

Enable the Clash API in your sing-box configuration (loopback listener with a non-empty placeholder secret):

```json
{
  "experimental": {
    "clash_api": {
      "external_controller": "127.0.0.1:9090",
      "secret": "<your-api-secret>"
    }
  }
}
```

On the **Setup** form (or in the **Add backend** / **Edit backend** dialog), select **`Clash API`** (the Clash API compatibility entry point, **not** `sing-box gRPC`), protocol `HTTP`, host `127.0.0.1`, port matching `external_controller` (example `9090`), and password `<your-api-secret>`. The header should identify the backend as sing-box; this path uses the Clash API compatibility interface.

### sing-box Native gRPC-Web API (sing-box 1.14+)

Enable an `api` service in sing-box 1.14+ (loopback listener, non-empty placeholder secret, and a restricted dashboard origin):

```json
{
  "services": [
    {
      "type": "api",
      "tag": "api",
      "listen": "127.0.0.1",
      "listen_port": 18080,
      "secret": "<your-api-secret>",
      "access_control_allow_origin": ["http://127.0.0.1:<dashboard-port>"]
    }
  ]
}
```

On the **Setup** form (or in the **Add backend** / **Edit backend** dialog), select **`sing-box gRPC`**, protocol `HTTP`, host `127.0.0.1`, port `18080` (use your actual `listen_port`), and password `<your-api-secret>`. Fill the optional **Secondary path** only if the core is configured with a path prefix. After connecting, the UI displays `API v4` or the matching native API version.

Keep `listen` on loopback, use a non-empty random secret, and restrict `access_control_allow_origin` to the actual dashboard origin. Never expose the API to untrusted networks. If the dashboard is served over HTTPS while the core only listens on HTTP loopback, configure TLS or local HTTP access according to your browser's mixed-content/private-network policy.

## Manual Updates and Version Indicator

- The official 3.32.0 release build enables a **query-only own-Releases** version indicator: it requests only `https://api.github.com/repos/suming1992/nodekeep/releases/latest` and shows an indicator only when a newer stable release with a `dist.zip` asset is confirmed. It never auto-upgrades, never triggers kernel UI upgrades (never calls `/upgrade/ui`), and never falls back to upstream zashboard releases.
- Source builds without `VITE_NODEKEEP_UPDATE=nodekeep` keep panel update checks disabled and send no release queries. Unreachable, non-2xx, invalid, unparsable-tag, older/equivalent, or missing-asset responses never prompt.
- To update manually, download the new `dist.zip` from this repository's Releases, verify `dist.zip.sha256` and `dist-build-info.txt` as described above, then extract and replace/re-serve `dist/` (or point your core's `external-ui-url` at the verified release asset). Nothing automatically replaces files or upgrades the core.
- References: [docs/migration-plan.md](docs/migration-plan.md) (update source and compatibility notes), [docs/release-notes.md](docs/release-notes.md) (current release notes), [docs/release-process.md](docs/release-process.md) (release and artifact verification process).

## Migrating from zashboard

NodeKeep 3.32.0 is the renamed continuation of the zashboard fork. The repository was renamed in place from `suming1992/zashboard` to `suming1992/nodekeep` (repository ID and history preserved; old links normally redirect to the new repository; historical tags and Releases are kept for audit).

- **Back up first**: Before changing your deployment or clearing anything, back up your settings (export them if available or save the relevant browser storage) and record each backend's connection details (backend type, protocol, host, port, secondary path, password/secret) separately in a secure place. **Do not clear site data directly**: clearing browser site data or Service Worker storage can delete saved settings and backends.
- Saved backends, settings, storage keys, import/export formats, and legacy paths remain compatible. If you reused an old site origin, refresh and confirm the Service Worker/PWA precache switched to the NodeKeep build; if old branding or icons remain after your backup, clear the old Service Worker/site data, reload, and restore or re-enter your saved settings and backends from the backup.
- Update old `external-ui-url` values or bookmarks from the previous repository name to the NodeKeep Release page or verified asset URLs.
- Keep the previous verified `dist/` or `dist.zip` for rollback. Verify rollback files against that older version's own manifest and checksums (file counts and hashes are version-specific). Do not retag/move old tags or reuse the 3.32.0 checksums for another version.
- Full old-link mapping, compatibility boundaries, and rollback steps: [docs/migration-plan.md](docs/migration-plan.md).

## Common Parameters (Legacy URL Query Compatibility)

> Do not share or bookmark URLs containing real backend secrets. Prefer entering secrets in the **Setup** form or backend manager. The URL parameters below exist only for legacy reuse and integration compatibility.

Secret-free example on loopback (do not put a real secret in a shared URL): `http://127.0.0.1:9090/#/setup?hostname=127.0.0.1&port=9090`

| Parameter | Description |
| --- | --- |
| `protocol` | `http` or `https`; defaults to the current page protocol. Legacy `http`/`https` flags are still accepted, with `protocol` taking precedence. |
| `hostname` | Backend host (IP or domain); loopback example `127.0.0.1`. |
| `port` | Backend port; example `9090` (Clash API) or `18080` (sing-box native API). |
| `secondaryPath` | Optional secondary path prefix; empty by default. |
| `secret` | Legacy password parameter; for real use, enter a non-empty secret in the **Password** field instead of passing it in a URL. |
| `type` | Backend type: `clash` (default; Clash API for Mihomo and sing-box Clash API), `singbox` or `singbox-grpc` (native sing-box gRPC-Web API), `dae`. |
| `label` | Optional backend display label. |
| `disableUpgradeCore` | Set to `1` (or legacy value `core`) to hide the core upgrade entry. |
| `disableTunMode` | Set to `1` (or legacy value `tun`) to hide the TUN toggle. |
| `username` | Used only by the `dae` password-auth mode. |

### Automatic Same-Origin Backend Connection

When no backend is saved and the URL does not provide `hostname`, NodeKeep tries to connect to the Clash API at the current page origin (same protocol, host, and port). URL `protocol` and `port` do not change that address; other parameters (`secondaryPath`, `label`, `type`, `disableUpgradeCore`, `disableTunMode`) still apply and are saved with the detected backend.

If same-origin probing fails, the legacy loopback fallback probe to `http://127.0.0.1:9090` without a secret is kept only for backward compatibility. For real deployments, configure a non-empty secret and enter it in the **Setup** form or backend manager so an unauthenticated API is not exposed. Editing or submitting the form during detection cancels automatic connection; saved backends and explicit URL backend parameters are not overridden by auto-detection.

## Browser and Deployment Requirements

- Supported browsers: Chrome 111+, Firefox 128+, Safari 16.4+; jailbroken iOS 16.4 is not supported.
- Supports static hosting at a root path or subpath and PWA "Add to Home Screen"; UI settings are stored in local browser storage.
- No container image is published. The repository `Dockerfile` is for local builds only:

```bash
docker build -t nodekeep .
docker run -d -p 80:80 nodekeep
```

## Tips

- Drag connection rows with the left mouse button; right-click to copy cell content.
- Right-click node or node-group cards to run latency tests.
- Proxy group order follows the GLOBAL group (config file order); adjust the GLOBAL group order to customize it.

## License and Attribution

- NodeKeep is distributed under the **MIT License**. The upstream copyright notice and full MIT text (`Copyright 2024 Zephyruso`) are preserved verbatim in [LICENSE](LICENSE) and included in release packages as `dist/LICENSE`.
- Third-party notices are preserved in [public/THIRD_PARTY_NOTICES.md](public/THIRD_PARTY_NOTICES.md) and included as `dist/THIRD_PARTY_NOTICES.md`.
- Upstream project: [Zephyruso/zashboard](https://github.com/Zephyruso/zashboard). NodeKeep is the renamed continuation of that fork and keeps the original MIT license text and third-party notices.
- Migration plan: [docs/migration-plan.md](docs/migration-plan.md) - Release notes: [docs/release-notes.md](docs/release-notes.md) - Release process: [docs/release-process.md](docs/release-process.md)
