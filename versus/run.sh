#!/bin/bash
# versus/run.sh WORK [ROUNDS]: compares the speed and the memory of yeoul, alacritty_terminal and libghostty-vt.
#
# Needs Linux, a C compiler, Rust, Python, Git and a network. Everything that it downloads and builds goes into WORK.
# With CPU=baseline in the environment, the default, all three are built for any processor of the architecture, and with
# CPU=native for the one that this runs on. Each has its project's fastest release setting.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"
work=$(cd "$1" && pwd) rounds=${2:-7} cpu=${CPU:-baseline} rustflags=
[ "$cpu" = baseline ] || rustflags="-C target-cpu=$cpu"
zig=0.17.1
ghostty=58deb5fb92503433c9da25047f9e7932b0ef1a2c # the tag vt-1.1.0, the newest release of libghostty-vt
case $(uname -m) in
  aarch64) sha=a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795 ;;
  x86_64) sha=3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a ;;
esac
if ! [ -d "$work/zig" ]; then
  curl -fsSL --retry 5 -o "$work/zig.tar.xz" "https://ziglang.org/download/$zig/zig-$(uname -m)-linux-$zig.tar.xz"
  echo "$sha  $work/zig.tar.xz" | sha256sum -c --quiet
  mkdir "$work/zig.part" && tar -xf "$work/zig.tar.xz" -C "$work/zig.part" --strip-components 1
  mv "$work/zig.part" "$work/zig"
fi
export ZIG_GLOBAL_CACHE_DIR=$work/zig-cache
if ! [ -f "$work/lib-$cpu/built" ]; then
  [ -d "$work/ghostty/.git" ] || git init -q "$work/ghostty"
  git -C "$work/ghostty" fetch -q --depth 1 https://github.com/ghostty-org/ghostty.git $ghostty
  git -C "$work/ghostty" -c advice.detachedHead=false checkout -q $ghostty
  cd "$work/ghostty"
  # Its packages come by their hashes. A connection fails now and then.
  for try in 1 2 3 4 5; do "$work/zig/zig" build --fetch=needed && break; sleep 3; done
  "$work/zig/zig" build -Demit-lib-vt=true -Doptimize=ReleaseFast -Dcpu=$cpu -Dapp-runtime=none \
    -Demit-xcframework=false --prefix "$work/lib-$cpu"
  touch "$work/lib-$cpu/built"
fi
cc -O2 -std=gnu11 -Wall -Werror -DGHOSTTY_STATIC -I"$work/lib-$cpu/include" "$here/versus/ghostty.c" "$work/lib-$cpu/lib/libghostty-vt.a" \
  -lm -o "$work/ghostty-versus"
cd "$here"
RUSTFLAGS=$rustflags CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
  cargo build --locked --release -p differential --bin versus --target-dir "$work/target"
python3 versus/inputs.py "$work/inputs"
echo "$(sed -n 's/^model name[^:]*: //p' /proc/cpuinfo | head -n 1; lscpu | sed -n 's/^Model name: *//p' | head -n 1)" | head -n 1
echo "yeoul $(git rev-parse --short HEAD), alacritty_terminal $(sed -n '/name = "alacritty_terminal"/{n;s/.*"\(.*\)"/\1/p;}' Cargo.lock)," \
  "libghostty-vt ${ghostty:0:9}, $(rustc --version | cut -d ' ' -f 1,2), Zig $zig, built for the CPU \"$cpu\", $rounds rounds"
echo
python3 versus/run.py "$rounds" "$work/inputs" "$work/target/release/versus" "$work/ghostty-versus"
