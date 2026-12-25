# What is proved

`tools/prove.sh` proves properties of the library with [Rattle](https://github.com/anthropics/rattle)'s prover. The contracts and
proofs are in `proof/`, apart from the source, which `rustc` compiles as it is. `proof/weave.pl` puts the contracts into a copy of
each module and leaves out only its tests, so no function can be missed.

For every function of the library it is proved, given what is [assumed](#what-is-assumed), that it **never panics and always
ends**, for all arguments that meet its `requires`. No function that a host can call has a `requires`. So whatever bytes a program
sends, in whatever pieces, and however the host resizes the terminal in between, `Term::feed` returns, and so does everything that
reads the screen. A panic includes an overflow, a bad index or slice, and a shift that is too long. An allocation that fails isn't
one here.

| Module | Also proved |
|---|---|
| `parser` | An OSC, DCS or APC string that is kept never has more than 16 MiB, and there are never more than 32 parameters and 2 intermediates. |
| `sgr` | It keeps to what `parser` requires of its callers. |
| `cell`, `event`, `modes` | |
| `term` | Between any two calls both screens have the terminal's number of rows and columns, the cursors are on them, the scroll region has at least one row and two columns and is on the screen, there is a tab stop or none for each column, and the character set in use is one of the four. |
| `utf8` | `decode` and `fit` never go past the end of the bytes, and `fit` not past the columns that there are. What `decode` gives is spelled by exactly the bytes that it says it read, by the definition of UTF-8 in Rattle's library, and is no C0 control. What `fit` takes of a text is whole characters, and the columns that it says are the sum of theirs. Each of them takes a column or two, or it's a mark behind one that does, and marks are only there if they were asked for. That includes its ways to read 8 bytes at once, for ASCII, for characters of three bytes and for emoji. `append` adds exactly the bytes that it is given, `push` those of its character, and `without_spaces` leaves away nothing but spaces at the end. |
| `width` | Every character looks up its width inside the table. `char_width` gives what `width` in `proof/specs/Lib.antt` says: no column for a control, one for all others below U+0300, what the table of the code has below U+20000, and behind that two for the ideographs of the planes 2 and 3 and none for the ignorable characters of plane 14. No character takes more than two. `contains` finds a number exactly if one of the ranges has it, as long as they are in order. |
| `placeholder` | |
| `cluster` | `apart`: not past the end of the text. |
| `packed` | The rows of a block lie one after the other within its text and its runs, whatever comes and goes at both ends of the scrollback. `History::get` has a row for each index below `len`, and none beyond. The scrollback is a list of rows, each of them its bytes of text, its runs of styles and its marks for wrapping: `push` adds one at the end and leaves the others as they are, `drop_first` and `take_first` take away the first one and `take_last` the last one, and `get` gives the one at its index. What `push` adds of a row in its text form is its text without the spaces at the end, byte for byte, and its runs without a last one in the default style. What it adds of a row that is spread out, if no cell of it came from mode 2027, is the character of each cell with its marks, in UTF-8 and in order, up to a column after which there are only spaces. The styles of its runs are those of the cells that are used, and behind the last run the default one. That is up to the 4 GiB that a block has room for, and up to 4 billion rows. `first_cell` gives a character with its width, its marks, which take no column, and what follows, and these together are the text; or it finds nothing that it can read, or the mark before a cell of mode 2027. What is left is shorter each time. `unpack` gives back a row that `push` added in its text form: the same text but for spaces at the end, and its runs, if the text fits into the columns and begins with no mark. And that is so for each row that is in there without cells of mode 2027, however it came in: what `push` and `push_text` add has such a text, and dropping, taking, closing and opening blocks and changing links leave it that way. So `take_first` and `take_last` give back the row that was kept, with all its characters. |
| `read` | A row gives at most as many cells as it has columns, and no run ends beyond them. |
| `row` | A row that is spread out has a character and a style for each of its columns, and no more than those are used, whatever writes to it, erases, shifts or cuts it. In such a row the second half of a wide character is never in the first column nor behind another second half, and behind a space only in a row that has cells of mode 2027, where a space can be as wide as its marks. And in a row without such cells a character that takes two columns always has its second half behind it, whatever is put over it, shifted or cut. The text of a row that isn't spread out is always the UTF-8 of characters that take exactly the columns that are used, and that begin with no mark, whatever is printed or stacked. `spread_out` gives a row the cells of its text: each character in its column, a second half behind a wide one, and each mark at the character before it, so that the cells spell the text again and then spaces. So no character is lost there. Each cell gets the style of the run that it's in, and the default one behind the last run, if the runs are in order and end within the columns. A row that has something with columns of its own among its marks always says that it has cells of mode 2027. The marks of a row that is spread out are always in the order of their columns, and none is at or beyond the columns that are used, whatever is stacked, put, shifted, cut or erased. That is what the short ways rely on that look only at the last marks. `drop_marks` takes away exactly the marks in the columns that it was given, and leaves the others as they are and in their order. `mark` puts a mark behind those that its cell has already, and touches no other cell's. It leaves it out only if there are 30. |
| `reflow` | Each row of a line that is wrapped takes something of it, with at least 2 columns. That is why wrapping ends. Each new row has the new columns, and the screen no more rows than it is to have. No row ends between the halves of a wide character. `wrap` loses no cell and doubles none: the rows that it adds have between them the characters of the line and their styles, each once and in order. Behind them a row has only spaces in the default style, and a row that the line goes on after is full, but for one column if a wide character didn't fit. The rows go to the end of the screen in that order, and its first ones to the scrollback for them. Every row that is taken from a scrollback or goes to one can be read again there, in the old columns and in the new ones. `reflow` does that with all rows, from the oldest one of the scrollback to the last one of the screen: the rows that come are of the same lines as those that went, and each line has the same cells, characters and styles, each once and in order. Behind each cell there are the same marks as before, in the same order. What it leaves out of a row is only spaces at the end of a line, and the last column where a wide character didn't fit, with the marks on these cells. |
| `grid` | After whatever scrolls, erases or resizes a screen, it has exactly its number of rows, each of them has exactly its number of columns, and both cursors are on it. The last block of its scrollback has no bytes that belong to no row. Each row of its scrollback without cells of mode 2027 has a text that fits into the columns of the screen and begins with no mark, whatever scrolls, passes by or changes the size, so it comes back as it was. |
| `color` | A table of colours has all 259 of them or none. |
| `link` | |
| `base64` | `decode`: the output has at most 3 bytes for 4 of the input. |
| `inflate` | `inflate`: the output has at most `most` bytes. Each block and symbol takes bits off the input, so reading ends. The table for short codes is filled in without an overflow; that it gives the same symbols as the long way is only tested. A `Code` has only symbols that its lengths have. |
| `image` | `identify`: it is a file, and both sides are from 1 to 10,000. `Place::without`: every piece that is left is in the place that was cut. `Pictures`: each of its places has at most 1000 rows and columns, whatever cuts and moves it, and a screen never keeps more than 1024 pictures nor shows them in more than 1024 places. `place` puts the new place behind those that are there, and if that's too many, the oldest go and the others stay as they are. A picture whose last place goes that way goes with it, and one that still has a place stays. |
| `term/graphics` | `load`: the pixels of a picture that kitty's protocol sends are exactly `width * height * 3` or `* 4` bytes, and at most `most`. `source`: a part is inside its picture and not empty. `Extent::cells`: from 1 to 1000. |
| `sixel` | `decode`: a picture has exactly `width * height * 4` bytes, at most `most`, and no side is longer than 10,000. |

What functions inside the library require of each other, such as that a column is in the row, is proved wherever they are called.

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
  standard library for every character, and the width of every character from U+0300 on with the ranges that it comes from. That
  Unicode's data say the same isn't proved either. The other modules have tests with examples.
- What the text of a row means: that a row with cells of mode 2027 that is spread out gives their text and styles when it goes to
  the scrollback, that each row that comes back has text that fits, nor its styles then, that a row that is read has the cells of
  its text, and that wrapping loses no mark and that the whole screen and scrollback get each of their lines wrapped, where only
  `wrap` is proved, for one line. For these `differential/tests/invariants.rs` runs random programs, some thousands each time, and
  after each step looks whether no wide character is split, a row is the same in the scrollback, text is the same after wrapping,
  pictures are whole and within their limits, and the screen is the same however the input is cut into chunks.
- That a program can't print the character 0, which stands for the second half of a wide one in its cell. The code would show
  U+FFFD for it, or a space where text goes over text. `decode` is proved to give no C0 control, but not that all that is printed
  comes from it.
- That `decode` refuses only what it should: for bytes that spell a character it could say that they don't. The tests try every
  character.
- That no character of a row is dropped where it is read, or where a row with cells of mode 2027 comes back from the scrollback.
  There the code stops at the last column, though the text should never go past it. For all other rows that come back it's proved
  that it doesn't.
- That the derived `Debug` of `Grid`, and so of `Term`, ends. The library says nothing of the `Debug` of a `VecDeque`.
- That a dot of a sixel picture isn't dropped. `decode` skips a row that isn't in the picture, and that there is none isn't
  proved.
- That the time is short, only that it ends.

## What is next

By how bad a mistake would be, what a proof costs, and what tests miss:

1. A row with cells of mode 2027 comes back from the scrollback with the same cells. For all others it's proved that the row that
   comes back has the text and the runs that were kept, and that spreading it out gives each cell the character and the style that
   these say, if the runs are in order. That they always are isn't proved.
2. A picture goes with its last place, and not before, also where places are removed or covered. So far that's proved only for
   those that go because there are too many.

## Running it

```text
RATTLE_HOME=/opt/rattle bash tools/prove.sh
```

The first run reads the library's contracts: about 4 minutes and 4.4 GB on an Apple M4 Pro with 4 threads. After that the proof
takes 2 minutes and 3 GB.

To show that the proofs aren't empty, the script then breaks the code in the ways that `proof/broken` lists. A function is proved
from its own body and the contracts of others, so one crate can have a mistake in each of many functions. It has to compile, and
each of those functions has to be left with an open goal.

A [workflow](../.github/workflows/prove.yml) runs all of it when the source or a proof changes.
