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
WASM_BINDGEN=/path/to/wasm-bindgen sh app-rust/b/build.sh /path/to/site/rust
python3 -m http.server 8766 --bind 127.0.0.1 --directory /path/to/site
```

Check `/Users/apple/nodekeep-verify/86/MEASURING.lock` before builds, tests and
browser launches. Set `CARGO_TARGET_DIR` to direct Cargo output elsewhere.
Open `http://127.0.0.1:8766/rust/`. To exercise the Vue return links, serve the
Vue build at the parent of `/rust/`. Both can use the same origin.

## State and storage

- The shell accepts a sing-box HTTP(S) URL and an optional token. It opens one
  socket each for groups, status, connections and logs. Failed authentication
  requests new credentials. Network interruptions retry with a backoff.
- The browser stores the backend records, selected backend, language, theme
  and import markers under `nodekeep-rust-b/preferences-v1`. Each token stays
  with its backend record. On reload or a new tab, the selected record connects
  automatically. An authentication failure leaves the connection stopped.
- The connection form keeps a saved token when the address is unchanged and
  the masked field is empty. Use **Clear saved token** to remove it. Deleting a
  backend removes its stored record. If it was selected, the first remaining
  record becomes active.
- Explicit import reads the supported language, theme and sing-box profiles
  from beta.14 or its supported inherited keys. It pairs each token with its
  own record, skips malformed values and keeps existing Rust profiles. B
  stores the imported values in its own preference record.
- A service worker can install on HTTPS or trusted loopback. It uses the Rust
  application path as its scope and incorporates that scope in its cache
  names. The build fingerprints the program and style paths. An update
  activates after caching the matching HTML and every program asset. On
  ordinary HTTP the app runs online with no service worker.

The chart publishes `data-chart-canvas`, `data-chart-timer`,
`data-chart-observer` and `data-chart-listeners` on `<html>`. Each counter is
zero after leaving the overview. Product proxy operations, all settings and
connection details are later migration work.
