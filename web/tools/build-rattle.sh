#!/bin/bash
# web/tools/build-rattle.sh STAGE WORK: the engine and its binding as a WebAssembly module, compiled by Rattle and LLVM.
#
#   web/tools/build-rattle.sh sources WORK   clones the compiler's sources and the tool (needs git and a network)
#   web/tools/build-rattle.sh mir WORK       Rattle's part (needs `rattle`; RATTLE_LIB is the folder of its library's .rti files)
#   web/tools/build-rattle.sh wasm WORK      LLVM's part (needs LLVM 22.1.8 with its wasm64 compiler-rt, Binaryen 134, python3)
#
# `mir` and `wasm` may run in different containers that share WORK. Run it from the root of the engine's repository.
# The result is WORK/yeoul-rattle.wasm. INLINE=1500 in the environment of `wasm` gives a faster and larger module than the
# default 600; the one that gadak ships is built with it.
set -euo pipefail
stage=$1 work=$2
upstream=3237c1496bb7566637d2bacf51c67d8c984d4e56 # anthropics/rattle, which the compiler is built from too
tool=${TOOL_COMMIT:-fbd6a476c34b96eca12a7334b738b04f1b3d0196}                    # midagedev/rattle-macos, branch wasm/llvm: rattle/tools/wasm-llvm
crates=(core os access heap global alloc std)
names=core,os,access,heap,global,alloc,std
mkdir -p "$work"
work=$(cd "$work" && pwd)
case $stage in
  sources)
    git clone -q https://github.com/anthropics/rattle "$work/upstream"
    git -C "$work/upstream" checkout -q "$upstream"
    git clone -q --filter=blob:none -b wasm/llvm "${TOOL_REPO:-https://github.com/midagedev/rattle-macos}" "$work/tool"
    git -C "$work/tool" checkout -q "$tool"
    ;;
  mir)
    lib=${RATTLE_LIB:-/opt/rattle/lib} given=()
    # The library's MIR, which a release of Rattle doesn't have. The paths have to be relative: they end up in messages.
    cd "$work/upstream/rattle"
    for it in "${crates[@]}"; do
      rattle mir --library-crates $names --crate-name "$it" --output "$work/$it.rtm" "${given[@]}" "library/$it/src/lib.rt"
      given+=(--interface "$lib/$it.rti" --codegen-interface "$lib/$it.rtc")
    done
    cd "$OLDPWD"
    one() { # NAME ROOT OPTION...
      local name=$1 root=$2
      shift 2
      rattle interface --library-crates $names --crate-name "$name" "$@" --output "$work/$name.rti" \
        --codegen-output "$work/$name.rtc" "${given[@]}" "$root"
      rattle mir --library-crates $names --crate-name "$name" "$@" --output "$work/$name.rtm" "${given[@]}" "$root"
      given+=(--interface "$work/$name.rti" --codegen-interface "$work/$name.rtc")
    }
    one rattle_vt src/lib.rs
    one yeoul_wasm web/binding/src/lib.rs --feature yeoul_wasm/rattle
    ;;
  wasm)
    mir=()
    for it in "${crates[@]}" rattle_vt yeoul_wasm; do mir+=("$work/$it.rtm"); done
    PANIC_MODULE=yeoul "$work/tool/rattle/tools/wasm-llvm/build.sh" "$work/yeoul-rattle.wasm" --library "${mir[@]}"
    sha256sum "$work/yeoul-rattle.wasm"
    ;;
  *) echo "build-rattle.sh: sources, mir or wasm" >&2; exit 2 ;;
esac
