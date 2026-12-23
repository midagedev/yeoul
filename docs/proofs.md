# What is proved

`tools/prove.sh` proves properties of some modules with [Rattle](https://github.com/anthropics/rattle)'s prover. The contracts
and proofs are in `proof/`, apart from the source, which `rustc` compiles as it is. `proof/weave.pl` puts the contracts into a
copy of each module and leaves out only its tests, so no function of such a module can be missed. `graphics`, `cell`,
`packed` and `row` are the exceptions: only the items that their files in `proof/*/contracts` name are taken, and proved.

For every function of these modules it is proved that it **never panics and always ends**, for all arguments that meet its
`requires`. A panic includes an overflow, a bad index or slice, and a shift that is too long. An allocation that fails isn't
one here.

| Module | Also proved |
|---|---|
| `parser` | An OSC, DCS or APC string that is kept never has more than 16 MiB, and there are never more than 32 parameters and 2 intermediates. |
| `sgr` | It keeps to what `parser` requires of its callers. |
| `cell`: `Attrs`, `Pen`, `Style` | |
| `utf8` | `decode` and `fit` never go past the end of the bytes, and `fit` not past the columns that there are. |
| `width` | Every character looks up its width inside the table. |
| `cluster` | `apart`: not past the end of the text. |
| `packed`: `first_cell`, `starts_apart`, `marked_cell` | `first_cell`: what is left of a row's text is shorter each time. |
| `row`: `Line`, `Part` | A row that is spread out has a character and a style for each of its columns, and no more than those are used, whatever writes to it, erases, shifts or cuts it. |
| `reflow` | Each row of a line that is wrapped takes something of it, with at least 2 columns. That is why wrapping ends. |
| `color` | A table of colours has all 259 of them or none. |
| `link` | |
| `base64` | `decode`: the output has at most 3 bytes for 4 of the input. |
| `inflate` | `inflate`: the output has at most `most` bytes. Each block and symbol takes bits off the input, so reading ends. A `Code` has only symbols that its lengths have. |
| `image` | `identify`: it is a file, and both sides are from 1 to 10,000. `Place::without`: every piece that is left is in the place that was cut. `Pictures`: each of its places has at most 1000 rows and columns, whatever cuts and moves it, and a screen never keeps more than 1024 pictures. |
| `term/graphics`: `Command::parse`, `Graphics::extent`, `Extent::cells`, `source`, `load`, `number`, `cells` | `load`: the pixels of a picture that kitty's protocol sends are exactly `width * height * 3` or `* 4` bytes, and at most `most`. `source`: a part is inside its picture and not empty. `Extent::cells`: from 1 to 1000. |
| `sixel` | `decode`: a picture has exactly `width * height * 4` bytes, at most `most`, and no side is longer than 10,000. |

What they require of their callers:

- `parser`: `Actions::print` returns at most the length of what it got, and `Params::slice` gets a range that starts within the
  parameters. `term.rs` does both, and isn't proved to. Only `sgr` calls `Params::group_end`.
- `Place`: it has at most 1000 rows and columns, and its last column is below 2³². `Screen::show` makes places, and isn't proved to
  keep to that. `Pictures`, which cuts and moves them, is.
- `Pictures::add`: fewer than 2⁶⁴ - 1 pictures came before.
- `link`: `Used::mark` and `Moved::new_id` get numbers of the table that they were made for. `term.rs` isn't proved to.
- `Line`: the columns that it gets are in the row, and it has fewer than 2³¹. `reflow`: at least 2 columns. `term.rs` and `grid.rs`
  aren't proved to keep to either. A host that asks for 2³¹ columns or more is outside of all this.
- Nothing else that other modules call has a requirement but `width::table_width`, which only `utf8` calls. So for the readers of
  pictures all of this holds for any bytes that a program sends.

## What is assumed

- **Rattle's prover and its logic**, including its model of the Rust dialect. `rustc` compiles the same text, and that it gives it the
  same meaning is not proved; the comparison in [rattle.md](rattle.md) tests it.
- **The contracts of Rattle's standard library.** Its own proofs are skipped, as checking them takes more memory than we give it. The
  real `std`, which `rustc` links, isn't covered by them at all.
- **Memory is enough**, for the heap and the stack.

A proof is made on a Mac with an [unofficial port](https://github.com/punnerud/rattle-macos) of the compiler, at the commit that
`tools/prove.sh` names. Rattle's own repository has no such command outside its build system.

## What isn't proved

- That the results are right. Tests stand in for that, and only some of them are exhaustive: `utf8::decode` is compared with the
  standard library for every character, and the width of every character from U+0300 on with the ranges that it comes from. The
  latter also shows that no width is 3, which the proof allows. The other modules have tests with examples.
- What a screen does with all of it: `term`, `grid`, `Row` and most of `packed`. `row` has the widths of
  characters in its text, `packed` has indexes into indexes, and `term` depends on both, so a proof needs what the text of a row
  means before it can say anything. For these `differential/tests/invariants.rs` runs random programs, some thousands each time, and
  after each step looks whether the cursor and the margins are on the screen, each row has all of its columns, no wide character is
  split, a row is the same in the scrollback, text is the same after wrapping, pictures are whole and within their limits, and the
  screen is the same however the input is cut into chunks.
- That no character of a row is dropped. Where a row is spread out or gets text, the code stops at the last column, though the
  text should never go past it. That it doesn't isn't proved.
- That a dot of a sixel picture isn't dropped. `decode` skips a row that isn't in the picture, and that there is none isn't proved.
- That the time is short, only that it ends.
- Any module that the table doesn't have. The tests and the comparison with other terminals cover those.

## What is next

By how bad a mistake would be, what a proof costs, and what tests miss:

1. The rest of `term/graphics`: what places a picture on a `Screen`. And that `Pictures` has at most 1024 places.
2. The rest of `packed`: that what is unpacked is what was packed. `History` has indexes into indexes.
3. `row` and `reflow`: a wide character is never split, no character is lost or doubled, and the cursor stays in the grid.
4. `grid`: the cursor and the scroll region are on the screen, and each row has the screen's columns.
5. `term`: it is the largest, and needs all of the above.

## Running it

```text
RATTLE_HOME=/opt/rattle bash tools/prove.sh
```

The first run reads the library's contracts: about 4 minutes and 4.4 GB on an Apple M4 Pro with 4 threads. After that each folder
of `proof/`, which is a crate of its own, takes 15 to 40 seconds and 1 GB.

To show that the proofs aren't empty, the script then breaks the code in the ways that the files `proof/*/broken` list. Each broken
version has to compile and to leave a goal open. `tools/prove.sh proofs` leaves that out, and `tools/prove.sh proofs parser` proves
only that folder.

A [workflow](../.github/workflows/prove.yml) runs all of it when the source or a proof changes.
