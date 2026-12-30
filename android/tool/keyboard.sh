#!/usr/bin/env bash
# Sets the emulator that runs to Korean, so that Gboard has its Korean keyboard, and has KeyboardTest press its keys.
# What it saw is in android/out.
set -uo pipefail
cd "$(dirname "$0")/.."
mkdir -p out
adb root && adb wait-for-device
adb shell "settings put system system_locales ko-KR; setprop persist.sys.locale ko-KR; settings put secure show_ime_with_hard_keyboard 1"
adb reboot && adb wait-for-device
until [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done
sleep 15
adb shell "getprop persist.sys.locale; ime list -s; settings get secure default_input_method"
adb shell dumpsys package com.google.android.inputmethod.latin | grep versionName | head -1
adb shell input keyevent 82
apk=$(find yeoul/build/outputs/apk/androidTest -name '*.apk' | head -1)
adb install -r -t "$apk"
package=$(adb shell pm list instrumentation | grep -o 'dev.midage[^/]*' | head -1)
to=/sdcard/Android/media/$package/keyboard
adb shell am instrument -w -e keyboard true -e class dev.midage.yeoul.KeyboardTest -e additionalTestOutputDir "$to" "$package/androidx.test.runner.AndroidJUnitRunner" | tee out/log.txt
adb pull "$to" out/ || true
cat out/keyboard/report.txt
grep -q '^OK (1 test)' out/log.txt
