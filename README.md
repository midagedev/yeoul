# rattle-vt

A terminal emulator without the terminal: bytes in, screen grid out, no I/O. No dependencies and no `unsafe`. The name is
a working title.

```rust
let mut term = rattle_vt::Term::new(80, 24, 1000);
term.feed(b"\x1b[1mhello\x1b[0m");
assert_eq!(term.row(0).unwrap().text(), "hello");
```

`Term` gives you the cells of the main and the alternate screen with colours and attributes, the scrollback, which rows
wrapped, cursors and modes. The result doesn't depend on how the input is cut into calls of `feed`.

The same source compiles with a stable `rustc` and with Rattle; see [docs/rattle.md](docs/rattle.md).

## What it does

UTF-8 text with wide characters and combining marks (Unicode 18.0.0), cursor movement, margins, origin, insert and
autowrap modes, inserting, deleting and erasing, tab stops, SGR with 256 and 24-bit colours and underline styles, G0 to G3
with line drawing, DECSC and DECRC, the alternate screen (47, 1047, 1048, 1049), repeat, resizing with reflow, and
the flags for mouse, focus, paste and keyboard modes, including kitty's.

## What it doesn't do yet

- Hyperlinks (OSC 8), titles, the bell, and any reply to the program, such as cursor reports.
- Blinking text, DECSTR, DECSCUSR, selective erase, left and right margins, double-size lines.
- Sixel and other images. Such strings are skipped.
- A limit on the combining marks of one cell: a program can pile up as many as it likes.

No speed was measured.

## Tests

```text
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`differential/` is for development only. It runs random programs on this library and on `alacritty_terminal`, and compares
everything after each step. The seeds are fixed; `cargo run --release -p differential --bin fuzz FIRST_SEED COUNT` tries
others. Where the two differ on purpose, [docs/differences.md](docs/differences.md) has an example and the reason.

`src/width_table.rs` is made by `tools/gen_width.py` from Unicode's data.
