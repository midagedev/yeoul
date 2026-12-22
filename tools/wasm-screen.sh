#!/bin/bash
# wasm-screen.sh MODULE [ARGUMENT]... FILE SIZE...: runs examples/screen.rs as a module in Node, for screen-states.sh.
#
# The host gives a program only the files that it is told of. RATTLE_WASM is the unpacked release of rattle-wasm.
set -eu
module=$1
shift
files=()
for it in "$@"; do
  if [ -f "$it" ]; then files+=(--file "$it=$it"); fi
done
exec node "$RATTLE_WASM/host/node.mjs" "${files[@]}" "$module" "$@"
