# yeoul for Flutter

A terminal widget: a Rust engine by FFI, and a view in Dart. It shows a local shell on macOS and Linux, and what comes over SSH or from
anywhere else on every platform but the web.

![A stream, colours, underlines, Korean, Japanese and emoji in the Flutter view](https://raw.githubusercontent.com/midagedev/yeoul/media/flutter.webp)

```dart
final terminal = Terminal();
final shell = await LocalProcess.start();
shell.connect(terminal);

// In a widget:
TerminalView(terminal, autofocus: true)
```

Without a `LocalProcess`, for SSH as an example:

```dart
terminal.onData = (data) => session.write(data);          // keys, pastes, and answers to the program
terminal.onResize = (cols, rows) => session.resizeTerminal(cols, rows);
session.stdout.listen((data) => terminal.write(data));    // bytes, not text
```

Call `terminal.dispose()` and `shell.hangUp()` when they aren't shown any more. On macOS the App Sandbox has to be off for a shell that is of use:
`com.apple.security.app-sandbox` in both `.entitlements` files of `macos/Runner`.

## Getting it

```sh
flutter pub add yeoul
```

The engine comes built from the release on GitHub with the first build, and its checksum is compared. In a clone of the repository it is built instead, with
[Rust](https://rustup.rs).

## What works

- Korean and other input methods: what is composed is shown at the cursor and sent once. A click or a paste in the middle of a syllable
  loses nothing.
- With a finger, a long press selects a word, knobs at both ends change it, and a menu copies and pastes.
- Selecting by cell, word and line, and in a block with Alt; copy and paste; the scrollback; the mouse for programs that ask; hyperlinks.
- Pictures, by kitty's protocol, sixel and iTerm2's. Searching the scrollback: `TerminalViewState.find`.
- The keyboard protocol of kitty and modifyOtherKeys. True colour, all underlines, wide characters, emoji.
- A row is kept as a picture until it changes. An app on an M4 Pro took 100 MB of Korean and ASCII text from a shell in 2.1 s, once measured.

## What doesn't yet

- A shell on Windows, and the text of the screen for screen readers: they are told that a terminal is there.
- On iOS the keys of the Korean keyboard were pressed in the simulator (26.2 and 18.6), not on a device; two spaces become a full stop there.
  Elsewhere input methods were tested with calls as the platforms make them.
- Tested on macOS, Linux, Windows and in the iOS simulator. On Windows no input method was tried. For Android it is only built.
