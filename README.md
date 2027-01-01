# NodeKeep

<p align="center">
  <img src="./app-rust/b/web/icons/pwa-512x512.png" alt="NodeKeep Logo" width="112" height="112">
</p>

<p align="center"><strong>sing-box 1.14+ native gRPC-Web dashboard (Rust edition, v4.0.6)</strong></p>

> **Important compatibility notice:** **NodeKeep v4.0.6 supports only the sing-box 1.14+ native gRPC-Web API** (`daemon.StartedService`). Mihomo/Clash API, sing-box Clash compatibility, and DAE are **not** supported.
>
> - **Using Mihomo, the Clash API, or DAE?** Stay on **[NodeKeep v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5)** ([direct `dist.zip`](https://github.com/suming1992/nodekeep/releases/download/v3.32.5/dist.zip)). The v4.0.6 archive is named `nodekeep-dist.zip`, so the legacy `releases/latest/download/dist.zip` URL now returns `404`. Pin any `external-ui-url` or script to `https://github.com/suming1992/nodekeep/releases/download/v3.32.5/dist.zip`.

NodeKeep is a self-hostable web dashboard for the **sing-box 1.14+ native gRPC-Web API** (`daemon.StartedService`). Version `4.0.6` is the full Rust/WASM edition of NodeKeep, continuing the MIT-licensed fork of [zashboard](https://github.com/Zephyruso/zashboard) by Zephyruso.

## What's new in v4.0.6

Clicking or tapping a question mark inside a label now only shows the explanation. It no longer activates the labeled control: focus does not move to the control, the switch next to **Auto-import from URL** is not toggled, and the explanation stays open. This applies to **Secondary path (optional)** in the backend form, to **IP info API**, **GeoIP country database URL**, **GeoIP ASN database URL** and **Disable pull to refresh** in Settings, and to **Auto-import from URL** in **Dashboard settings**. We tested this with simulated touch and mouse only.

If you clicked or tapped the question mark next to **Auto-import from URL** in v4.0.5 or earlier, the switch may have been turned on. We confirmed on v4.0.5 that clicking the question mark turns the switch on and saves it. Upgrading does not turn it off. Open **Dashboard settings** and turn it off if you do not need it. We did not test what the switch does while it is on.

Known issues: in **Log settings**, clicking the question mark with a mouse closes its explanation (this was already the case in earlier versions). If you upgrade directly from v3.32.5, search history, group expand states and group filters are not carried over. Importing an export from v4.0.0 to v4.0.2 changes the default column order to upload-first; the same happens if you arrange the columns back to the old default and then export and import. Both match v4.0.5.

After upgrading from any version, including v4.0.0, v4.0.1, v4.0.2, v4.0.3, v4.0.4 and v4.0.5, you may need to refresh the dashboard once or twice. If the offline script cannot start, the dashboard may not open offline. It still opens from your server while you are online. Reconnect and refresh once.

## Quick start

To let sing-box download and serve NodeKeep, skip to [Option B](#option-b-let-sing-box-host-nodekeep). To serve NodeKeep yourself, follow these steps and use [Option A](#option-a-serve-nodekeep-yourself).

1. **Download** `nodekeep-dist.zip`, `nodekeep-dist.zip.sha256`, and `dist-build-info.txt` from [v4.0.6](https://github.com/suming1992/nodekeep/releases/tag/v4.0.6).
2. **Verify** the SHA-256 checksum of `nodekeep-dist.zip` against `nodekeep-dist.zip.sha256`.
3. **Extract** `nodekeep-dist.zip` and serve the entire `dist/` folder over HTTP/HTTPS (do not open `index.html` via `file://`).
4. **Connect** by opening the dashboard URL, filling out the **Setup** form with your sing-box 1.14+ `api` service address and secret, and clicking **Submit**.

## Download and verification

- Latest release (**v4.0.6**): <https://github.com/suming1992/nodekeep/releases/tag/v4.0.6>
- Direct assets (Latest): [nodekeep-dist.zip](https://github.com/suming1992/nodekeep/releases/latest/download/nodekeep-dist.zip) | [nodekeep-dist.zip.sha256](https://github.com/suming1992/nodekeep/releases/latest/download/nodekeep-dist.zip.sha256) | [dist-build-info.txt](https://github.com/suming1992/nodekeep/releases/latest/download/dist-build-info.txt)
- Legacy multi-core release (**v3.32.5**, for Mihomo / Clash API / DAE): [Release page](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5) | [Pinned `dist.zip`](https://github.com/suming1992/nodekeep/releases/download/v3.32.5/dist.zip)
- All releases: <https://github.com/suming1992/nodekeep/releases>
- The v4.0.6 ZIP stores 242 files without compression. The archive is about 10.2 MB and the extracted files total about 10.2 MB.

### First visit

| v4.0.6 files | With gzip | Uncompressed |
|---|---:|---:|
| App code | about 630 KB | about 1.8 MB |
| App code and eight stylesheets | about 681 KB | about 2.0 MB |
| Background service worker script | about 39 KB | about 135 KB |
| Background offline cache (22 files) | about 1.2 MB | about 2.6 MB |

App code includes `boot.js`, `dashboard.js` and `dashboard_bg.wasm`. The second row includes the first. Where offline caching is enabled, the browser downloads one service worker script and fetches the app code and styles again along with the entry page, icons and manifest. Those 22 files form the offline cache.

We measured each file separately with gzip at level 9. Actual traffic depends on caching, server compression and network overhead. Fonts and globe assets load on demand. Enable gzip or Brotli for JavaScript, WebAssembly and CSS to speed up the first visit.

Verify the downloaded archive before extracting:

```powershell
# Windows (PowerShell)
Get-FileHash .\nodekeep-dist.zip -Algorithm SHA256
Get-Content .\nodekeep-dist.zip.sha256
Get-Content .\dist-build-info.txt
```

```bash
# macOS
shasum -a 256 -c nodekeep-dist.zip.sha256
cat dist-build-info.txt
```

```bash
# Linux
sha256sum -c nodekeep-dist.zip.sha256
cat dist-build-info.txt
```

Confirm that `nodekeep-dist.zip`'s SHA-256 matches the single line in `nodekeep-dist.zip.sha256`, and check `dist-build-info.txt` for version `4.0.6` and the matching source commit and checksums. After extracting, verify that `dist/LICENSE` and `dist/THIRD_PARTY_NOTICES.md` are present.

Supported browsers: Chrome 111+, Firefox 128+, Safari 16.4+. We have not tested v4.0.6 on a real iPhone, on real tablets (including wide-screen touch), on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection. Do not place real API secrets in URLs, shared configs, or bookmarks.

## Connect sing-box native gRPC-Web

### 1. Configure the sing-box API service

Choose one of the following sing-box 1.14+ `api` services. Replace `<your-api-secret>` with a strong, unique secret. The examples listen on `127.0.0.1` for local access only. For another device on a trusted LAN, set `listen` to the server's LAN IP or `0.0.0.0` (all IPv4 interfaces). Restrict access with a firewall, use TLS to protect the secret in transit, and never expose the API to untrusted networks.

The legacy `clash_api` controller also commonly uses port `9090`. If you run both services on the same address, give them different ports to avoid a bind conflict.

#### Option A. Serve NodeKeep yourself

If the dashboard and API differ in scheme, host, or port, the browser makes cross-origin requests. Limit `access_control_allow_origin` to the exact dashboard origins you use, without paths. This example serves `dist/` separately on port 8080.

```json
{
  "services": [
    {
      "type": "api",
      "tag": "api",
      "listen": "127.0.0.1",
      "listen_port": 9090,
      "secret": "<your-api-secret>",
      "access_control_allow_origin": [
        "http://127.0.0.1:8080"
      ],
      "access_control_allow_private_network": false
    }
  ]
}
```

Replace `http://127.0.0.1:8080` with the exact dashboard origin you use (adjusting scheme, host, and port if different). If the dashboard uses HTTPS while sing-box listens on HTTP loopback, configure TLS or local access according to your browser's mixed-content and private-network rules.

#### Option B. Let sing-box host NodeKeep

Use the native API service's `dashboard.download_url`. Leave the legacy `clash_api.external_ui_download_url` setting untouched.

```json
{
  "services": [
    {
      "type": "api",
      "tag": "api",
      "listen": "127.0.0.1",
      "listen_port": 9090,
      "secret": "<your-api-secret>",
      "dashboard": {
        "enabled": true,
        "path": "nodekeep",
        "download_url": "https://github.com/suming1992/nodekeep/releases/latest/download/nodekeep-dist.zip",
        "update_interval": "1d"
      }
    }
  ]
}
```

Start sing-box and open `http://127.0.0.1:9090/dashboard/` locally or `http://<server-IP>:<port>/dashboard/` from another device after enabling LAN access. Use the same scheme, host, and port for the API in **Setup**. Same-origin requests need no CORS entry. In sing-box 1.14.12, omitting `access_control_allow_origin` defaults to `*` for cross-origin requests.

The following behavior comes from the [sing-box 1.14.12 API documentation](https://github.com/SagerNet/sing-box/blob/v1.14.12/docs/configuration/service/api.md) and [dashboard source](https://github.com/SagerNet/sing-box/blob/v1.14.12/service/api/dashboard.go). We have not tested downloading NodeKeep directly from GitHub through sing-box or deploying it on a router.

- **First download.** Choose a new, empty `dashboard.path`. A relative path resolves from the sing-box working directory. Give the account running sing-box write access to the dashboard directory and its parent directory. If the directory contains files but no readable `.etag`, sing-box serves those files as-is and skips downloads and automatic updates.
- **Version.** The example follows the latest release. To pin v4.0.6, set `download_url` to <https://github.com/suming1992/nodekeep/releases/download/v4.0.6/nodekeep-dist.zip>.
- **GitHub access.** If sing-box cannot reach GitHub directly, add `"http_client": {"detour": "<outbound-tag>"}` inside `dashboard`, using the tag of an outbound that can reach GitHub.
- **Failed download.** The next attempt is scheduled one `update_interval` (default `1d`) from the start of the failed attempt. Restarting sing-box retries immediately if the directory is missing or empty, or if a managed update is already due.
- **Changing the URL.** Restart sing-box after changing `download_url` for the new URL to take effect. For a managed installation, sing-box schedules the next check from the modification time of `.etag`. Changing `download_url` alone does not force an immediate download. Wait for the next check or restart with a new, empty `path`.

### 2. First-visit Setup form

1. Open your self-hosted URL or the sing-box `/dashboard/` URL. If no backend is saved yet, the **Setup** form appears.
2. Fill in the fields for **sing-box gRPC**:
   - **Protocol**: `HTTP` or `HTTPS`
   - **Host**: defaults to `127.0.0.1` (the device running the browser). From another device, enter the sing-box server's LAN IP or domain name without the protocol or port.
   - **Port**: numeric port from 1 to 65535 (for example `9090`)
   - **Secondary path (optional)**: reverse-proxy path starting with `/` (leave blank if unused)
   - **Label**: optional display name
   - **Password**: the `secret` from your sing-box `api` config
3. You can change **Panel language** (`English` or Simplified Chinese) on the **Setup** screen.
4. Click **Submit** to connect.

### 3. Manage backends

To switch, reorder, add, edit, or delete backends later, open the backend selector menu or go to **Settings -> Backend**, then click **Manage backends**:

- Click **Add backend** to add another sing-box gRPC-Web endpoint and click **Save**.
- Use the edit or delete buttons on each row (**Edit backend** / **Delete backend**) or drag the handle to reorder.
- Deleting the last backend returns you to **Setup**.

### 4. Common connection errors

- **Password / Wrong password**: the backend rejected the credentials. Re-enter the exact `secret` from your sing-box config and click **Save** or **Retry**.
- **Unreachable (browser offline)**: check your device network connection.
- **Unreachable (backend unreachable)**: for cross-origin requests, check that any configured `access_control_allow_origin` list includes the exact dashboard scheme, host, and port without a path. Also confirm host, port, protocol, and that sing-box 1.14+ is running.
- **Timed out**: the backend did not respond in time; verify reachability, firewall rules, or reverse-proxy timeouts.
- **Protocol mismatch**: the server responded, but it is not the sing-box native gRPC-Web API, or **Secondary path (optional)** is wrong. Legacy Clash/Mihomo/DAE endpoints are not supported.

## Upgrading from v4.0.5, v4.0.4, v4.0.3, v4.0.2, v4.0.1, v4.0.0, beta.14, or v3.32.5

Serve `dist/` from the same protocol, host, port, and directory path so existing browser settings carry over automatically without clearing site data (backends, passwords, language, theme, background image, and icon settings are preserved in place; old data is not modified).

Deployment requirements:

- **Replace the whole directory at once.** Prepare the extracted files in a staging folder and swap the entire `dist/` directory in a single step.
- **Missing scripts must return HTTP 404.** Do not rewrite missing script requests to `index.html`; serve `index.html` only for directory URLs (such as `/panel/`).
- **Do not let a proxy rewrite HTML.** Proxies that inject scripts or modify HTML break integrity checks and prevent the browser from switching to the new version.
- Allow revalidation for `index.html` and the service worker scripts so browsers can pick up updates.

After replacing files online:

1. Open the dashboard while online. Where offline caching is enabled, allow time for the 22 files to download in the background.
2. Refresh 1 to 2 times (wait 2 to 3 seconds between refreshes rather than rapid-refreshing).
3. If you use the Earth view, download the city database once (~62 MB). The previous database (~130 MB) remains in browser storage and is not automatically removed.
4. When installed as an app, click the **Refresh** button in **Settings** once to update to the new version (when offline, it reloads).

## Rollback

Keep your complete previous verified directory (`v4.0.5`, `v4.0.4`, `v4.0.3`, `v4.0.2`, `v4.0.1`, `v4.0.0`, `beta.14`, or `v3.32.5`) before upgrading.

- Replace the entire directory with the previous verified package in one step.
- **Do not clear browser site data.** Your previous backends, passwords, and settings remain intact, though changes made in the Rust edition are not written back to `beta.14` or `v3.32.5`.
- Refresh while online, then check which version opens offline before relying on it.

## Known limitations

- The first open after replacing files may still show the old version until the background download finishes; wait a few seconds and refresh 1 to 2 times.
- If you upgraded from `v3.32.5` to `v4.0.0` or later and later roll back to `beta.14`, you may see `beta.14` online after refreshing but still open the newer version offline. The `beta.14` service worker does not take over the other script name.
- Plain HTTP LAN addresses do not enable offline caching; simply refresh after swapping files.
- Open tabs from a previous version may fail to load on-demand assets (such as Earth) after a swap or rollback; refresh those tabs.
- New connections may take up to about 0.25 seconds to appear. A filtered batch disconnect can miss connections that are not yet visible.
- When GeoIP information is shown and a search or quick exclusion is active, batch disconnect is disabled while the GeoIP databases download. It becomes available again when the download succeeds or fails, even if the list is paused. If the download fails, GeoIP-based exclusions stop working, so those connections appear in the list and a batch disconnect closes them too.
- With no filters active, disconnecting all connections while the list is paused also closes connections that arrived during the pause.
- After reconnecting, unpaused logs reflect what the backend resends.

For additional edge cases and offline switching details, see [docs/offline-switch.md](docs/offline-switch.md).

## Build and source history

The [Rust application](app-rust/b/README.md#display) draws the overview charts and handles themes, wallpaper, visible-time checks and login fields. The boot module still removes credentials from the address before loading the application and can display recovery instructions if loading fails. See the [local display checks](tools/tests/browser/README.md#display-comparison) for the isolated comparison procedure.

Edit the eight dashboard stylesheets in [styles.rs](tools/src/bin/nk-dashboard/styles.rs). Find the output filename and change the CSS inside its Rust raw string. Preserve the line endings. Commit your edit and run the package and verify commands below in order. Cargo rebuilds the tool and writes static CSS files. The browser loads them through the existing links and imports.

The current dashboard is built from [app-rust/b](app-rust/b/README.md). For a local verification archive, use a clean checkout with Git, Rust 1.101.0 with the wasm32-unknown-unknown target, wasm-bindgen 0.2.130 and cached dependencies for both app-rust/b and tools. Set `NODEKEEP_FONT_ARCHIVE` to the original v4.0.0-beta.14 `dist.zip` for its pinned fonts. From the repository root, run the following commands with a new output directory outside the checkout.

```sh
out=$(mktemp -d)/dashboard
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package "$out"
cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- verify "$out"
```

CI runs the Rust source policy to check the repository, stable version, license, notices and release notes. It also checks that all eight data tests passed. The manual build checks the checkout before the font download. Only that download step receives the explicit GitHub token. The packager verifies the archive digest before extraction.

Local archives are for verification only. See the [release process](docs/release-process.md) for the official build and checks. Reviewers independently download all three assets and compare their hashes and bytes with the approved originals using system tools.

The [Vue source and its tests](https://github.com/suming1992/nodekeep/tree/a10d6f5e3af456ac2321056fed8ca3863d852722) remain in Git history and on the vue-legacy branch. For Mihomo or the Clash API, stay on the [v3.32.5 tag](https://github.com/suming1992/nodekeep/tree/v3.32.5).

## Fonts, third-party notices, and license

NodeKeep is released under the **MIT License** ([LICENSE](LICENSE), Copyright 2024 Zephyruso) and continues the fork of [zashboard](https://github.com/Zephyruso/zashboard).

- Bundled fonts: MiSans, Sarasa UI SC, Fira Sans, and flag fonts. PingFang is **not** bundled (it is used only if installed on your device).
- Full license texts and third-party attributions are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (also bundled as `dist/THIRD_PARTY_NOTICES.md` and `dist/THIRD_PARTY_NOTICES.txt`), and can be opened from **Settings -> General -> About -> Licenses and third-party notices**.
