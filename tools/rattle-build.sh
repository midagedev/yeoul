#!/bin/bash
# rattle-build.sh OUT [OPTION]...: compiles the library and examples/screen.rs with Rattle, as two crates and without
# proofs. The options are Rattle's, such as -O3.
#
# EXAMPLE is another one of the examples than screen, and ENGINE the root of another version of the library.
# RATTLE_HOME is a prebuilt Rattle with bin/ and lib/ (default: /opt/rattle), such as docs/rattle.md names.
set -eu
out=$1
shift
here=$(cd "$(dirname "$0")/.." && pwd)
example=${EXAMPLE:-screen}
rattle=${RATTLE_HOME:-/opt/rattle}
library=core,os,access,heap,global,alloc,std
words=(build --unproved --crate-name "$example" --output "$out" --library-crates "$library" "$@")
for it in ${library//,/ }; do
  words+=("$it=$rattle/lib/$it.rti")
done
exec "$rattle/bin/rattle" "${words[@]}" \
  "yeoul=${ENGINE:-$here}/src/lib.rs,$library" "$example=$here/examples/$example.rs,yeoul,$library"
