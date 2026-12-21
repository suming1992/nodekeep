# Third-party notices

## Earth textures

The Earth day, night, bump, roughness, and cloud textures in
`src/assets/images/earth/` are resized/combined derivatives of the Solar System
Scope planet textures. `background.jpg` preserves the downloaded 2K stars image.

- Source: https://www.solarsystemscope.com/textures/
- 2K stars source: https://www.solarsystemscope.com/textures/download/2k_stars.jpg
- Creator: Solar System Scope
- License: Creative Commons Attribution 4.0 International (CC BY 4.0)
  https://creativecommons.org/licenses/by/4.0/

The node-material treatment is adapted from the Three.js WebGPU TSL Earth
example (Three.js, MIT License):
https://threejs.org/examples/webgpu_tsl_earth.html

## DB-IP City Lite

The application can download `dbip-city-lite@1.0.16` on explicit user request.
The database is not bundled with this application. It is downloaded into and
queried from the user's browser storage.

- Source: https://www.npmjs.com/package/dbip-city-lite/v/1.0.16
- Data provider: DB-IP.com, https://db-ip.com/db/lite.php
- License: Creative Commons Attribution 4.0 International (CC BY 4.0)
  https://creativecommons.org/licenses/by/4.0/

IP geolocation data provided by DB-IP.com.

## Rust WASM modules

NodeKeep's `rust/proxy-group-aggregation.rs`, `rust/connection-card-sort.rs`,
`rust/active-connection-aggregation.rs`, and `rust/log-card-render.rs` are covered
by the repository's MIT license.
The modules are compiled without Cargo, third-party crates, or JS bindings
packages. Their inputs are the NodeKeep source and the precompiled Rust standard
library and runtime support shipped for `wasm32-unknown-unknown`. Rust's
standard library is dual-licensed under Apache-2.0 or MIT, with exceptions and
dependency attributions documented in the accompanying
[`COPYRIGHT-library.html`](licenses/rust-1.100.1/COPYRIGHT-library.html).
The license texts and LLVM exception are included in the same directory.

- Compiler: Rust 1.100.1, commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`,
  host `aarch64-apple-darwin`, LLVM 23.1.5.
- Source: https://github.com/rust-lang/rust/tree/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf
- Compiler archive: https://static.rust-lang.org/dist/2026-11-27/rustc-1.100.1-aarch64-apple-darwin.tar.xz
  (manifest SHA-256 `48a4996564c1abca4cc127fb6c4a074fa3f30a5a4e28541352410507dd994201`).
- Target standard library archive: https://static.rust-lang.org/dist/2026-11-27/rust-std-1.100.1-wasm32-unknown-unknown.tar.xz
  (manifest SHA-256 `8021de8ffd8f11cd1f745fc9ea3cb3f48f6f4de453684aea7fd6e6d75c37a1f1`).
- Proxy group aggregation WASM SHA-256: `82ee3ccecf71bafd187af71f45d2d06b762e09a1a901284a7bfc5e58933c47d8`.
- Connection card sort WASM SHA-256: `9363b6eb9fb4654b1a37d8f0cfde62c15e6d7a819dad5399970ad4f36e0776f5`.
- Active connection aggregation WASM SHA-256: `2bcfd28ecdecf57fd398c7da8d3a67f66df1ec3719197dcfcf642155d714d741`.
- Log WASM module (log ingestion and buffering, card rendering, filtering, type
  summaries, and export formatting): 45,118 bytes, SHA-256
  `f4c43df19bc8f51ba5fab9836f984dd649ba50aa8628c6e79724700eb95f1540`.
  The headless log core shares its source with the native Cargo crate and adds
  no third-party crates. See [the log core contract](../rust/LOG-CORE-CONTRACT.md).

Rebuild with the pinned compiler and target installed:

```sh
rustc --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
  -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
  -C link-arg=--max-memory=16777216 rust/proxy-group-aggregation.rs \
  -o src/helper/proxy-group-aggregation.wasm

rustc --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
  -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
  -C link-arg=--max-memory=16777216 rust/connection-card-sort.rs \
  -o src/helper/connection-card-sort.wasm
chmod 644 src/helper/connection-card-sort.wasm

rustc --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
  -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
  -C link-arg=--max-memory=16777216 rust/active-connection-aggregation.rs \
  -o src/helper/active-connection-aggregation.wasm
chmod 644 src/helper/active-connection-aggregation.wasm

rustc +1.100.1 --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
  -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
  -C link-arg=--max-memory=16777216 rust/log-card-render.rs \
  -o src/components/logs/log-card-render.wasm
chmod 644 src/components/logs/log-card-render.wasm
```
