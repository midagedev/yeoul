# Differences from alacritty_terminal

Made by `cargo run -p differential --bin document`; the text is in `differential/src/cases.rs`. A test checks that this
file is up to date, so both results below are what the two libraries do now.

The other library is `alacritty_terminal` 0.26.0, used only through its public API. It is a second opinion here, not
the reference. The references are:

- **ECMA-48**: the 5th edition, June 1991.
- **VT510**: the VT510 Video Terminal Programmer Information, at <https://vt100.net/docs/vt510-rm/>.
- **ctlseqs**: XTerm Control Sequences, at <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html>.
- **wraptest**: measurements of when a pending wrap ends on real terminals and in emulators, and a summary of what DEC
  STD 070 says about it, at <https://github.com/mattiase/wraptest>.
- **DEC parser**: <https://vt100.net/emu/dec_ansi_parser>.
- **kitty**: <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>.
- **Unicode**: the Unicode Standard, section 3.9.
- **VT100**: the VT100 User Guide, chapter 3, at <https://vt100.net/docs/vt100-ug/chapter3.html>.
- **OSC 8**: <https://gist.github.com/egmontkob/eb114294efbcd5adb1944c9f3cb5feda>.

Entries that say **no reference** are choices: no document says which result is right, and the other library's isn't
called wrong.

The rows of a screen are between bars. `<` is the second half of a wide character, and `_` is a blank with colours or
attributes. Negative rows are scrollback. `wrapped` marks a row that goes on in the next one, and `pushed` one whose last
cell is empty as a wide character didn't fit. The cursor is (row, column, pending wrap), from 0.

## 1. LF, VT, FF, IND, NEL and RI end a pending wrap

wraptest: DEC STD 070 lists LF, VT, FF, IND, RI and NEL among the operations that reset the last column flag, and the VT220, VT420, VT510 and xterm do so ("NL cancels wrap", "RI cancels wrap"). The next character then replaces the last column of the new row.

```text
input: 4x3 "abcd\nX"

here:
   0 |abcd|
   1 |   X|
   2 |    |
     cursor (1, 3, true)

alacritty_terminal:
   0 |abcd|
   1 |    | wrapped
   2 |X   |
     cursor (2, 1, false)
```

## 2. ECH, ICH, DCH and CBT end a pending wrap

wraptest: DEC STD 070 lists ECH, ICH and DCH, and xterm and the VT510 agree for all but ICH, where the VT510 differs. xterm.js 6.0.0 does the same for all three. CBT moves the cursor, so it ends a pending wrap too. EL and ED are also in the list of STD 070, but not here: see 55.

```text
input: 4x2 "abcd\x1b[XX"

here:
   0 |abcX|
   1 |    |
     cursor (0, 3, true)

alacritty_terminal:
   0 |abc | wrapped
   1 |X   |
     cursor (1, 1, false)
```

## 3. HT and DECAWM off end a pending wrap

DEC STD 070, D-13: the last column flag "should also be reset by executing any control which potentially changes the Active Position from the end-of-line position", and its list has HORIZONTAL_TAB and RESET_MODE (AUTO_WRAP_MODE). It adds that "existing products vary widely", and wraptest has the VT510 and xterm keep the flag at a tab. The other library goes to the next row.

```text
input: 4x2 "abcd\tX"

here:
   0 |abcX|
   1 |    |
     cursor (0, 3, true)

alacritty_terminal:
   0 |abcd| wrapped
   1 |X   |
     cursor (1, 1, false)
```

## 4. DECALN resets the margins and homes the cursor

VT510, DECALN: "DECALN sets the margins to the extremes of the page, and moves the cursor to the home position."

```text
input: 3x3 "\x1b[2;3r\x1b[2;2H\x1b#8"

here:
   0 |EEE|
   1 |EEE|
   2 |EEE|
     cursor (0, 0, false)

alacritty_terminal:
   0 |EEE|
   1 |EEE|
   2 |EEE|
     cursor (1, 1, false)
```

