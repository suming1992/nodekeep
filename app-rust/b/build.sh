#!/bin/sh
set -eu

measuring=/Users/apple/nodekeep-verify/86/MEASURING.lock
check_lock() {
    if [ -e "$measuring" ]; then
        printf '%s\n' "Independent measurement in progress: $measuring" >&2
        exit 75
    fi
}

root=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
NODEKEEP_VERSION=$(node "$root/../../scripts/dashboard-config.mjs" version)
export NODEKEEP_VERSION
out=${1:-"$root/dist"}
bindgen=${WASM_BINDGEN:-wasm-bindgen}
if [ -z "${WASM_BINDGEN:-}" ] && [ -x "$root/target/tools/wasm-bindgen" ]; then
    bindgen="$root/target/tools/wasm-bindgen"
fi
target_dir=${CARGO_TARGET_DIR:-"$root/target"}
case "$target_dir" in /*) ;; *) target_dir="$PWD/$target_dir" ;; esac
stage=$(mktemp -d)
trap 'rm -rf "$stage"' 0
check_lock
if [ "$("$bindgen" --version)" != 'wasm-bindgen 0.2.130' ]; then
    printf '%s\n' 'Set WASM_BINDGEN to the existing wasm-bindgen 0.2.130 executable.' >&2
    exit 1
fi
check_lock
# rustup resolves the pinned toolchain relative to the working directory.
(cd "$root" && cargo build --offline --locked --release \
    --target wasm32-unknown-unknown --target-dir "$target_dir")
check_lock
"$bindgen" --target web --no-typescript --out-dir "$stage" \
    "$target_dir/wasm32-unknown-unknown/release/dashboard.wasm"
check_lock
mkdir -p "$stage/lazy"
(cd "$root" && rustc --edition=2021 --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=s -C lto=fat -C panic=abort globe/lib.rs -o "$stage/lazy/earth.wasm")
check_lock
python3 -B "$root/package.py" "$stage" "$out"
