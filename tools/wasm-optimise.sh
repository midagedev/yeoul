#!/bin/bash
# wasm-optimise.sh IN OUT: runs Binaryen's wasm-opt on a module of tools/wasm-build.sh.
#
# rattle-wasm compiles each small function of the library as a function of its own, so inlining matters more than
# anything else here, and more of it than wasm-opt does by default. WASM_OPT is the program (default: wasm-opt).
set -eu
features=()
for it in bulk-memory bulk-memory-opt sign-ext nontrapping-float-to-int simd mutable-globals multivalue \
  reference-types tail-call threads extended-const; do
  features+=("--enable-$it")
done
exec "${WASM_OPT:-wasm-opt}" "${features[@]}" -O3 --always-inline-max-function-size=60 \
  --flexible-inline-max-function-size=200 --one-caller-inline-max-function-size=2000 --inline-functions-with-loops \
  "$1" -o "$2"