## 5. DECSC and DECRC include origin mode and the set in GL

VT510, DECSC, saves the "character sets (G0, G1, G2, or G3) currently in GL and GR" and the "state of origin mode (DECOM)", and DECRC restores them. If origin mode comes back, the cursor also stays between the margins, as VT510, DECOM, requires.

```text
input: 4x2 "\x1b)0\x0e\x1b7\x0f\x1b8q"

here:
   0 |─   |
   1 |    |
     cursor (0, 1, false)

alacritty_terminal:
   0 |q   |
   1 |    |
     cursor (0, 1, false)
```

## 6. CUU, CUD, CNL and CPL stop at the margins

VT510, CUD: "The cursor stops at the bottom margin. If the cursor is already below the bottom margin, then the cursor stops at the bottom line." CUU says the same of the top margin.

```text
input: 2x4 "\x1b[1;2r\x1b[9B"

here:
   0 |  |
   1 |  |
   2 |  |
   3 |  |
     cursor (1, 0, false)

alacritty_terminal:
   0 |  |
   1 |  |
   2 |  |
   3 |  |
     cursor (3, 0, false)
```

## 7. DCH never deletes before the cursor

VT510, DCH: "If Pn is greater than the number of characters between the cursor and the right margin, then DCH only deletes the remaining characters."

```text
input: 6x1 "abcdef\x1b[4G\x1b[5P"

here:
   0 |abc   |
     cursor (0, 3, false)

alacritty_terminal:
   0 |a     |
     cursor (0, 3, false)
```

## 8. IL and DL move the cursor to the first column

ECMA-48 8.3.67 (IL) and 8.3.32 (DL): the active position "is moved to the line home position in the active line".

```text
input: 4x2 "abc\x1b[L"

here:
   0 |    |
   1 |abc |
     cursor (0, 0, false)

alacritty_terminal:
   0 |    |
   1 |abc |
     cursor (0, 3, false)
```

## 9. DL on the first row deletes, and adds nothing to the scrollback

ECMA-48 8.3.32: DL causes the lines "to be removed". No reference speaks of scrollback here.

```text
input: 4x2 "ab\r\ncd\x1b[H\x1b[M"

here:
   0 |cd  |
   1 |    |
     cursor (0, 0, false)

alacritty_terminal:
  -1 |ab  |
   0 |cd  |
   1 |    |
     cursor (0, 0, false)
```

## 10. REP repeats the character that was printed

**No reference**: ECMA-48 8.3.103 leaves REP undefined after a control function, such as this change of character set. Here the character shown is repeated, and after RIS there is none.

```text
input: 4x1 "q\x1b(0\x1b[b"

here:
   0 |qq  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |q─  |
     cursor (0, 2, false)
```

## 11. DECSTBM with a top margin on the last row is ignored

VT510, DECSTBM: the top margin "must be less than the bottom margin", and the largest region is the page. So the bottom margin here is 2, and the sequence is invalid.

```text
input: 4x2 "ab\x1b[2;3r"

here:
   0 |ab  |
   1 |    |
     cursor (0, 2, false)

alacritty_terminal:
   0 |ab  |
   1 |    |
     cursor (0, 0, false)
```

## 12. Resetting origin mode homes the cursor

VT510, DECOM: "When DECOM is reset, the home cursor position is at the upper-left corner of the screen." The page gives the home position for both settings, and this library moves there for both. The page doesn't say outright that the reset moves the cursor.

```text
input: 4x2 "\r\nab\x1b[?6l"

here:
   0 |    |
   1 |ab  |
     cursor (0, 0, false)

alacritty_terminal:
   0 |    |
   1 |ab  |
     cursor (1, 2, false)
```

## 13. LNM has an effect

VT510, LNM: "If LNM is set, then the cursor moves to the first column on the next line when the terminal receives an LF, FF, or VT character." The other library keeps the mode, but it changes nothing.

