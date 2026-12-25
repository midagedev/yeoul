# yeoul for Go

A terminal for Go apps: a Rust engine, linked in, and widgets for [Fyne](https://fyne.io) and [Gio](https://gioui.org). For any other toolkit
there is a package that gives you images of the rows and takes the keys and the mouse.

![Programs made with Bubble Tea in the Go view: windows dragged with the mouse, fire, a gradient](https://raw.githubusercontent.com/midagedev/yeoul/media/charm.webp)

The programs in the picture are [examples of Bubble Tea](https://github.com/charmbracelet/bubbletea/tree/main/examples), as they are.

```sh
go get github.com/midagedev/yeoul/go/fyne   # or .../go/gio, or .../go for another toolkit
```

```go
import (
	"github.com/midagedev/yeoul/go"
	yeoulfyne "github.com/midagedev/yeoul/go/fyne"
	"github.com/midagedev/yeoul/go/view"
)

terminal := yeoul.New(80, 24, 10_000)
widget := yeoulfyne.New(terminal, view.Options{})
terminal.Start(yeoul.Command{}) // The user's shell, or Args.
window.SetContent(widget)
```

| Package | |
|---|---|
| `github.com/midagedev/yeoul/go` | The engine: an `io.Writer` that knows what the screen looks like. And programs on a pseudoterminal |
| `github.com/midagedev/yeoul/go/view` | Draws rows as images, takes keys, text, mouse and wheel, selects. For Ebitengine, SDL, or a test that looks at the picture |
| `github.com/midagedev/yeoul/go/fyne` | A widget for Fyne, a module of its own. [Example](fyne/example/main.go) |
| `github.com/midagedev/yeoul/go/gio` | A widget for Gio, a module of its own. [Example](gio/example/main.go) |
| `github.com/midagedev/yeoul/go/charm` | Runs Bubble Tea programs in a window, without a pseudoterminal, a module of its own |

For SSH give the terminal what comes with `io.Copy(terminal, session)`, and set `terminal.OnData` for the way back.

## With Charm

A Bubble Tea program can be a desktop app, in the same process:

```go
terminal := yeoul.New(80, 24, 0)
widget := yeoulgio.New(terminal, view.Options{}, window.Invalidate)
go charm.NewProgram(terminal, model).Run()
```

What was checked, with Bubble Tea 2.4.1:

- All 67 of its examples, on a pseudoterminal, at their start, after a click and after some keys: each cell has the same text, colours and
  attributes as in Charm's own emulator (`x/vt`), which got the same bytes. `YEOUL_PROGRAMS=... go test ./charm`
- It gets answers about colours, synchronized output, grapheme clusters, the size of a cell, Kitty's keyboard with all its flags, focus,
  mouse, paste and the name of the terminal.
- Pictures come as Sixel, as Bubble Tea uses Kitty's graphics only for terminals on a list. `tea.WithImageProtocol(tea.ImageProtocolKitty)` works.
- Notifications, progress bars and the status of a program aren't shown.

## What it needs

cgo, as Fyne and Gio do on macOS and Linux. The library is in the module, for macOS and Linux on arm64 and x86-64, and Windows on x86-64 with
MinGW's gcc: nothing to build or download. It adds about 1 MB to an app.

The engine takes in 1.9 GB/s of plain text (Apple M4 Pro, 120 columns), and all of a screen of 120 by 40 is drawn in 0.3 ms. Only rows that
changed are drawn.

To work on it: `go/tools/lib.sh` makes the library for this machine from the Rust source.

## What doesn't yet

- Fyne doesn't tell what an input method is composing: Korean shows when a syllable is done. In Gio it shows from the first letter.
- Programs on a pseudoterminal on Windows. Bubble Tea programs in the same process work there, and so does SSH.
- Text for screen readers in Fyne, which has no way to tell it. In Gio they get it where Gio passes it on, which is on Android.
