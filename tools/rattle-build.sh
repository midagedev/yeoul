#!/bin/bash
# rattle-build.sh OUT [OPTION]...: compiles the library and examples/screen.rs with Rattle, as two crates and without
# proofs. The options are Rattle's, such as -O3.
#
# RATTLE_HOME is a prebuilt Rattle distribution with bin/, lib/ and toolchain/ (default: /opt/rattle).
set -eu
out=$1
shift
here=$(cd "$(dirname "$0")/.." && pwd)
toolchain=${RATTLE_HOME:-/opt/rattle}/toolchain
setting() { sed -n "s/^$1=//p" "$toolchain/steps/layout"; }
library=$(setting LIBRARY)
deps=$(setting DEPS)
words=(build --unproved --crate-name screen --output "$out" --library-crates "$library" "$@")
for it in ${library//,/ }; do
  words+=("$it=$toolchain/root/$(setting BIN)/library/$it/$it.rti")
done
exec "${RATTLE_HOME:-/opt/rattle}/bin/rattle" "${words[@]}" \
  "rattle_vt=$here/src/lib.rs,$deps" "screen=$here/examples/screen.rs,rattle_vt,$deps"
