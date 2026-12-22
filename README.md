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

UTF-8 text with wide characters and combining marks (Unicode 18.0.0), cursor movement, margins, origin, insert and
autowrap modes, inserting, deleting and erasing, tab stops, SGR with 256 and 24-bit colours and underline styles, G0 to G3
with line drawing, DECSC and DECRC, the alternate screen (47, 1047, 1048, 1049), repeat, resizing with reflow, and
the flags for mouse, focus, paste and keyboard modes, including kitty's. Hyperlinks (OSC 8), the cursor's style (DECSCUSR)
and the soft reset (DECSTR).

Mode 2027, which programs switch on, puts each grapheme cluster into one cell: emoji with joiners, skin tones and VS16,
flags, conjoining jamo and conjuncts, by the rules of Unicode Standard Annex #29. Without it each character counts by
itself.

It answers DA1, DA2, the status and cursor reports (DSR), DECRQM for the modes it has, the query for kitty's keyboard
flags and the one for the size in characters (`CSI 18 t`).

Whatever a program writes, the memory in use has a limit; [docs/differences.md](docs/differences.md#limits) has the list.

## What it doesn't do yet

- Answers that depend on the host: its name and version (XTVERSION), colours (OSC 4 and 10 to 12), sizes in pixels, the
  clipboard (OSC 52).
- Synchronized output (mode 2026).
- Blinking text, selective erase, left and right margins, double-size lines.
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
