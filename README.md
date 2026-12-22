# rattle-vt

A terminal emulator without the terminal: bytes in, screen grid out, no I/O. No dependencies and no `unsafe`. The name is
a working title.

```rust
let mut term = rattle_vt::Term::new(80, 24, 1000);
let events = term.feed(b"\x1b[1mhello\x1b[0m\x1b[6n");
assert_eq!(term.row(0).unwrap().text(), "hello");
assert_eq!(events, [rattle_vt::Event::Reply("\x1b[1;6R".into())]);
```

`Term` gives you the cells of the main and the alternate screen with colours and attributes, the scrollback, which rows
wrapped, cursors, modes, hyperlinks, the title and the cursor's style. `feed` returns what the host has to do: show a new
title, ring the bell, and send a reply to the program. The result doesn't depend on how the input is cut into calls of
`feed`.

A `Row` is read in place, without a copy: `cells` goes through its cells, `runs` through the columns that share a pen, and
`push_text` adds its text to a string. That holds for the scrollback too, which keeps rows in a smaller form.

The same source compiles with a stable `rustc` and with Rattle, and through an unofficial backend to WebAssembly; see
[docs/rattle.md](docs/rattle.md).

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
