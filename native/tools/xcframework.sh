#!/bin/bash
# The engine as native/out/CYeoul.xcframework, for Package.swift. With `quick` only for this Mac's processor.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0 IPHONEOS_DEPLOYMENT_TARGET=17.0
# No paths of whoever builds it in what others get.
export RUSTFLAGS="--remap-path-prefix=$(cd .. && pwd)=yeoul --remap-path-prefix=$HOME=home"
targets="aarch64-apple-darwin"
[ "${1:-}" = quick ] || targets="$targets x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim"
# shellcheck disable=SC2086
cargo build -q --release --locked --lib $(printf -- '--target %s ' $targets)
mkdir -p out/headers/CYeoul out/macos
cp include/yeoul.h include/module.modulemap out/headers/CYeoul/
library() { echo "target/$1/release/libyeoul_native.a"; }
if [ "${1:-}" = quick ]; then
    cp "$(library aarch64-apple-darwin)" out/macos/libyeoul_native.a
    more=()
else
    lipo -create "$(library aarch64-apple-darwin)" "$(library x86_64-apple-darwin)" -output out/macos/libyeoul_native.a
    more=(-library "$(library aarch64-apple-ios)" -headers out/headers -library "$(library aarch64-apple-ios-sim)" -headers out/headers)
fi
rm -rf out/CYeoul.xcframework
xcodebuild -create-xcframework -library out/macos/libyeoul_native.a -headers out/headers ${more[@]+"${more[@]}"} \
    -output out/CYeoul.xcframework >/dev/null
if grep -rqF "$HOME/" out/CYeoul.xcframework; then
    echo "a path of this machine is in the library" >&2
    exit 1
fi
rm -f out/CYeoul.xcframework.zip
ditto -c -k --keepParent out/CYeoul.xcframework out/CYeoul.xcframework.zip
du -sh out/CYeoul.xcframework out/CYeoul.xcframework.zip
