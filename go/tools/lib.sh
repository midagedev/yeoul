#!/bin/bash
# lib.sh [TARGET OUT]: the engine as one object with nothing in it that isn't needed, in go/lib, where the Go package links it from. Without
# arguments for this machine. It isn't in git: the commits with a tag have it, and are made by the workflow `go`.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ $# = 0 ]; then
    case "$(uname -sm)" in
    "Darwin arm64") set -- aarch64-apple-darwin darwin_arm64 ;;
    "Darwin x86_64") set -- x86_64-apple-darwin darwin_amd64 ;;
    "Linux x86_64") set -- x86_64-unknown-linux-gnu linux_amd64 ;;
    "Linux aarch64") set -- aarch64-unknown-linux-gnu linux_arm64 ;;
    MINGW*) set -- x86_64-pc-windows-gnu windows_amd64 ;;
    *) echo "no library for $(uname -sm)" >&2 && exit 1 ;;
    esac
fi
export MACOSX_DEPLOYMENT_TARGET=11.0
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
cargo rustc -q --release --locked --lib --crate-type staticlib --target "$1" --manifest-path native/Cargo.toml
built=native/target/$1/release/libyeoul_native.a
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
grep -oE '^[a-z_0-9 *]*[ *](yeoul_[a-z_]+)\(' native/include/yeoul.h | grep -oE 'yeoul_[a-z_]+\(' | tr -d '(' | sort -u > "$work/names"
if [[ "$1" == *windows* ]]; then grep -v _pty "$work/names" > "$work/few" && mv "$work/few" "$work/names"; fi
needed=()
case "$1" in
*darwin*)
    sed -i '' 's/^/_/' "$work/names"
    while read -r name; do needed+=(-u "$name"); done < "$work/names"
    # The linker of Xcode 26 doesn't look for this one, which only the tables for unwinding name, and leaves it to the app's.
    needed+=(-u _rust_eh_personality)
    arch=${1%%-*}
    ld -r -arch "${arch/aarch64/arm64}" -platform_version macos 11.0 11.0 -exported_symbols_list "$work/names" "${needed[@]}" "$built" -o "$work/yeoul.o"
    strip -S -x "$work/yeoul.o"
    if nm -u "$work/yeoul.o" | grep rust; then echo 'this has to be in it' >&2 && exit 1; fi
    ;;
*windows*)
    # ld -r can't do thread-local storage here. So the parts that a program with all functions is linked from.
    { while read -r name; do echo "extern char $name;"; done; echo 'const char *all[] = {'; } < "$work/names" > "$work/all.c"
    { sed 's/.*/\&&,/' "$work/names"; echo '}; int main(void) { return all[0] == 0; }'; } >> "$work/all.c"
    cp "$built" "$work/all.a"
    (cd "$work" && gcc -Wl,--gc-sections,-Map=map all.c all.a -lntdll -luserenv -lws2_32 -lbcrypt -lkernel32 -o all.exe)
    tr -d '\r' < "$work/map" | sed -nE 's/^.*all\.a\(([^()]+\.o(bj)?)\).*$/\1/p' | sort -u > "$work/parts"
    wc -l "$work/parts" && [ -s "$work/parts" ] || { head -20 "$work/map"; exit 1; }
    mkdir -p go/lib "$work/x"
    (cd "$work/x" && ar x ../all.a $(cat ../parts) && strip --strip-debug ./*.o && rm -f ../few.a && ar rcs ../few.a ./*.o)
    cp "$work/few.a" "go/lib/libyeoul_$2.a"
    cp native/include/yeoul.h go/lib/yeoul.h
    ls -l "go/lib/libyeoul_$2.a"
    exit
    ;;
*)
    while read -r name; do needed+=(-u "$name"); done < "$work/names"
    ld -r --gc-sections "${needed[@]}" "$built" -o "$work/yeoul.o"
    # What is left is for the linker of the app, and no name but those of the header is seen by it.
    # Rust's library brings code for LLVM too, which some versions of ar can't read.
    objcopy --strip-debug --remove-section=.llvmbc --remove-section=.llvmcmd --keep-global-symbols="$work/names" "$work/yeoul.o"
    ;;
esac
mkdir -p go/lib
rm -f "go/lib/libyeoul_$2.a"
ar rcs "go/lib/libyeoul_$2.a" "$work/yeoul.o"
cp native/include/yeoul.h go/lib/yeoul.h
ls -l "go/lib/libyeoul_$2.a"
