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

## Proxy group aggregation WASM

NodeKeep's `rust/proxy-group-aggregation.rs` is covered by the repository's MIT
license. The WASM is compiled without Cargo, third-party crates, or JS bindings
packages. Its inputs are the NodeKeep source and the precompiled Rust standard
library and runtime support shipped for `wasm32-unknown-unknown`. Rust's
standard library is dual-licensed under Apache-2.0 or MIT, with exceptions and
dependency attributions documented in the accompanying
[`COPYRIGHT-library.html`](licenses/rust-1.100.1/COPYRIGHT-library.html).
The license texts and LLVM exception are included in the same directory.

- Compiler: Rust 1.100.1, commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`,
  host `x86_64-pc-windows-msvc`, LLVM 23.1.5.
- Source: https://github.com/rust-lang/rust/tree/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf
- Compiler archive: https://static.rust-lang.org/dist/2026-11-27/rustc-1.100.1-x86_64-pc-windows-msvc.tar.xz
  (manifest SHA-256 `89d7f3846c892f5c025dfbb8b9a0291895cf51c80441b9e9e4a1139b7218ea6c`).
- Target standard library archive: https://static.rust-lang.org/dist/2026-11-27/rust-std-1.100.1-wasm32-unknown-unknown.tar.xz
  (manifest SHA-256 `8021de8ffd8f11cd1f745fc9ea3cb3f48f6f4de453684aea7fd6e6d75c37a1f1`).
- WASM SHA-256: `1b922a3cbacf63361cb59451faed2de7a2e2e4e4f63489891177c13bd1bb1d6f`.

Rebuild with the pinned compiler and target installed:

```sh
rustc --target wasm32-unknown-unknown --crate-type cdylib --edition 2021 \
  -C opt-level=z -C lto=fat -C panic=abort -C strip=symbols \
  -C link-arg=--max-memory=16777216 rust/proxy-group-aggregation.rs \
  -o src/helper/proxy-group-aggregation.wasm
```
