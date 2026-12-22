#!/bin/bash
# build-wasm.sh OUT.wasm: the binding as an optimised module. Needs the target wasm32-unknown-unknown, and uses
# Binaryen's wasm-opt if there is one.
set -euo pipefail
mkdir -p "$(dirname "$1")"
out=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../binding"
target=${CARGO_TARGET_DIR:-$PWD/target}
# No path of the machine it was built on.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$(realpath ../..)=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
cargo build --release --locked --target wasm32-unknown-unknown
built=$target/wasm32-unknown-unknown/release/yeoul_wasm.wasm
if command -v wasm-opt >/dev/null; then
    wasm-opt "${WASM_OPT:--O3}" --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals --enable-multivalue --enable-reference-types --strip-debug --strip-producers \
        "$built" -o "$out"
else
    cp "$built" "$out"
fi
wc -c "$out"
