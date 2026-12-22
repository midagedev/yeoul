#!/bin/bash
# rattle-build.sh OUT: compiles the library and examples/screen.rs with Rattle, as two crates and without proofs.
#
# RATTLE_HOME is a prebuilt Rattle distribution with bin/, lib/ and toolchain/ (default: /opt/rattle).
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
toolchain=${RATTLE_HOME:-/opt/rattle}/toolchain
setting() { sed -n "s/^$1=//p" "$toolchain/steps/layout"; }
library=$(setting LIBRARY)
deps=$(setting DEPS)
words=(build --unproved --crate-name screen --output "$1" --library-crates "$library")
for it in ${library//,/ }; do
  words+=("$it=$toolchain/root/$(setting BIN)/library/$it/$it.rti")
done
exec "${RATTLE_HOME:-/opt/rattle}/bin/rattle" "${words[@]}" \
  "rattle_vt=$here/src/lib.rs,$deps" "screen=$here/examples/screen.rs,rattle_vt,$deps"
