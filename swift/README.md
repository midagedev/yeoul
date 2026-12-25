# yeoul for Swift

A terminal view for apps on macOS and iOS, for SwiftUI, AppKit and UIKit: a Rust engine behind a C interface, and a view in Swift that draws with Core
Text. No web view, no other dependencies. [Step by step](https://yeoul.midagedev.com/swiftui-terminal.html)

![A stream, colours, underlines, Korean, Japanese and emoji in the Swift view](https://raw.githubusercontent.com/midagedev/yeoul/media/swift.webp)

```swift
import SwiftUI
import Yeoul

struct ShellView: View {
    var body: some View {
        TerminalSurface { view in
            guard let shell = try? LocalProcess() else { return }
            view.connect(shell)
            shell.onExit = { status in print("ended with \(status)") }
        }
    }
}
```

`TerminalView` is the same for AppKit and UIKit. Without a `LocalProcess`, for SSH as an example, call `view.write(data)` with what comes
from the program, and send what `view.onData` gives. `Terminal` is the engine alone: `terminal.feed(data)`, `terminal.text()`.

## On iOS

The view for iOS, pictures and `find` come with the version after 0.2.2; until then, take the branch `main` and build the engine as below.

An app starts no programs there, so there is no `LocalProcess`: the program is behind SSH or a socket.

```swift
TerminalSurface { view in
    view.onData = { data in session.write(data) }
    view.onResize = { cols, rows in session.resize(cols, rows) }
    session.onOutput = { data in view.write(data) }
}
```

A tap brings the keyboard, with a row for Escape, Tab, Control, the arrows and some signs (`showsKeyRow`). A finger scrolls. A long press
selects a word, the knobs change what is selected, and the menu copies and pastes. SwiftUI makes room for the keyboard; with UIKit, end the view at
`keyboardLayoutGuide.topAnchor`.

An app in the App Sandbox can't start a shell that sees the user's files, as with any terminal.

## Getting it

In Xcode with File > Add Package Dependencies and `https://github.com/midagedev/yeoul`, or in `Package.swift`:

```swift
dependencies: [.package(url: "https://github.com/midagedev/yeoul", from: "0.2.2")],
targets: [.executableTarget(name: "App", dependencies: [.product(name: "Yeoul", package: "yeoul")])]
```

The engine comes built, for macOS 14 on both processors and iOS 17. `swift run YeoulExample` in a clone opens a shell. To change the engine,
`bash native/tools/xcframework.sh` builds it with [Rust](https://rustup.rs), and the package then takes that one.

## What works

- Korean, and other input methods that mark their text: what is composed is shown at the cursor and sent once. A click or a paste in
  the middle of a syllable loses nothing.
- On a Mac, selecting by cell, word and line, and in a block with Option; copy and paste; the scrollback; the mouse for programs that ask.
- Pictures, by kitty's protocol, sixel and iTerm2's. Searching the scrollback: `find`.
- The keyboard protocol of kitty and modifyOtherKeys. The keys are the same code as in the C interface, compared with the browser's
  view in 6 million cases.
- Colours, all underlines, wide characters, emoji. Only the rows that changed are drawn.

## What doesn't yet

- On macOS it has been tested by calls as AppKit makes them, and on the Mac's own input methods only by hand in the web view, not in this one.
- On iOS a script pressed the Korean keyboard of 26.2 and 18.6 in the simulator (`swift/Tools/ios/run.sh`). An iPhone itself, a keyboard with keys, and
  other input methods haven't been tried.
- It draws with the processor. A window of 125 by 45 cells in which every cell changes took 2.1 ms a frame on an M4 Pro, into a picture
  and not on the screen. Metal will come if that turns out to be too slow somewhere.
