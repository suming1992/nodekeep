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
case "$out" in /*) ;; *) out="$(pwd)/$out" ;; esac
case "$target_dir" in /*) ;; *) target_dir="$(pwd)/$target_dir" ;; esac
check_lock
if [ "$("$bindgen" --version)" != 'wasm-bindgen 0.2.130' ]; then
    printf '%s\n' 'Set WASM_BINDGEN to the existing wasm-bindgen 0.2.130 executable.' >&2
    exit 1
fi
check_lock
case "${NODEKEEP_A_INLINE:-0}" in
    0) set -- -p samples -p globe ;;
    1) set -- -p samples --features inline-globe ;;
    *) printf '%s\n' 'NODEKEEP_A_INLINE must be 0 or 1.' >&2; exit 1 ;;
esac
cargo build --manifest-path "$root/Cargo.toml" --offline --locked --release \
    --target wasm32-unknown-unknown --target-dir "$target_dir" "$@"
mkdir -p "$out/pkg" "$out/globe"
check_lock
"$bindgen" --target web --no-typescript --out-dir "$out/pkg" \
    "$target_dir/wasm32-unknown-unknown/release/samples.wasm"
if [ "${NODEKEEP_A_INLINE:-0}" = 0 ]; then
    check_lock
    "$bindgen" --target web --no-typescript --out-dir "$out/globe" \
        "$target_dir/wasm32-unknown-unknown/release/globe.wasm"
fi
cp "$root/web/"* "$out/"
earth="$root/../../src/assets/images/earth"
cp "$earth/earth-day.webp" "$earth/earth-night.webp" "$earth/earth-surface.webp" "$out/globe/"
