#!/usr/bin/env bash
# The Korean keyboard of iOS in the Flutter view: bash flutter/tools/ios/run.sh [RUNTIME, such as 26.2]. It wants Xcode, xcodegen, flutter and
# Rust's targets aarch64-apple-ios-sim and x86_64-apple-ios. PICTURE=FILE keeps what the screen showed. It works on a copy of what git has or would add, in a simulator of its own, and deletes both.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
work=$(mktemp -d)
runtime=$(xcrun simctl list runtimes | grep "^iOS ${1:-}" | tail -1 | grep -o 'com.apple.*')
device=$(xcrun simctl create yeoul-flutter "iPhone 16" "$runtime")
trap 'xcrun simctl shutdown "$device" 2>/dev/null || true; xcrun simctl delete "$device"; rm -rf "$work"' EXIT
mkdir "$work/yeoul" "$work/keys" "$work/keys/Tests"
(cd "$root" && git ls-files -co --exclude-standard -z | tar --null -T - -cf -) | tar -xf - -C "$work/yeoul"
xcrun simctl boot "$device" && xcrun simctl bootstatus "$device" > /dev/null
xcrun simctl spawn "$device" defaults write -g AppleLanguages -array ko-KR en-US
xcrun simctl spawn "$device" defaults write -g AppleKeyboards -array 'ko_KR@sw=Korean;hw=Automatic' 'en_US@sw=QWERTY;hw=Automatic'
xcrun simctl shutdown "$device"
cd "$work/yeoul/flutter/example"
flutter create --platforms ios --org dev.yeoul --project-name yeoul_example . > /dev/null
cp "$root/flutter/tools/ios/main.dart" lib/main.dart
flutter build ios --simulator --debug --dart-define="RESULT=$work/result" | tail -1
cp "$root"/web/tools/ios/{project.yml,Host.swift} "$work/keys/" && cp "$root/flutter/tools/ios/Keys.swift" "$work/keys/Tests/"
xcrun simctl boot "$device" && xcrun simctl bootstatus "$device" > /dev/null
xcrun simctl install "$device" build/ios/iphonesimulator/Runner.app
cd "$work/keys" && xcodegen -q
xcodebuild test -collect-test-diagnostics never -project Keyboard.xcodeproj -scheme Keyboard -destination "id=$device" -derivedDataPath "$work/build" > "$work/log" 2>&1 || { grep -E 'error:|TEST' "$work/log"; exit 1; }
[ -z "${PICTURE:-}" ] || xcrun simctl io "$device" screenshot "$PICTURE" > /dev/null 2>&1
got=$(tr '\r\177' '.<' < "$work/result")
[ "$got" = '값.하나.하.가<ㄱ다.한 글.안녕하세요.' ] && echo "OK $got" || { echo "DIFFERENT $got"; exit 1; }