```text
input: 4x2 "\x1b[20hab\n"

here:
   0 |ab  |
   1 |    |
     cursor (1, 0, false)

alacritty_terminal:
   0 |ab  |
   1 |    |
     cursor (1, 2, false)
```

## 14. A wrap mark doesn't move with the cells

**No reference**. The mark says that the row's last column ran on into the next row. DCH replaced that column, so the row no longer runs on, and ICH doesn't bring that back.

```text
input: 4x2 "abcdef\x1b[H\x1b[P\x1b[@"

here:
   0 | bcd|
   1 |ef  |
     cursor (0, 0, false)

alacritty_terminal:
   0 | bcd| wrapped
   1 |ef  |
     cursor (0, 0, false)
```

## 15. Relative movement in origin mode is relative

VT510, CUD, moves the cursor "down a specified number of lines", here by 1 from row 2. The other library adds the top margin again. CUU, CNL, CPL, VPR, CHA and HPA show the same.

```text
input: 2x6 "\x1b[3;6r\x1b[?6h\x1b[B"

here:
   0 |  |
   1 |  |
   2 |  |
   3 |  |
   4 |  |
   5 |  |
     cursor (3, 0, false)

alacritty_terminal:
   0 |  |
   1 |  |
   2 |  |
   3 |  |
   4 |  |
   5 |  |
     cursor (5, 0, false)
```

## 16. ED 2 on an empty screen adds nothing to the scrollback

**No reference**: ED only says what is erased. Both libraries first move the rows in use to the scrollback, so that they aren't lost. Here an empty screen has none. The same goes for what a resize left over in an empty row.

```text
input: 4x2 "\x1b[2J"

here:
   0 |    |
   1 |    |
     cursor (0, 0, false)

alacritty_terminal:
  -1 |    |
   0 |    |
   1 |    |
     cursor (0, 0, false)
```

## 17. CBT without a tab stop goes to the first column

VT510, CBT: "If an attempt is made to move the active position past the first character position on the line, then the active position stays at column one."

```text
input: 6x1 "\x1b[3gabc\x1b[Z"

here:
   0 |abc   |
     cursor (0, 0, false)

alacritty_terminal:
   0 |abc   |
     cursor (0, 3, false)
```

## 18. ED 1 on the second row erases the first

VT510, ED 1, erases "from the beginning of the display through the cursor".

```text
input: 4x2 "ab\r\ncd\x1b[1J"

here:
   0 |    |
   1 |    |
     cursor (1, 2, false)

alacritty_terminal:
   0 |ab  |
   1 |    |
     cursor (1, 2, false)
```

## 19. Kitty keyboard flags set without a push survive a push and pop

kitty: a push puts "the current flags onto a stack", so that a pop brings them back, and the main and the alternate screen "must maintain their own, independent, keyboard mode stacks". The other library also drops flags that were set without a push when the screens are swapped.

```text
input: 2x1 "\x1b[=1u\x1b[>2u\x1b[<u"

here:
   0 |  |
     cursor (0, 0, false)
     keyboard flags: 1

alacritty_terminal:
   0 |  |
     cursor (0, 0, false)
     keyboard flags: 0
```

## 20. A wide character that wraps marks the row it left

**No reference**. The first row's last column is empty as the wide character didn't fit. The other library drops that mark if the character lands on another wide one, and a later resize then puts a space into the text.

```text
input: 4x3 "\r\nx\xed\x95\x9c\x1b[Habc\xea\xb8\x80"

here:
   0 |abc | wrapped pushed
   1 |글<  |
   2 |    |
     cursor (1, 2, false)

alacritty_terminal:
   0 |abc | wrapped
   1 |글<  |
   2 |    |
     cursor (1, 2, false)
```

## 21. That mark stays when the wide character is overwritten

**No reference**. No program has written a space there, so a resize shouldn't add one to the text.

```text
input: 4x2 "abc\xed\x95\x9c\rx"

here:
   0 |abc | wrapped pushed
   1 |x   |
     cursor (1, 1, false)

alacritty_terminal:
   0 |abc | wrapped
   1 |x   |
     cursor (1, 1, false)
```

