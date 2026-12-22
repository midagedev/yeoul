# yeoul · 여울

A terminal engine: bytes in, screen out. It has no I/O, no dependencies and no `unsafe`, and its one source compiles with
a stable `rustc` and with [Rattle](https://github.com/anthropics/rattle).

*Yeoul* (여울) is Korean for the shallows where a stream runs fast. [한국어](README.ko.md)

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
yeoul = { git = "https://github.com/midagedev/yeoul" }
```

It is version 0.1, not on crates.io, and its interface will still change.

## How it compares

Measured on 22 December 2026 against alacritty_terminal and libghostty-vt.

| | yeoul | alacritty | Ghostty |
|---|--:|--:|--:|
| Correctness, of 438 cases | 435 | 320 | 420 |
| Memory for 10,000 rows, typical text, MiB | 1.5 | 28.2 | 9.8, or 1.7 compressed |
| Memory for 10,000 rows, full-width text, MiB | 3.0 | 28.2 | 9.8, or 1.5 compressed |

**The 435 needs its history.** We wrote the cases, from the standards and before running any of the three. yeoul then passed
370, and was fixed with the failures in view until it passed all 438. The other two had no such round. Then 3 were given up on
purpose: the standard has erasing end a pending wrap, xterm.js doesn't, and programs written for it lose a character
otherwise ([difference 55](docs/differences.md)). 6 of the cases also need the host to give
its name and colours.

Throughput, MiB per second of processor time, higher is better:

| Input | yeoul | alacritty | Ghostty |
|---|--:|--:|--:|
| Plain ASCII | 309 | 180 | **985** |
| Colours | 194 | 214 | **261** |
| Full-screen redraws | 675 | 249 | **850** |
| Chinese and Japanese | 272 | 252 | **811** |
| Korean | 172 | 169 | **354** |
| Emoji | 164 | 148 | **285** |
| Scrolling | 67 | **101** | 82 |
| Compiler output | 226 | 185 | **413** |
| A diff | 235 | 178 | **497** |

Ghostty was faster on every one. yeoul has since been made faster, and that is not in the table above, which needs all three
on one machine again. On an Apple M4 Pro, 23 December 2026, the median of seven runs in turns:

| Input | yeoul before | yeoul now | alacritty |
|---|--:|--:|--:|
| Plain ASCII | 292 | **1040** | 185 |
| Colours | 190 | **401** | 204 |
| Full-screen redraws | 624 | **1235** | 241 |
| Chinese and Japanese | 271 | **1010** | 253 |
| Korean | 161 | **703** | 184 |
| Emoji | 148 | **514** | 159 |
| Scrolling | 59 | 104 | 98 |
| Compiler output | 214 | **598** | 152 |
| A diff | 215 | **642** | 157 |

Memory for 10,000 rows of typical text went from 1.5 to 0.8 MiB in the same change. Getting the text of all rows takes longer
than before: 0.2 ms instead of 0.05 for 10,000 rows of ASCII, and 1.3 ms instead of 0.08 for full-width text. Ghostty hasn't been measured
on this machine, so whether yeoul has caught up with it isn't known.

The first table: 4 MiB of generated output in chunks of 64 KiB, 120 by 40 cells, 10,000 rows of scrollback, on aarch64 Linux, the median of
five runs. yeoul was built with `rustc` here, not with Rattle. The harness isn't published yet; `differential/` in this
repository measures against alacritty_terminal.

## Reading the screen

A `Row` is read in place, without a copy: `cells` goes through its cells, `runs` through the columns that share a pen, and
`push_text` adds its text to a string. That holds for the scrollback too, which keeps rows in a smaller form.

## In a browser

[Try it](https://midagedev.github.io/yeoul/). `web/` has the engine as a WebAssembly module and a view for it in TypeScript:
a canvas, keyboard and mouse, input methods, selection, links and text for screen readers. The terminal of
[gadak](https://github.com/midagedev/gadak) is this view. It isn't on npm.

```text
web/tools/build-wasm.sh web/out/yeoul.wasm     # needs the target wasm32-unknown-unknown
cd web && npm ci && node tools/build.mjs && node tools/serve.mjs
```

The tests run in Chromium, Firefox and WebKit. Typing Korean with the system's input method was tried in a macOS web view;
Windows, iOS and Japanese input methods haven't been tried. It lacks blinking text, the keypad's application mode and
pasting with the middle button.

## Rattle and WebAssembly

The same source also builds with Rattle for x86-64 Linux, and through an unofficial backend to WebAssembly. On 300 inputs
both gave the same bytes as `rustc`. No proof covers the code yet. [docs/rattle.md](docs/rattle.md) has the commands and what
the code avoids so that both compilers accept it.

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
with. Under synchronized output (mode 2026, `Modes::synchronized_output`) the host should keep showing the last picture for
a moment.

Whatever a program writes, the memory in use has a limit; [docs/differences.md](docs/differences.md#limits) has the list.

## What it doesn't do yet

- Answers with sizes in pixels, the clipboard (OSC 52), and colours by name.
- Double-size lines.
- Sixel and other images. Such strings are skipped.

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

## Licence

[MIT](LICENSE). The tables and `tests/grapheme_breaks.txt` come from Unicode's data, under
[Unicode's licence](LICENSE-UNICODE).
