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
out=${1:-"$root/dist"}
bindgen=${WASM_BINDGEN:-wasm-bindgen}
target_dir=${CARGO_TARGET_DIR:-"$root/target"}
stage=$(mktemp -d)
trap 'rm -rf "$stage"' 0
check_lock
if [ "$("$bindgen" --version)" != 'wasm-bindgen 0.2.130' ]; then
    printf '%s\n' 'Set WASM_BINDGEN to the existing wasm-bindgen 0.2.130 executable.' >&2
    exit 1
fi
check_lock
cargo build --manifest-path "$root/Cargo.toml" --offline --locked --release \
    --target wasm32-unknown-unknown --target-dir "$target_dir"
check_lock
"$bindgen" --target web --no-typescript --out-dir "$stage" \
    "$target_dir/wasm32-unknown-unknown/release/dashboard.wasm"
check_lock
python3 -B "$root/package.py" "$stage" "$out"