## 22. Half a wide character never stays behind

**No reference**. ECH erased the second half, and the first can't be shown without it, so it becomes a blank. The same goes for EL, ED, ICH, DCH and insert mode. The other library keeps one half, or erases a neighbour in insert mode.

```text
input: 6x1 "a\xed\x95\x9cb\x1b[3G\x1b[X"

here:
   0 |a  b  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |a한 b  |
     cursor (0, 2, false)
```

## 23. Insert mode also inserts a wide character that wraps

VT510, IRM: "If IRM mode is set, then new characters move characters in page memory to the right." The other library overwrites the start of the next row.

```text
input: 4x2 "\r\nxy\x1b[H\x1b[4habc\xed\x95\x9c"

here:
   0 |abc | wrapped pushed
   1 |한<xy|
     cursor (1, 2, false)

alacritty_terminal:
   0 |abc | wrapped pushed
   1 |한<  |
     cursor (1, 2, false)
```

## 24. Where rows go when the width changes

**No reference**: no document covers reflow. Here empty rows below the cursor make room before anything goes to the scrollback, the text of each line stays whole, and the cursor stays on its character. If that character leaves the screen at the top, the cursor is in the first row. Spaces at the end of a line aren't text, so a cursor after them can come closer to the text. With fewer rows, those below the cursor are cut off first. The random tests check this for the library alone, also with output after the resize. Where the two libraries place the rows differently, a random program that runs on both ends, as nothing after it can be compared. With a scrollback that stays, for programs in a console of Windows, the cell of the cursor is text too, as it is there. A cursor right after a line that fills its row is then in the next row, which was seen in what the console draws after a resize.

```text
input: 5x3 "plp" resize 2x3

here:
   0 |pl| wrapped
   1 |p |
   2 |  |
     cursor (1, 1, false)

alacritty_terminal:
  -1 |pl| wrapped
   0 |p |
   1 |  |
   2 |  |
     cursor (0, 1, false)
```

## 24. Lines stay whole when the width changes

**No reference** for the layout, but here the other library puts an empty row into the middle of a line.

```text
input: 4x3 "abcdefghijklmnop\x1b[H" resize 8x3

here:
   0 |abcdefgh| wrapped
   1 |ijklmnop|
   2 |        |
     cursor (0, 4, false)

alacritty_terminal:
   0 |abcdefgh| wrapped
   1 |        |
   2 |ijklmnop|
     cursor (1, 0, true)
```

## 25. No old colours after widening

ctlseqs, RIS, is a "full reset", so nothing coloured may be left. Other ways to clear a row show the same.

```text
input: 2x2 "\x1b[44mabcdef\x1b[2J\x1b[m" resize 4x2 "\x1bc"

here:
   0 |    |
   1 |    |
     cursor (0, 0, false)

alacritty_terminal:
   0 |__  |
   1 |__  |
     cursor (0, 0, false)
```

## 26. The saved cursor follows its text in a resize

**No reference**. The other library keeps the saved row and column, which then are at another text.

```text
input: 4x3 "abcdef\x1b7" resize 8x3 "\x1b8"

here:
   0 |abcdef  |
   1 |        |
   2 |        |
     cursor (0, 6, false)

alacritty_terminal:
   0 |abcdef  |
   1 |        |
   2 |        |
     cursor (1, 2, false)
```

## 27. A lone byte from 0x80 to 0x9F is ill-formed UTF-8

Unicode, 3.9, recommends one U+FFFD for each maximal subpart of ill-formed text. The other library shows nothing for these bytes, though it does for 0xA0 to 0xFF.

```text
input: 4x1 "a\x85b"

here:
   0 |a�b |
     cursor (0, 3, false)

alacritty_terminal:
   0 |ab  |
     cursor (0, 2, false)
```

## 28. SGR 21 is a double underline

ECMA-48 8.3.117 and ctlseqs: "Ps = 21 -> Doubly-underlined". The other library ends bold.

