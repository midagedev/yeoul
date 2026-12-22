#!/bin/bash
# build-wasm.sh OUT.wasm: the binding as an optimised module. Needs the target wasm32-unknown-unknown, and uses
# Binaryen's wasm-opt if there is one.
set -euo pipefail
cd "$(dirname "$0")/../binding"
out=$(realpath -m "$1")
target=${CARGO_TARGET_DIR:-$PWD/target}
# No path of the machine it was built on.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$(realpath ../..)=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
cargo build --release --locked --target wasm32-unknown-unknown
built=$target/wasm32-unknown-unknown/release/rattle_vt_web.wasm
if command -v wasm-opt >/dev/null; then
    wasm-opt "${WASM_OPT:--O3}" --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        --enable-mutable-globals --enable-multivalue --enable-reference-types --strip-debug --strip-producers \
        "$built" -o "$out"
else
    cp "$built" "$out"
fi
wc -c "$out"
