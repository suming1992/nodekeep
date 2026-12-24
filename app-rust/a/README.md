# NodeKeep Rust prototypes

This workspace contains the five Stage 1 A prototypes. The shell uses Leptos
0.8.23 with `csr`. The globe is a separate Rust → WebGL2 module. It initializes
on first opening `#/globe`. The sample viewer uses synthetic inputs and serves
static files on loopback.

## Build and open

Use Rust 1.100.1, the installed `wasm32-unknown-unknown` target, existing crate
caches, and the wasm-bindgen 0.2.130 executable. Set `WASM_BINDGEN` if it is not
on `PATH`. Run from the repository root.

```sh
WASM_BINDGEN=/absolute/path/to/wasm-bindgen sh app-rust/a/build.sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory app-rust/a/dist
```

Open `http://127.0.0.1:8765/`. Keep the build and browser idle while
`/Users/apple/nodekeep-verify/86/MEASURING.lock` exists. You can specify an output
directory as the argument to `build.sh` and set `CARGO_TARGET_DIR` to keep all
generated files outside the checkout.

Rebuild the size comparison with `NODEKEEP_A_INLINE=1` and a fresh output
directory. That build links the globe into the first WASM and keeps the same
sample routes. The regular build needs neither wasm-split nor wasm-opt.

## Inspect the examples

- `#/globe` loads the day, night and terrain textures licensed by Solar System
  Scope under CC BY 4.0. The build copies the product’s existing derivatives.
  `<html>` exposes the active listeners, observers, timers, scheduled frame,
  bitmaps, textures, buffers, programs and frame counts as `data-globe-*`
  attributes.
  `/?measure-transfer#/globe` adds the optional scene transfer benchmark.
- `#/charts` has the one-minute traffic chart and the fixture-driven Sankey.
  `shell/src/topology.tsv` contains source, rule and the chain in beta.14 input
  order. The diagram publishes the resulting nodes and edges in DOM order.
- `#/sort` uses a dedicated drag handle. Other areas of a row allow ordinary
  touch scrolling. Escape cancels both pointer and keyboard reordering.
- `#/table` displays a moving window of 10,000 fixed-height rows. `data-first`
  and `data-end` report its rendered interval with an exclusive end.
- `#/overlays` exercises nested native dialogs, native select, a popover and a
  tooltip. If the browser lacks Popover API methods, Rust runs the same panel
  with visibility, keyboard dismissal and viewport positioning.

On the shell-owned examples, `data-sample-listeners`, `data-sample-observers`
and `data-sample-timers` on `<html>` return to zero upon leaving. The shell’s
navigation and theme buttons have one listener each for the lifetime of the
sample viewer.