```text
input: 4x1 "\x1b[1;21mx"

here:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {"bold", "double-underline"}

alacritty_terminal:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {}
```

## 29. The byte 0x9C inside a character doesn't end a DCS string

0x9C is ST as an 8-bit C1 control, but here it is the last byte of a character (U+D55C is ED 95 9C). ctlseqs: "It is not possible to use a C1 control obtained from decoding the UTF-8 text". The rest of the string must not reach the screen.

```text
input: 6x1 "\x1bPq\xed\x95\x9cab\x1b\\"

here:
   0 |      |
     cursor (0, 0, false)

alacritty_terminal:
   0 |ab    |
     cursor (0, 2, false)
```

## 30. A colour with a component over 255 is skipped as a whole

ctlseqs: "RGB values range from zero (0) to 255", and doesn't say what an invalid one does. **No reference** for that. The other library reads the components after it as attributes, here bold and underline.

```text
input: 4x1 "\x1b[38;2;300;1;4mx"

here:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {}

alacritty_terminal:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {"bold", "underline"}
```

## 31. Modes 47, 1047 and 1048

ctlseqs has 47 and 1047 (use the alternate screen buffer) and 1048 (save the cursor as in DECSC). The other library has only 1049.

```text
input: 4x1 "ab\x1b[?47hc"

here:
   0 |  c |
     cursor (0, 3, false)
     alternate screen: true

alacritty_terminal:
   0 |abc |
     cursor (0, 3, false)
     alternate screen: false
```

## 32. G2 and G3 can be used

ctlseqs: ESC N (SS2) and ESC O (SS3) take the next character from G2 and G3, and ESC n (LS2) and ESC o (LS3) put them into GL.

```text
input: 4x1 "\x1b*0\x1bNqq"

here:
   0 |─q  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |qq  |
     cursor (0, 2, false)
```

## 33. Designating any other set ends line drawing

