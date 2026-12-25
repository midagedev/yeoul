#!/usr/bin/env bash
# The Korean keyboard of iOS in the Swift view: bash swift/Tools/ios/run.sh [RUNTIME, such as 26.2]. It wants Xcode, xcodegen, and the engine
# from `bash native/tools/xcframework.sh`. PICTURE=FILE keeps what the screen showed. It makes a simulator of its own, and deletes it.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
work=$(mktemp -d)
runtime=$(xcrun simctl list runtimes | grep "^iOS ${1:-}" | tail -1 | grep -o 'com.apple.*')
device=$(xcrun simctl create yeoul-swift "iPhone 16" "$runtime")
trap 'xcrun simctl shutdown "$device" 2>/dev/null || true; xcrun simctl delete "$device"; rm -rf "$work"' EXIT
cp -R "$root"/swift/Tools/ios/{project.yml,App,Tests} "$work/"
sed -i '' "s|PACKAGE|$root|" "$work/project.yml"
(cd "$work" && xcodegen -q && xcodebuild build-for-testing -quiet -project Keyboard.xcodeproj -scheme Keyboard -destination "id=$device" -derivedDataPath build > log 2>&1) || { grep error: "$work/log"; exit 1; } &
building=$!
xcrun simctl boot "$device" && xcrun simctl bootstatus "$device" > /dev/null
xcrun simctl spawn "$device" defaults write -g AppleLanguages -array ko-KR en-US
xcrun simctl spawn "$device" defaults write -g AppleKeyboards -array 'ko_KR@sw=Korean;hw=Automatic' 'en_US@sw=QWERTY;hw=Automatic'
xcrun simctl spawn "$device" defaults write com.apple.keyboard.preferences DidShowContinuousPathIntroduction -bool true
wait $building
xcrun simctl shutdown "$device" && xcrun simctl boot "$device" && xcrun simctl bootstatus "$device" > /dev/null
: > "$work/result"
cd "$work"
TEST_RUNNER_RESULT="$work/result" TEST_RUNNER_PICTURE="${PICTURE:-}" xcodebuild test-without-building -collect-test-diagnostics never -project Keyboard.xcodeproj -scheme Keyboard \
    -destination "id=$device" -derivedDataPath build > log 2>&1 || { grep -E 'error:|TEST' log; exit 1; }
got=$(tr '\r\177\003\033' '.<^{' < result)
[ "$got" = '값.하나.하.가<ㄱ다.한  글.안녕하세요.가^나{[D<.안녕하세요' ] && echo "OK $got" || { echo "DIFFERENT $got"; exit 1; }
