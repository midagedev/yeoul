# yeoul · 여울: a terminal emulator for your app

[![ci](https://github.com/midagedev/yeoul/actions/workflows/ci.yml/badge.svg)](https://github.com/midagedev/yeoul/actions/workflows/ci.yml)
[![rattle](https://github.com/midagedev/yeoul/actions/workflows/rattle.yml/badge.svg)](https://github.com/midagedev/yeoul/actions/workflows/rattle.yml)
[![MIT](https://img.shields.io/badge/license-MIT-2b7a78)](LICENSE)

[**Try it in your browser**](https://yeoul.midagedev.com/) · [Korean input in web views](https://yeoul.midagedev.com/korean.html) · [How it compares](#how-it-compares) · [Rattle](#rattle-and-webassembly) · [한국어](README.ko.md)

[![A black hole, a river gorge and five peaks, drawn with characters in a terminal of the site, and turned with the mouse](https://raw.githubusercontent.com/midagedev/yeoul/media/site.webp)](https://yeoul.midagedev.com/)

Put a terminal into a web page, an Electron or Tauri app, or an app in Swift, Flutter, Kotlin or Go: one engine in Rust, and a view for each.
Guides: [Tauri](https://yeoul.midagedev.com/tauri-terminal.html) · [Electron](https://yeoul.midagedev.com/electron-terminal.html) ·
[SwiftUI](https://yeoul.midagedev.com/swiftui-terminal.html) · [compared with xterm.js](https://yeoul.midagedev.com/xterm-alternative.html).

The engine by itself takes bytes and gives a screen. It has no I/O, no dependencies and no `unsafe`, and its one source compiles with
a stable `rustc` and with [Rattle](https://github.com/anthropics/rattle).

*Yeoul* (여울) is Korean for the shallows where a stream runs fast. The picture is the first screen of [the site](https://yeoul.midagedev.com/), a terminal with
nothing but text in it.

```rust
let mut term = yeoul::Term::new(80, 24, 1000);
let events = term.feed(b"\x1b[1mhello\x1b[0m\x1b[6n");
assert_eq!(term.row(0).unwrap().text(), "hello");
assert_eq!(events, [yeoul::Event::Reply("\x1b[1;6R".into())]);
```

`Term` gives you the cells of the main and the alternate screen with colours and attributes, the scrollback, which rows
wrapped, cursors, modes, hyperlinks, the title and the cursor's style. `feed` returns what the host has to do: show a new
title, ring the bell, and send a reply to the program. The result doesn't depend on how the input is cut into calls of
`feed`.

```toml
[dependencies]
yeoul = "0.1"
```

It is version 0.1, and its interface will still change.

| For | |
|---|---|
| Electron, Tauri, Wails, web pages, React, Svelte | [`npm install yeoul`](web/package/README.md) |
| macOS and iOS apps in Swift, with a view for SwiftUI, AppKit and UIKit | [`swift/`](swift/README.md), a Swift package |
| Flutter, for desktops and phones | [`flutter pub add yeoul`](flutter/README.md) |
| Android, a view in Kotlin | [`io.github.midagedev:yeoul-android`](android/README.md) |
| Go, widgets for Fyne and Gio | `go get github.com/midagedev/yeoul/go/fyne` or `.../go/gio`, [more](go/README.md) |
| C, and all that can call it | [`native/`](native/README.md) |

The same bytes in each view, [drawn by its platform](docs/scene/README.md):

<table>
<tr><td width="50%"><a href="web/package/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/web.webp" alt="Web, Electron, Tauri"></a><br><b>Web, Electron, Tauri</b></td>
<td width="50%"><a href="swift/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/swift.webp" alt="Swift"></a><br><b>Swift</b></td></tr>
<tr><td width="50%"><a href="flutter/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/flutter.webp" alt="Flutter"></a><br><b>Flutter</b></td>
<td width="50%"><a href="android/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/android.webp" alt="Android"></a><br><b>Android</b></td></tr>
<tr><td width="50%"><a href="go/README.md"><img src="https://raw.githubusercontent.com/midagedev/yeoul/media/go.webp" alt="Go"></a><br><b>Go</b></td><td></td></tr>
</table>

[![The same Korean keys in xterm.js, which gets ㅇㄴㅎ세요, and in yeoul, which gets 안녕하세요](https://raw.githubusercontent.com/midagedev/yeoul/media/korean.webp)](https://yeoul.midagedev.com/korean.html)

What Safari and other web views of Apple do with Korean, played to both. [Why letters get lost, and how to handle it](https://yeoul.midagedev.com/korean.html).

[![Programs made with Bubble Tea in the Go view: windows dragged with the mouse, fire, a gradient](https://raw.githubusercontent.com/midagedev/yeoul/media/charm.webp)](go/README.md#with-charm)

All 67 examples of Bubble Tea 2.4.1 have the same cells here as in Charm's own emulator: [Go, and what was checked](go/README.md#with-charm).

## How it compares

Against alacritty_terminal 0.26.0 and libghostty-vt 1.1.0.

| | yeoul | alacritty | Ghostty |
|---|--:|--:|--:|
| Correctness, of 438 cases | 435 | 320 | 420 |
| Memory for 10,000 rows, typical text, MiB | **0.8** | 28.2 | 9.8, or 1.4 compressed |
| Memory for 10,000 rows, full-width text, MiB | 1.8 | 28.2 | 9.8, or **1.2** compressed |

**The 435 needs its history.** We wrote the cases, from the standards and before running any of the three. yeoul then passed
370, and was fixed with the failures in view until it passed all 438. The other two had no such round. Then 3 were given up on
purpose: the standard has erasing end a pending wrap, xterm.js doesn't, and programs written for it lose a character
otherwise ([difference 55](docs/differences.md)). 6 of the cases also need the host to give
its name and colours.

Throughput in MiB per second, higher is better:

| Input | yeoul | alacritty | Ghostty |
|---|--:|--:|--:|
| Plain ASCII | **1685** | 164 | 1117 |
| Colours | **464** | 170 | 209 |
| Full-screen redraws | **1183** | 237 | 602 |
| Chinese and Japanese | 951 | 189 | **1041** |
| Korean | **635** | 137 | 376 |
| Emoji | **482** | 129 | 302 |
| Scrolling | **244** | 99 | 97 |
| Compiler output | **902** | 173 | 333 |
| A diff | **821** | 164 | 478 |

An AMD EPYC 9V45 in GitHub's `ubuntu-24.04`, 24 December 2026, the median of seven runs in turns, each engine built for that
processor. Of four such runs, two of them on arm64, this one was the worst for yeoul: in the others nothing was faster than it.
Which processor one gets is chance, and on the 9V74 of the day before Ghostty also won plain ASCII. [`versus/`](versus) makes the
table, and the [workflow](.github/workflows/versus.yml) runs it on GitHub.

Scrolling is short lines of plain ASCII, given in large pieces. Those go to the scrollback without being drawn first. With
colours or other letters in a line, or a few kilobytes at a time, that doesn't happen.

What to keep in mind: we wrote the inputs, 4 MiB of made-up output each, and made yeoul faster with these nine in view. It is
120 by 40 cells, 10,000 rows of scrollback and nothing drawn. Ghostty's library does things that yeoul doesn't, such as
animated pictures. These are builds by `rustc`; Rattle's are slower ([docs/rattle.md](docs/rattle.md)). In a real terminal the engine is
soon not what you wait for: this version is up to 3.6 times faster by itself than the one before, and a large output in gadak's
pane took about as long as before, within a tenth or so.

## Reading the screen

A `Row` is read in place, without a copy: `cells` goes through its cells, `runs` through the columns that share a pen, and
`push_text` adds its text to a string. That holds for the scrollback too, which keeps rows in a smaller form.
Getting the text of all of 10,000 rows takes 0.2 ms, or 1.3 ms for full-width text, on an Apple M4 Pro. Before the change that
made parsing faster it was 0.05 and 0.08 ms.

## In a browser

[Try it](https://yeoul.midagedev.com/), with the engine compiled by Rattle or by rustc. `web/` has the engine as a WebAssembly module and a view for it in TypeScript:
a canvas, keyboard and mouse, input methods, selection, links and text for screen readers. The terminal of
[gadak](https://github.com/midagedev/gadak) is this view. It is on npm as
[`yeoul`](https://www.npmjs.com/package/yeoul), with examples for [Electron](examples/electron) and [Tauri](examples/tauri):

```sh
npm install yeoul
```

To build it here:

```text
web/tools/build-wasm.sh web/out/yeoul.wasm     # needs the target wasm32-unknown-unknown
cd web && npm ci && node tools/build.mjs && node tools/serve.mjs
```

The tests run in Chromium, Firefox and WebKit. Real input methods were tried in a macOS web view (Korean) and on Linux with
ibus (hangul and mozc, in Chromium and WebKit). On Linux, WebKit types a syllable twice if you click while it is being
composed, as it does in any text field. The Korean keyboard of iOS 26.2 and 18.6 was tried in Safari and in the Swift and Flutter views, in the simulator and not
on an iPhone (`web/tools/ios`), and the one of Gboard in the Android view, in the emulator. Input methods in Firefox and on Windows, and Japanese on a Mac, haven't been tried.
[docs/checks.md](docs/checks.md) has what was checked on each platform, how, and what that found. It lacks blinking text and the keypad's application mode.

## Rattle and WebAssembly

The same source also builds with Rattle: for x86-64 Linux, and through LLVM, by an unofficial tool, to WebAssembly.
gadak ships that module. A [workflow](.github/workflows/wasm.yml) makes it on every push and compares its answers with
those of `rustc`'s module. Those builds check no proof. Apart from them it is proved, given what
[docs/proofs.md](docs/proofs.md) lists as assumed, that no function of the library panics and that each ends, whatever a
program sends. [docs/rattle.md](docs/rattle.md) has the commands, the speed and what the code avoids so that both compilers
accept it.

## What it does

UTF-8 text with wide characters and combining marks (Unicode 18.0.0), cursor movement, margins on all four sides,
origin, insert and autowrap modes, inserting, deleting and erasing, tab stops, SGR with 256 and 24-bit colours and
underline styles, protected characters (DECSCA) and selective erase, the operations on rectangles of a VT400, G0 to G3
with line drawing and the British set, DECSC and DECRC, the alternate screen (47, 1047, 1048, 1049), repeat, resizing
with reflow, and the flags for mouse, focus, paste and keyboard modes, including kitty's. Hyperlinks (OSC 8), the
cursor's style (DECSCUSR) and the soft reset (DECSTR). XTSAVE and XTRESTORE put modes aside. Of the marks that a shell
puts around its prompt (OSC 133), those that start a new line do.

Mode 2027, which programs switch on, puts each grapheme cluster into one cell: emoji with joiners, skin tones and VS16,
flags, conjoining jamo and conjuncts, by the rules of Unicode Standard Annex #29. Without it each character counts by
itself.

It answers DA1 to DA3, the status and cursor reports (DSR), DECRQM for the modes it has, DECRQSS, XTGETTCAP for the number
of colours, the query for kitty's keyboard flags and the one for the size in characters (`CSI 18 t`). An answer never
repeats text that the program chose, as a shell may read it.

Some answers are the host's. `Term::set_host_name` gives the one to XTVERSION and `Term::set_host_colors` those to OSC 4
and 10 to 12; without them there is no answer. A program can also set colours, so the host asks `Term::color` what to draw
with. `Term::set_host_dark` says whether they are light on dark, which programs can ask for and be told of when it changes
(mode 2031). Under synchronized output (mode 2026, `Modes::synchronized_output`) the host should keep showing the last picture for
a moment.

A program can put text on the clipboard with OSC 52, as vim, tmux and Claude Code do. The host gets it as `Event::Copy` and
decides, since a file that is printed can ask for it too. What the clipboard has is never told.

A host that can draw pictures says so with `Term::set_image_limit`, which is also the most bytes that all of them have
together. Then programs can show them with kitty's graphics protocol, with sixel and with iTerm2's `OSC 1337;File=`, and learn
that from the answers to their questions. `Term::pictures` has what to draw in some rows and where, in cells. Sixels come as
pixels; PNG, JPEG and GIF files come as they are, so the host decodes them, and should bound what that takes. Without the
host's word, which is how a terminal starts, such strings are skipped. `Term::set_cell_size` says how many pixels a cell has.

One key of kitty's commands is this library's own: with `B=1` the picture is the content of its cells, as sixels are, so
text that is written there takes its place. A host can then rebuild a screen from a snapshot.

Whatever a program writes, the memory in use has a limit; [docs/differences.md](docs/differences.md#limits) has the list.

## What it doesn't do yet

- Colours by name.
- Double-size lines.
- Animated pictures, and pictures at a place relative to others, of kitty's protocol. It reads no files, so a program has to
  send a picture's bytes themselves.

## Tests

```text
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`differential/` is for development only. It runs random programs on this library and on `alacritty_terminal`, and compares
everything after each step. The seeds are fixed; `cargo run --release -p differential --bin fuzz FIRST_SEED COUNT` tries
others. Where the two differ on purpose, [docs/differences.md](docs/differences.md) has an example and the reason.

`cargo run --release -p differential --bin bench` measures throughput, the memory of a full scrollback and the time to
read it for both, on Linux.

`src/width_table.rs` and `src/break_table.rs` are made by `tools/gen_width.py` and `tools/gen_breaks.py` from Unicode's
data.

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md). Contributions made with coding agents are welcome.

## Licence

[MIT](LICENSE). The tables and `tests/grapheme_breaks.txt` come from Unicode's data, under
[Unicode's licence](LICENSE-UNICODE).