ctlseqs, ESC ( C, lists the sets, such as K for German. This library has only the line drawing and the British one, and shows ASCII for the others, which most of their characters are. The other library ignores the sequence.

```text
input: 4x1 "\x1b(0q\x1b(Kq"

here:
   0 |─q  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |──  |
     cursor (0, 2, false)
```

## 34. Parameters after the 32nd are dropped, not the sequence

DEC parser: "If more than 16 parameters arrive, all the extra parameters are silently ignored." This library keeps 32.

```text
input: 4x1 "\x1b[1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1mx"

here:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {"bold"}

alacritty_terminal:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {}
```

## 35. DECCOLM is ignored

VT510, DECCOLM, changes the page to 132 columns and also clears it. ctlseqs has mode 40 to allow that, and this library, which never changes its own size, has neither. The other library clears the screen without the change of width.

```text
input: 4x1 "ab\x1b[?3h"

here:
   0 |ab  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |    |
     cursor (0, 2, false)
```

## 36. CSI T with five parameters doesn't scroll

ctlseqs: with five parameters it is "Initiate highlight mouse tracking (XTHIMOUSE)".

```text
input: 4x2 "ab\x1b[1;1;1;1;1T"

here:
   0 |ab  |
   1 |    |
     cursor (0, 2, false)

alacritty_terminal:
   0 |    |
   1 |ab  |
     cursor (0, 2, false)
```

## 37. The width of 24 rare characters

**No reference**: Unicode has no property for columns in a terminal. The rule here is in `tools/gen_width.py` and has one exception: the soft hyphen takes a column, as in Markus Kuhn's `wcwidth` (<https://www.cl.cam.ac.uk/~mgk25/ucs/wcwidth.c>). The other library uses the `unicode-width` crate, with more exceptions. Both use Unicode 18.0.0, and a test compares every character. Besides U+00AD, the others are U+0605, 070F, 0890, 0891, 08E2, 0D4E, 17A4, 17D8, 2D7F, A8FA, 111C2, 111C3, 113D1, 1193F, 11941, 11A84 to 11A89, 11D46 and 11F02.

```text
input: 4x1 "a\xc2\xadb"

here:
   0 |a­b |
     cursor (0, 3, false)

alacritty_terminal:
   0 |a­b  |
     cursor (0, 2, false)
```

## 38. The answer to DA

**No reference**: each terminal names itself. Here it is a VT220 with colour: ctlseqs has 62 for the VT220 with 22 for "ANSI color", and 1 for the VT220 in the secondary answer.

```text
input: 4x1 "\x1b[c\x1b[>c"

here:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?62;22c", reply "\u{1b}[>1;0;0c"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?6c", reply "\u{1b}[>0;2600;1c"
```

## 39. The cursor report counts rows as origin mode does

VT100, CPR: "The numbering of lines depends on the state of the Origin Mode (DECOM)." So the report is what CUP takes to come back to this row.

```text
input: 4x4 "\x1b[2;4r\x1b[?6h\x1b[2H\x1b[6n"

here:
   0 |    |
   1 |    |
   2 |    |
   3 |    |
     cursor (2, 0, false)
     events: reply "\u{1b}[2;1R"

alacritty_terminal:
   0 |    |
   1 |    |
   2 |    |
   3 |    |
     cursor (2, 0, false)
     events: reply "\u{1b}[3;1R"
```

## 40. The extended cursor report

ctlseqs, DECXCPR: "The response [row;column] is returned as CSI ? r ; c R". The other library doesn't answer.

```text
input: 4x1 "ab\x1b[?6n"

here:
   0 |ab  |
     cursor (0, 2, false)
     events: reply "\u{1b}[?1;3R"

alacritty_terminal:
   0 |ab  |
     cursor (0, 2, false)
     events: 
```

## 41. RIS resets the title

ctlseqs, RIS, is a "full reset". It doesn't speak of the title, so **no reference** for that.

```text
input: 4x1 "\x1b]2;a\x07\x1bc"

here:
   0 |    |
     cursor (0, 0, false)
     events: title "a", title ""

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: title "a"
```

## 42. The keyboard query answers with flags that were set without a push

kitty: the query is for "the current values of the flags".

```text
input: 4x1 "\x1b[=5u\x1b[?u"

here:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?5u"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?0u"
```

## 43. DECRQM knows modes 47 and 1047

VT510, DECRPM: 0 is "Mode not recognized" and 2 is "Reset", and this library has the modes.

```text
input: 4x1 "\x1b[?47$p"

here:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?47;2$y"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[?47;0$y"
```

## 44. What a title is made of

ctlseqs: a text parameter is "composed of printable characters", so control characters are left out, and the space stays. Ill-formed UTF-8 is U+FFFD, as on the screen. The other library leaves out the space at the ends, keeps control characters, and drops a title with ill-formed text or a part of it.

```text
input: 4x1 "\x1b]2; a\x7f\xc2\x9b\xff\x07"

here:
   0 |    |
     cursor (0, 0, false)
     events: title " a�"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: 
```

## 45. CAN and SUB drop an OSC string

VT100, CAN: "If sent during a control sequence, the sequence is immediately terminated and not executed."

```text
input: 4x1 "\x1b]2;a\x18"

here:
   0 |    |
     cursor (0, 0, false)
     events: 

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: title "a"
```

## 46. DECSTR has an effect

VT510, DECSTR, lists what it resets. Two choices: autowrap goes on, which is how this terminal starts, while the list has it off, as a VT510 starts; and an open hyperlink is closed, which the list is too old for.

```text
input: 4x2 "\x1b[1m\x1b[4h\x1b[!pa\ra"

here:
   0 |a   |
   1 |    |
     cursor (0, 1, false)
     pen: fg: bg: ul: {}

alacritty_terminal:
   0 |aa  |
   1 |    |
     cursor (0, 1, false)
     pen: fg: bg: ul: {"bold"}
```

## 47. DECRQSS, XTGETTCAP and DA3 get an answer

ctlseqs, DECRQSS: "xterm responds with DCS 1 $ r Pt ST for valid requests", XTGETTCAP: "DCS 1 + r Pt ST", and DA3: "DCS ! | D...D ST". An answer never has any of the text that was asked for.

```text
input: 4x1 "\x1b[1m\x1bP$qm\x1b\\\x1bP+q436F\x1b\\\x1b[=c"

here:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}P1$r0;1m\u{1b}\\", reply "\u{1b}P1+r436F=323536\u{1b}\\", reply "\u{1b}P!|00000000\u{1b}\\"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: 
```

## 48. Blinking and overlined text

ctlseqs: "Ps = 5 -> Blink", and ECMA-48 8.3.117 has 6 for a rapid blink and 53 for overlined. The other library leaves them out.

```text
input: 4x1 "\x1b[5;53mx"

here:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {"blink", "overline"}

alacritty_terminal:
   0 |x   |
     cursor (0, 1, false)
     pen: fg: bg: ul: {}
```

## 49. Selective erase leaves protected characters

VT510, DECSCA: DECSED and DECSEL "can only erase characters defined as erasable". The other library has neither.

```text
input: 4x1 "a\x1b[1\"qb\x1b[0\"qc\x1b[?2K"

here:
   0 | b  |
     cursor (0, 3, false)

alacritty_terminal:
   0 |abc |
     cursor (0, 3, false)
```

## 50. A prompt starts on a new line

Per Bothner's text on OSC 133 (<https://gitlab.freedesktop.org/Per_Bothner/specifications>): A, N and L do a "fresh-line", which is a CR and LF if the cursor isn't in the first column.

```text
input: 4x2 "ab\x1b]133;A\x07$"

here:
   0 |ab  |
   1 |$   |
     cursor (1, 1, false)

alacritty_terminal:
   0 |ab$ |
   1 |    |
     cursor (0, 3, false)
```

## 51. DECSTBM with a bottom margin beyond the page is ignored

DEC STD 070, 5-25, note 3: "If the value specified for the Bottom Margin is greater than the number of lines in the Logical Display Page, this control will be ignored (not executed)."

```text
input: 4x3 "ab\x1b[2;9r"

here:
   0 |ab  |
   1 |    |
   2 |    |
     cursor (0, 2, false)

alacritty_terminal:
   0 |ab  |
   1 |    |
   2 |    |
     cursor (0, 0, false)
```

## 52. `CSI ^` scrolls down

ctlseqs: "CSI Ps ^  Scroll down Ps lines (default = 1) (SD), ECMA-48." The first print of ECMA-48 has this final byte for SD.

```text
input: 4x2 "ab\x1b[^"

here:
   0 |    |
   1 |ab  |
     cursor (0, 2, false)

alacritty_terminal:
   0 |ab  |
   1 |    |
     cursor (0, 2, false)
```

## 53. Left and right margins, DECBI and DECFI

VT510, DECLRMM, DECSLRM, DECIC, DECDC, DECBI and DECFI. The other library has none of them. What the margins mean for the other controls is in DEC STD 070: printing, CR, BS and HT heed them only on the lines of the scroll region (5-139, 5-58, 5-63, 5-67), ICH, DCH, CUF and CUB on every line, and IND and RI scroll the region also with the cursor to the left or right of it (the table on 5-24).

```text
input: 6x3 "\x1b[?69h\x1b[2;4sabcdefgh"

here:
   0 |abcd  |
   1 | efg  |
   2 | h    |
     cursor (2, 2, false)

alacritty_terminal:
   0 |abcdef| wrapped
   1 |gh    |
   2 |      |
     cursor (1, 2, false)
```

## 54. Operations on rectangles

VT510, DECFRA, DECERA, DECSERA, DECCRA, DECCARA, DECRARA and DECSACE. The other library has none of them. This one can't tell a cell that was never written from a space, so a stream of positions (DECSACE 1) changes both. New cells have the pen's background, as they do for the other erasing controls.

```text
input: 6x2 "abcdef\x1b[42;1;2;1;3$x"

here:
   0 |a**def|
   1 |      |
     cursor (0, 5, true)

alacritty_terminal:
   0 |abcdef|
   1 |      |
     cursor (0, 5, true)
```

## 55. ED after a full row keeps its last character

Against DEC STD 070, by choice. It has EL and ED end a pending wrap, and they would then erase the last character. A program that fills a row and erases the rest of it loses a character that way. Here the cursor is after that character while a wrap is pending, and EL, ED, DECSEL and DECSED leave both alone. That is what xterm.js 6.0.0 does, and what programs that run in it are used to. The other library does it for EL and not for ED.

```text
input: 4x2 "abcd\x1b[JX"

here:
   0 |abcd| wrapped
   1 |X   |
     cursor (1, 1, false)

alacritty_terminal:
   0 |abc | wrapped
   1 |X   |
     cursor (1, 1, false)
```

## 56. A program can ask for modifyOtherKeys

ctlseqs, XTMODKEYS and XTQMODKEYS. The other library keeps the setting for its host and doesn't answer.

```text
input: 4x1 "\x1b[>4;2m\x1b[?4m"

here:
   0 |    |
     cursor (0, 0, false)
     events: reply "\u{1b}[>4;2m"

alacritty_terminal:
   0 |    |
     cursor (0, 0, false)
     events: 
```

## The same in both, without a reference

A comparison can't question what both do. In these cases no document was found that asks for it, and the behaviour here
was chosen or changed to be the same as in the other library:

- ED 2 moves the rows of the main screen to the scrollback, down to the last one in use, before it blanks them.
- A row counts as in use if it runs on into the next one, or if a space in it shows a colour or a line.
- After a resize, a cursor at the end of its text has a pending wrap only if that text fills the row.
- A cursor goes on having the last column, not one past it, when a wide character doesn't fit and autowrap is off.
- An unknown underline style (`4:9`) is a plain underline.
- Of a semicolon colour (`38;5;n`), each parameter's first subparameter counts, and an unknown kind of colour skips only
  the number of the kind.
- DECSCUSR 0 leaves the cursor to the host. ctlseqs has the blinking block for it, as for 1, and calls that the default.
- An ESC that starts another sequence than ST also ends an OSC string, which then counts.
- DECSC saves the open hyperlink and DECRC opens it again. SGR 0 leaves it open.
- An OSC 8 without its second semicolon is ignored.

## Limits

A program can't make this library's memory grow past these. The other library has limits of its own for some, which the
tests don't reach.

- 30 marks on a character, also of the characters that a cluster adds under mode 2027. More are dropped. The Stream-Safe Text Format of Unicode Standard Annex #15 has the number.
- 32 parameters of up to 65535 and 2 intermediate characters for a sequence.
- 4096 bytes of an OSC string, and of a DCS string that asks for something. The rest is read and dropped.
- 1 MiB of an OSC 52, whose text then is at most 768 KiB. A longer one copies nothing.
- 16 MiB of a string with a picture, if the host wants pictures. The rest of a longer one is dropped, and it shows nothing.
- 32 MiB for one picture, 10,000 pixels for each side, and what the host says for all pictures together. When there are more, one
  that nothing shows goes first, and then the oldest. A picture that is still coming in parts takes up to 32 MiB more.
- 1024 pictures and 1024 places for them on each screen, each of at most 1000 rows and columns. The oldest go first. Pictures
  also go with the last row of the scrollback that they are in.
- 256 answers to one string that asks for several colours or capabilities.
- 1024 bytes of a title, and 64 titles on the stack. The oldest goes first.
- 2083 bytes of a hyperlink's target and 250 of its `id`, the limits that OSC 8 gives for VTE. Text gets no link if one
  of them is longer.
- 4096 hyperlinks. Then those that no cell has are dropped, and if fewer than 1024 were, the oldest go until 3072 are
  left. Their text stays.
- 256 entries on each screen's stack of kitty keyboard flags. The oldest goes first, as kitty asks.
- The scrollback is limited in rows by whoever makes the terminal.
