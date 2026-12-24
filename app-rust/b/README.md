# NodeKeep Rust application skeleton

The first-stage application shell uses Leptos 0.8.23 in CSR mode. It serves five
main pages and `#/setup`. The overview mounts the Rust Canvas traffic chart.
The app owns its sing-box streams and keeps their data while views are mounted
and released. This shell shows up to 100 visible connections and 100 newest
logs. The log state retains up to 1,000 messages.

## Build

Run from the repository root with Rust 1.100.1, `wasm32-unknown-unknown`, cached
dependencies and an existing `wasm-bindgen 0.2.130` executable. Use a new output
directory for a clean independent build.

```sh
mkdir -p /path/to/site/vue
cp -R /path/to/beta14-dist/. /path/to/site/vue/
WASM_BINDGEN=/path/to/wasm-bindgen \
  NODEKEEP_VUE_PATH=../vue/ sh app-rust/b/build.sh /path/to/site/rust
python3 -m http.server 8766 --bind 127.0.0.1 --directory /path/to/site
```

Check `/Users/apple/nodekeep-verify/86/MEASURING.lock` before builds, tests and
browser launches. Set `CARGO_TARGET_DIR` to direct Cargo output elsewhere.
Serve beta.14 at `/vue/` and Rust at `/rust/` as sibling directories on the
same origin. Open `http://127.0.0.1:8766/rust/`. Use trailing slashes or
redirect directory requests to the trailing-slash URL. The sibling layout
also works under a common path prefix.

`NODEKEEP_VUE_PATH` is a build-time setting for the Vue return links in the
navigation and recovery screen. Its default is `../vue/`. The browser
resolves it relative to the Rust page, including when opened at `index.html`.
The build accepts same-origin relative paths only. For example, set
`NODEKEEP_VUE_PATH='../vue/#/proxies'` to return to that Vue route directly.

Each app's service worker must be scoped to its own directory. A beta.14
worker registered at the root or another shared parent can apply its
navigation fallback to a nested Rust URL. Nested deployments are unsupported.
For a local coexistence test, use a fresh browser profile or an origin without
that parent registration.

## State and storage

- The shell accepts a sing-box HTTP(S) URL and an optional token. It opens one
  socket each for groups, status, connections and logs. Failed authentication
  requests new credentials. Network interruptions retry with a backoff.
- The browser stores the backend records, selected backend, language, theme
  and import markers under `nodekeep-rust-b/preferences-v1`. Each token stays
  with its backend record. On reload or a new tab, the selected record connects
  automatically. An authentication failure leaves the connection stopped.
  A saved address that fails validation remains available in the connection
  form for repair and stays disconnected.
- The connection form keeps a saved token when the address is unchanged and
  the masked field is empty. Use **Clear saved token** to remove it. Deleting a
  backend removes its stored record. If it was selected, the first remaining
  record becomes active.
- Explicit import reads the supported language, theme and sing-box profiles
  from beta.14 or its supported inherited keys. It pairs each token with its
  own record, skips malformed values and keeps existing Rust profiles. B
  stores the imported values in its own preference record.
- Development and acceptance profiles that imported old settings with a local
  build at `e47b3e2` or earlier should clear only
  `nodekeep-rust-b/preferences-v1` and import again. Those builds could save an
  ambiguous address in a form identical to a valid address. Keep the Vue
  storage keys. The first external release already validates on import.
- A service worker can install on HTTPS or trusted loopback. It uses the Rust
  application path as its scope and incorporates that scope in its cache
  names. Packaging embeds SHA-256 checksums of the rendered HTML and every
  release asset in the worker. The worker verifies the responses, caches the
  assets, and writes the verified HTML last before activating. While an update
  fails or is in progress, navigation keeps serving the installed HTML.
  Reopening the app checks for updates again. Serve `sw.js` without a long
  cache lifetime and publish it after the matching HTML and versioned assets.
- The worker keeps verified releases and the legacy Rust cache so open tabs
  can load the exact asset URLs in their original pages. Available storage
  remains subject to browser quota and eviction. The old worker used before
  `e47b3e2` and by `e47b3e2` needs to receive and activate the new script before
  it can provide verified offline updates. On a first visit before any
  install, the origin supplies the entry. On ordinary HTTP the app runs
  online without a service worker.
- The PWA manifest resolves its start URL and scope to the Rust directory. Its
  effective app ID defaults to that start URL, so sibling Vue and prefixed Rust
  deployments have their own identities.

The chart publishes `data-chart-canvas`, `data-chart-timer`,
`data-chart-observer` and `data-chart-listeners` on `<html>`. Each counter is
zero after leaving the overview. Product proxy operations, all settings and
connection details are later migration work.
