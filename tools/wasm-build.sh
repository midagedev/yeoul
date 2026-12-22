#!/bin/bash
# wasm-build.sh OUT [OPTION]...: compiles the library and examples/screen.rs to one WebAssembly module, through the
# unofficial backend rattle-wasm and without proofs. The options are rattle-wasm's.
#
# RATTLE_HOME is a prebuilt Rattle distribution (default: /opt/rattle), RATTLE_WASM an unpacked release of
# https://github.com/mikamika06/rattle-wasm for the same Rattle.
set -eu
out=$1
shift
here=$(cd "$(dirname "$0")/.." && pwd)
rattle=${RATTLE_HOME:-/opt/rattle}
toolchain=$rattle/toolchain
library=$toolchain/root/$(sed -n 's/^BIN=//p' "$toolchain/steps/layout")/library
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

first() { ls "$@" 2>/dev/null | head -n 1; }
known=()
for it in core os access global alloc heap std; do
  known+=(--interface "$(first "$library/$it/$it".{rti,interface})")
  known+=(--codegen-interface "$(first "$library/$it/$it".{rtc,codegen-interface})")
done
# step KIND CRATE SUFFIX FILE: one step of the compiler.
step() {
  "$rattle/bin/rattle" "$1" --library-crates core,os,access,heap,global,alloc,std --crate-name "$2" \
    --output "$work/$2.$3" "${known[@]}" "$4"
}
step interface yeoul interface "$here/src/lib.rs"
step codegen-interface yeoul codegen-interface "$here/src/lib.rs"
step mir yeoul rtm "$here/src/lib.rs"
known+=(--interface "$work/yeoul.interface" --codegen-interface "$work/yeoul.codegen-interface")
step mir screen rtm "$here/examples/screen.rs"
"$RATTLE_WASM/bin/rattle-wasm" --crate-name screen --output "$out" "$@" \
  "$RATTLE_WASM"/lib/{core,os,access,global,alloc,heap,std}.rtm "$work"/{yeoul,screen}.rtm
