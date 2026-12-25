# yeoul for Android

A terminal view in Kotlin over a Rust engine, for SSH clients and what else shows a terminal. From Android 7 on, for arm64, arm and x86-64.

![A stream, colours, underlines, Korean, Japanese and emoji in the Android view](https://raw.githubusercontent.com/midagedev/yeoul/media/android.webp)

```kotlin
val terminal = Terminal()
terminal.onData = { bytes -> session.write(bytes) }              // keys, pastes, and answers to the program
terminal.onResize = { cols, rows -> session.resize(cols, rows) }
terminalView.terminal = terminal
// On the main thread, with bytes and not text:
terminal.write(bytes)
```

With Compose:

```kotlin
AndroidView(factory = { TerminalView(it).apply { this.terminal = terminal } }, modifier = Modifier.fillMaxSize())
```

`terminal.close()` when it isn't needed any more.

## Getting it

```kotlin
dependencies { implementation("io.github.midagedev:yeoul-android:0.2.0") }
```

It is on Maven Central, with the engine for all three processors in 0.9 MB. To build it takes the NDK, Gradle 9.5 and
[Rust](https://rustup.rs) with Android's targets:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cd android && gradle :yeoul:assembleRelease    # yeoul/build/outputs/aar/yeoul-release.aar
```

## What works

- Korean and other input methods: what is composed is shown at the cursor and sent once.
- A finger scrolls, a long press selects a word and knobs at both ends change that, a tap brings the keyboard or opens a link. Keyboards and mice, also for programs that ask.
- True colour, all underlines, wide characters, emoji.
- Pictures, by kitty's protocol, sixel and iTerm2's. Searching the scrollback: `find`.

## What doesn't yet

- A shell on the device.
- It is tested on an emulator with calls as keyboards make them, not by hand on a phone.
