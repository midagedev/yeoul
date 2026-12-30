# What was checked, and how

As of 2026-12-30. “Pressed” means that a script pressed the keys of the system's own input method or keyboard, so that the events were the
system's. “Tests” play events or calls that were recorded or written down. The two find different mistakes: see the story below.

| Platform | How | When | Result |
| --- | --- | --- | --- |
| The engine | `cargo test` on Linux and macOS; the same output from rustc and Rattle | each push | passes |
| Web: Chromium, Firefox, WebKit | tests, `web/tests` | each push | pass |
| Web: Safari of iOS 26.2 and 18.6 | pressed, in the simulator: `web/tools/ios` | by hand | all 7 cases pass since npm 0.2.4 |
| Web: Chromium and WebKit on Linux | pressed, ibus-hangul and mozc: `input-methods.yml` | by hand | one differs, see below |
| Web: WKWebView on macOS, Korean | typed by a person | once, before 0.2.4 | right |
| Swift: macOS | `swift test` | each push that touches it | passes |
| Swift: iOS | tests of the engine and the view, in the simulator | each push that touches it | pass |
| Swift: iOS 26.2 and 18.6 | pressed, in the simulator, with a finger's long press, copying and pasting: `swift/Tools/ios` | by hand | passes |
| Flutter: Linux, macOS | `flutter test` | Linux on each push that touches it, macOS by hand | passes |
| Flutter: iOS 26.2 and 18.6 | pressed, in the simulator: `flutter/tool/ios` | by hand | passes since 0.1.2 |
| Flutter: Windows | `flutter test`, and an app is built | each push that touches it | passes |
| Flutter: Android | an app is built, not run | each push that touches it | builds |
| Android: 14 | tests in the emulator | each push that touches it | pass |
| Android: 14 | pressed, the Korean keyboard of Gboard in the emulator: `keyboard.yml` | by hand | 14 words, slowly and fast, the same as in Android's own field, and an offered word |
| Go: Linux, Windows, macOS | `go test` | each push that touches it | passes |

The one that differs: in WebKit on Linux a click in the middle of a syllable types it twice, as it does in any text field there.

Not checked: an iPhone itself, input methods on Windows, real ones in Firefox, Japanese on a Mac, an Android phone
itself, and other keyboards of Android than Gboard, such as Samsung's. In the Flutter view iOS turns two spaces into a full stop.

## All tests passed, and then somebody pressed the keys

Until 2026-12-25 the test for iOS played the events that we knew iOS to send. It passed. Then a script pressed the keys of the Korean keyboard in
the simulator, and four things were wrong:

1. **A second cursor on the web.** iOS draws its caret over a field with `opacity: 0`. `caret-color: transparent` takes it away.
2. **Two syllables at once.** For a vowel after 한 Safari tells `deleteContentBackward` and then `insertText` with 하나. The view held one syllable back, not the
   last of two, so 나 wasn't shown as being composed. The program got the right text.
3. **Backspace took the whole syllable.** Safari tells of the key as Backspace with the code 8, and not as one that the input method has (229). The view sent
   what it held and a DEL. Now it leaves the key to iOS as long as a syllable is held.
4. **Flutter typed ㅂㅅ for 값.** To change a syllable, iOS takes it out of the field together with the character before it, and types both again. The view
   took the short field for an empty one and reset it. It also got each Enter twice, as an action and as text.

`flutter build ios --simulator` had also stopped, as it wants a library for Intel. The engine 0.2.2 has it.

What iOS told is in `web/tests/ime.spec.ts` and `flutter/test/view_test.dart` as it was recorded, so each push plays it. For the third one the check also ran with
the code from before, and failed. The first is only seen in a picture or by the style that the tool asks for: no event tells of it.

The third one nearly got away: the tool printed 한, as a DEL that is printed can't be seen. It writes `\x7f` now.

It happened again on 2026-12-26 with the Swift view for iOS. Its tests played a Backspace and then a syllable, and passed. The keyboard selects what it wants to
change first (`selectedTextRange`), and the view ignored that: 가나 became 가가가가. And after Control the keyboard still composed ㅊ with the
syllable before it, to 갗, so that no Ctrl+C was sent. The tests make the recorded calls now, and the tool presses both.

The story with pictures: [English](https://yeoul.midagedev.com/korean-ios.html), [한국어](https://yeoul.midagedev.com/hangul-ios.html).

## Doing it again

```sh
cd web && npm ci && tools/build-wasm.sh out/yeoul.wasm && node tools/build.mjs
node tools/ios/run.mjs 26.2              # Safari. ONLY=Backspace EVENTS=1 for one case with its events, PICTURES=DIR for the screens
bash ../flutter/tool/ios/run.sh 26.2    # Flutter
bash ../swift/Tools/ios/run.sh 26.2      # Swift, after `bash native/tools/xcframework.sh`
gh workflow run input-methods.yml        # Linux
gh workflow run keyboard.yml             # Android
```

Those for iOS want Xcode with that runtime and `xcodegen`. Each makes a simulator and deletes it, in one to three minutes.
