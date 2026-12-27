//! One example for each deliberate difference. `docs/differences.md` is made from these.

use crate::reference::Reference;
use crate::snapshot::Snapshot;
use yeoul::Term;

pub enum Step {
    Feed(&'static str),
    Raw(&'static [u8]),
    Resize(usize, usize),
}

use Step::{Feed, Raw, Resize};

pub struct Case {
    /// The number that `known.rs` uses.
    pub number: u32,
    pub title: &'static str,
    pub size: (usize, usize),
    pub steps: &'static [Step],
    pub reason: &'static str,
}

impl Case {
    /// Both results, ours first.
    #[must_use]
    pub fn run(&self) -> (Snapshot, Snapshot) {
        let (cols, rows) = self.size;
        let mut ours = Term::new(cols, rows, 100);
        let mut theirs = Reference::new(cols, rows, 100);
        let mut events = Vec::new();
        for step in self.steps {
            match step {
                Feed(text) => {
                    events.extend(ours.feed(text.as_bytes()));
                    theirs.feed(text.as_bytes());
                }
                Raw(bytes) => {
                    events.extend(ours.feed(bytes));
                    theirs.feed(bytes);
                }
                Resize(cols, rows) => {
                    ours.resize(*cols, *rows);
                    theirs.resize(*cols, *rows);
                }
            }
        }
        let their_events = theirs.events();
        (
            Snapshot::of(&ours).with(events),
            theirs.snapshot().with(their_events),
        )
    }

    fn input(&self) -> String {
        let mut text = format!("{}x{}", self.size.0, self.size.1);
        for step in self.steps {
            match step {
                Feed(bytes) => text.push_str(&format!(" \"{}\"", bytes.as_bytes().escape_ascii())),
                Raw(bytes) => text.push_str(&format!(" \"{}\"", bytes.escape_ascii())),
                Resize(cols, rows) => text.push_str(&format!(" resize {cols}x{rows}")),
            }
        }
        text
    }
}

/// `docs/differences.md`.
#[must_use]
pub fn document() -> String {
    let mut text = String::from(
        "# Differences from alacritty_terminal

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
",
    );
    for case in CASES {
        let (ours, theirs) = case.run();
        text.push_str(&format!(
            "\n## {}. {}\n\n{}\n\n```text\ninput: {}\n\nhere:\n{}\nalacritty_terminal:\n{}```\n",
            case.number,
            case.title,
            case.reason,
            case.input(),
            ours.summary(&theirs),
            theirs.summary(&ours),
        ));
    }
    text.push_str(
        "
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
",
    );
    text
}

/// The characters whose width differs: first, last, ours, theirs.
pub const WIDTHS: &[(u32, u32, usize, usize)] = &[
    (0xad, 0xad, 1, 0),
    (0x605, 0x605, 1, 0),
    (0x70f, 0x70f, 1, 0),
    (0x890, 0x891, 1, 0),
    (0x8e2, 0x8e2, 1, 0),
    (0xd4e, 0xd4e, 1, 0),
    (0x17a4, 0x17a4, 1, 2),
    (0x17d8, 0x17d8, 1, 2),
    (0x2d7f, 0x2d7f, 0, 1),
    (0xa8fa, 0xa8fa, 1, 0),
    (0x111c2, 0x111c3, 1, 0),
    (0x113d1, 0x113d1, 1, 0),
    (0x1193f, 0x1193f, 1, 0),
    (0x11941, 0x11941, 1, 0),
    (0x11a84, 0x11a89, 1, 0),
    (0x11d46, 0x11d46, 1, 0),
    (0x11f02, 0x11f02, 1, 0),
];

pub const CASES: &[Case] = &[
    Case {
        number: 1,
        title: "LF, VT, FF, IND, NEL and RI end a pending wrap",
        size: (4, 3),
        steps: &[Feed("abcd\nX")],
        reason: "wraptest: DEC STD 070 lists LF, VT, FF, IND, RI and NEL among the operations that reset the last \
                 column flag, and the VT220, VT420, VT510 and xterm do so (\"NL cancels wrap\", \"RI cancels wrap\"). \
                 The next character then replaces the last column of the new row.",
    },
    Case {
        number: 2,
        title: "ECH, ICH, DCH and CBT end a pending wrap",
        size: (4, 2),
        steps: &[Feed("abcd\x1b[XX")],
        reason: "wraptest: DEC STD 070 lists ECH, ICH and DCH, and xterm and the VT510 agree for all but ICH, where the \
                 VT510 differs. xterm.js 6.0.0 does the same for all three. CBT moves the cursor, so it ends a pending \
                 wrap too. EL and ED are also in the list of STD 070, but not here: see 55.",
    },
    Case {
        number: 3,
        title: "HT and DECAWM off end a pending wrap",
        size: (4, 2),
        steps: &[Feed("abcd\tX")],
        reason: "DEC STD 070, D-13: the last column flag \"should also be reset by executing any control which potentially \
                 changes the Active Position from the end-of-line position\", and its list has HORIZONTAL_TAB and \
                 RESET_MODE (AUTO_WRAP_MODE). It adds that \"existing products vary widely\", and wraptest has the VT510 \
                 and xterm keep the flag at a tab. The other library goes to the next row.",
    },
    Case {
        number: 4,
        title: "DECALN resets the margins and homes the cursor",
        size: (3, 3),
        steps: &[Feed("\x1b[2;3r\x1b[2;2H\x1b#8")],
        reason: "VT510, DECALN: \"DECALN sets the margins to the extremes of the page, and moves the cursor to the home \
                 position.\"",
    },
    Case {
        number: 5,
        title: "DECSC and DECRC include origin mode and the set in GL",
        size: (4, 2),
        steps: &[Feed("\x1b)0\x0e\x1b7\x0f\x1b8q")],
        reason: "VT510, DECSC, saves the \"character sets (G0, G1, G2, or G3) currently in GL and GR\" and the \"state of \
                 origin mode (DECOM)\", and DECRC restores them. If origin mode comes back, the cursor also stays \
                 between the margins, as VT510, DECOM, requires.",
    },
    Case {
        number: 6,
        title: "CUU, CUD, CNL and CPL stop at the margins",
        size: (2, 4),
        steps: &[Feed("\x1b[1;2r\x1b[9B")],
        reason: "VT510, CUD: \"The cursor stops at the bottom margin. If the cursor is already below the bottom margin, \
                 then the cursor stops at the bottom line.\" CUU says the same of the top margin.",
    },
    Case {
        number: 7,
        title: "DCH never deletes before the cursor",
        size: (6, 1),
        steps: &[Feed("abcdef\x1b[4G\x1b[5P")],
        reason: "VT510, DCH: \"If Pn is greater than the number of characters between the cursor and the right margin, \
                 then DCH only deletes the remaining characters.\"",
    },
    Case {
        number: 8,
        title: "IL and DL move the cursor to the first column",
        size: (4, 2),
        steps: &[Feed("abc\x1b[L")],
        reason: "ECMA-48 8.3.67 (IL) and 8.3.32 (DL): the active position \"is moved to the line home position in the \
                 active line\".",
    },
    Case {
        number: 9,
        title: "DL on the first row deletes, and adds nothing to the scrollback",
        size: (4, 2),
        steps: &[Feed("ab\r\ncd\x1b[H\x1b[M")],
        reason: "ECMA-48 8.3.32: DL causes the lines \"to be removed\". No reference speaks of scrollback here.",
    },
    Case {
        number: 10,
        title: "REP repeats the character that was printed",
        size: (4, 1),
        steps: &[Feed("q\x1b(0\x1b[b")],
        reason: "**No reference**: ECMA-48 8.3.103 leaves REP undefined after a control function, such as this change of \
                 character set. Here the character shown is repeated, and after RIS there is none.",
    },
    Case {
        number: 11,
        title: "DECSTBM with a top margin on the last row is ignored",
        size: (4, 2),
        steps: &[Feed("ab\x1b[2;3r")],
        reason: "VT510, DECSTBM: the top margin \"must be less than the bottom margin\", and the largest region is the \
                 page. So the bottom margin here is 2, and the sequence is invalid.",
    },
    Case {
        number: 12,
        title: "Resetting origin mode homes the cursor",
        size: (4, 2),
        steps: &[Feed("\r\nab\x1b[?6l")],
        reason: "VT510, DECOM: \"When DECOM is reset, the home cursor position is at the upper-left corner of the \
                 screen.\" The page gives the home position for both settings, and this library moves there for both. The \
                 page doesn't say outright that the reset moves the cursor.",
    },
    Case {
        number: 13,
        title: "LNM has an effect",
        size: (4, 2),
        steps: &[Feed("\x1b[20hab\n")],
        reason: "VT510, LNM: \"If LNM is set, then the cursor moves to the first column on the next line when the terminal \
                 receives an LF, FF, or VT character.\" The other library keeps the mode, but it changes nothing.",
    },
    Case {
        number: 14,
        title: "A wrap mark doesn't move with the cells",
        size: (4, 2),
        steps: &[Feed("abcdef\x1b[H\x1b[P\x1b[@")],
        reason: "**No reference**. The mark says that the row's last column ran on into the next row. DCH replaced that \
                 column, so the row no longer runs on, and ICH doesn't bring that back.",
    },
    Case {
        number: 15,
        title: "Relative movement in origin mode is relative",
        size: (2, 6),
        steps: &[Feed("\x1b[3;6r\x1b[?6h\x1b[B")],
        reason: "VT510, CUD, moves the cursor \"down a specified number of lines\", here by 1 from row 2. The other library \
                 adds the top margin again. CUU, CNL, CPL, VPR, CHA and HPA show the same.",
    },
    Case {
        number: 16,
        title: "ED 2 on an empty screen adds nothing to the scrollback",
        size: (4, 2),
        steps: &[Feed("\x1b[2J")],
        reason: "**No reference**: ED only says what is erased. Both libraries first move the rows in use to the \
                 scrollback, so that they aren't lost. Here an empty screen has none. The same goes for what a resize \
                 left over in an empty row.",
    },
    Case {
        number: 17,
        title: "CBT without a tab stop goes to the first column",
        size: (6, 1),
        steps: &[Feed("\x1b[3gabc\x1b[Z")],
        reason: "VT510, CBT: \"If an attempt is made to move the active position past the first character position on the \
                 line, then the active position stays at column one.\"",
    },
    Case {
        number: 18,
        title: "ED 1 on the second row erases the first",
        size: (4, 2),
        steps: &[Feed("ab\r\ncd\x1b[1J")],
        reason: "VT510, ED 1, erases \"from the beginning of the display through the cursor\".",
    },
    Case {
        number: 19,
        title: "Kitty keyboard flags set without a push survive a push and pop",
        size: (2, 1),
        steps: &[Feed("\x1b[=1u\x1b[>2u\x1b[<u")],
        reason: "kitty: a push puts \"the current flags onto a stack\", so that a pop brings them back, and the main and \
                 the alternate screen \"must maintain their own, independent, keyboard mode stacks\". The other library \
                 also drops flags that were set without a push when the screens are swapped.",
    },
    Case {
        number: 20,
        title: "A wide character that wraps marks the row it left",
        size: (4, 3),
        steps: &[Feed("\r\nx한\x1b[Habc글")],
        reason: "**No reference**. The first row's last column is empty as the wide character didn't fit. The other \
                 library drops that mark if the character lands on another wide one, and a later resize then puts a \
                 space into the text.",
    },
    Case {
        number: 21,
        title: "That mark stays when the wide character is overwritten",
        size: (4, 2),
        steps: &[Feed("abc한\rx")],
        reason: "**No reference**. No program has written a space there, so a resize shouldn't add one to the text.",
    },
    Case {
        number: 22,
        title: "Half a wide character never stays behind",
        size: (6, 1),
        steps: &[Feed("a한b\x1b[3G\x1b[X")],
        reason: "**No reference**. ECH erased the second half, and the first can't be shown without it, so it becomes a \
                 blank. The same goes for EL, ED, ICH, DCH and insert mode. The other library keeps one half, or erases \
                 a neighbour in insert mode.",
    },
    Case {
        number: 23,
        title: "Insert mode also inserts a wide character that wraps",
        size: (4, 2),
        steps: &[Feed("\r\nxy\x1b[H\x1b[4habc한")],
        reason: "VT510, IRM: \"If IRM mode is set, then new characters move characters in page memory to the right.\" The \
                 other library overwrites the start of the next row.",
    },
    Case {
        number: 24,
        title: "Where rows go when the width changes",
        size: (5, 3),
        steps: &[Feed("plp"), Resize(2, 3)],
        reason: "**No reference**: no document covers reflow. Here empty rows below the cursor make room before anything \
                 goes to the scrollback, the text of each line stays whole, and the cursor stays on its character. If that \
                 character leaves the screen at the top, the cursor is in the first row. Spaces at the end of a line \
                 aren't text, so a cursor after them can come closer to the text. With fewer rows, those below the \
                 cursor are cut off first. The random tests check this for the library alone, also with output after the \
                 resize. Where the two libraries place the rows differently, a random program that runs on both ends, \
                 as nothing after it can be compared. With a scrollback that stays, for programs in a console \
                 of Windows, the cell of the cursor is text too, as it is there. A cursor right after a line that fills \
                 its row is then in the next row, which was seen in what the console draws after a resize.",
    },
    Case {
        number: 24,
        title: "Lines stay whole when the width changes",
        size: (4, 3),
        steps: &[Feed("abcdefghijklmnop\x1b[H"), Resize(8, 3)],
        reason: "**No reference** for the layout, but here the other library puts an empty row into the middle of a line.",
    },
    Case {
        number: 25,
        title: "No old colours after widening",
        size: (2, 2),
        steps: &[
            Feed("\x1b[44mabcdef\x1b[2J\x1b[m"),
            Resize(4, 2),
            Feed("\x1bc"),
        ],
        reason: "ctlseqs, RIS, is a \"full reset\", so nothing coloured may be left. Other ways to clear a row show the same.",
    },
    Case {
        number: 26,
        title: "The saved cursor follows its text in a resize",
        size: (4, 3),
        steps: &[Feed("abcdef\x1b7"), Resize(8, 3), Feed("\x1b8")],
        reason: "**No reference**. The other library keeps the saved row and column, which then are at another text.",
    },
    Case {
        number: 27,
        title: "A lone byte from 0x80 to 0x9F is ill-formed UTF-8",
        size: (4, 1),
        steps: &[Raw(b"a\x85b")],
        reason: "Unicode, 3.9, recommends one U+FFFD for each maximal subpart of ill-formed text. The other library shows \
                 nothing for these bytes, though it does for 0xA0 to 0xFF.",
    },
    Case {
        number: 28,
        title: "SGR 21 is a double underline",
        size: (4, 1),
        steps: &[Feed("\x1b[1;21mx")],
        reason: "ECMA-48 8.3.117 and ctlseqs: \"Ps = 21 -> Doubly-underlined\". The other library ends bold.",
    },
    Case {
        number: 29,
        title: "The byte 0x9C inside a character doesn't end a DCS string",
        size: (6, 1),
        steps: &[Feed("\x1bPq한ab\x1b\\")],
        reason: "0x9C is ST as an 8-bit C1 control, but here it is the last byte of a character (U+D55C is ED 95 9C). \
                 ctlseqs: \"It is not possible to use a C1 control obtained from decoding the UTF-8 text\". The rest of \
                 the string must not reach the screen.",
    },
    Case {
        number: 30,
        title: "A colour with a component over 255 is skipped as a whole",
        size: (4, 1),
        steps: &[Feed("\x1b[38;2;300;1;4mx")],
        reason: "ctlseqs: \"RGB values range from zero (0) to 255\", and doesn't say what an invalid one does. **No \
                 reference** for that. The other library reads the components after it as attributes, here bold and \
                 underline.",
    },
    Case {
        number: 31,
        title: "Modes 47, 1047 and 1048",
        size: (4, 1),
        steps: &[Feed("ab\x1b[?47hc")],
        reason: "ctlseqs has 47 and 1047 (use the alternate screen buffer) and 1048 (save the cursor as in DECSC). The \
                 other library has only 1049.",
    },
    Case {
        number: 32,
        title: "G2 and G3 can be used",
        size: (4, 1),
        steps: &[Feed("\x1b*0\x1bNqq")],
        reason: "ctlseqs: ESC N (SS2) and ESC O (SS3) take the next character from G2 and G3, and ESC n (LS2) and ESC o \
                 (LS3) put them into GL.",
    },
    Case {
        number: 33,
        title: "Designating any other set ends line drawing",
        size: (4, 1),
        steps: &[Feed("\x1b(0q\x1b(Kq")],
        reason: "ctlseqs, ESC ( C, lists the sets, such as K for German. This library has only the line drawing and \
                 the British one, and shows ASCII for the others, which most of their characters are. The other library \
                 ignores the sequence.",
    },
    Case {
        number: 34,
        title: "Parameters after the 32nd are dropped, not the sequence",
        size: (4, 1),
        steps: &[Feed(
            "\x1b[1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1;1mx",
        )],
        reason: "DEC parser: \"If more than 16 parameters arrive, all the extra parameters are silently ignored.\" This \
                 library keeps 32.",
    },
    Case {
        number: 35,
        title: "DECCOLM is ignored",
        size: (4, 1),
        steps: &[Feed("ab\x1b[?3h")],
        reason: "VT510, DECCOLM, changes the page to 132 columns and also clears it. ctlseqs has mode 40 to allow that, \
                 and this library, which never changes its own size, has neither. The other library clears the screen \
                 without the change of width.",
    },
    Case {
        number: 36,
        title: "CSI T with five parameters doesn't scroll",
        size: (4, 2),
        steps: &[Feed("ab\x1b[1;1;1;1;1T")],
        reason: "ctlseqs: with five parameters it is \"Initiate highlight mouse tracking (XTHIMOUSE)\".",
    },
    Case {
        number: 37,
        title: "The width of 24 rare characters",
        size: (4, 1),
        steps: &[Feed("a\u{ad}b")],
        reason: "**No reference**: Unicode has no property for columns in a terminal. The rule here is in \
                 `tools/gen_width.py` and has one exception: the soft hyphen takes a column, as in Markus Kuhn's \
                 `wcwidth` (<https://www.cl.cam.ac.uk/~mgk25/ucs/wcwidth.c>). The other library \
                 uses the `unicode-width` crate, with more exceptions. Both use Unicode 18.0.0, and a test compares every \
                 character. Besides U+00AD, the others are U+0605, 070F, 0890, 0891, 08E2, 0D4E, 17A4, 17D8, 2D7F, A8FA, \
                 111C2, 111C3, 113D1, 1193F, 11941, 11A84 to 11A89, 11D46 and 11F02.",
    },
    Case {
        number: 38,
        title: "The answer to DA",
        size: (4, 1),
        steps: &[Feed("\x1b[c\x1b[>c")],
        reason: "**No reference**: each terminal names itself. Here it is a VT220 with colour: ctlseqs has 62 for the \
                 VT220 with 22 for \"ANSI color\", and 1 for the VT220 in the secondary answer.",
    },
    Case {
        number: 39,
        title: "The cursor report counts rows as origin mode does",
        size: (4, 4),
        steps: &[Feed("\x1b[2;4r\x1b[?6h\x1b[2H\x1b[6n")],
        reason: "VT100, CPR: \"The numbering of lines depends on the state of the Origin Mode (DECOM).\" So the report is \
                 what CUP takes to come back to this row.",
    },
    Case {
        number: 40,
        title: "The extended cursor report",
        size: (4, 1),
        steps: &[Feed("ab\x1b[?6n")],
        reason: "ctlseqs, DECXCPR: \"The response [row;column] is returned as CSI ? r ; c R\". The other library doesn't \
                 answer.",
    },
    Case {
        number: 41,
        title: "RIS resets the title",
        size: (4, 1),
        steps: &[Feed("\x1b]2;a\x07\x1bc")],
        reason: "ctlseqs, RIS, is a \"full reset\". It doesn't speak of the title, so **no reference** for that.",
    },
    Case {
        number: 42,
        title: "The keyboard query answers with flags that were set without a push",
        size: (4, 1),
        steps: &[Feed("\x1b[=5u\x1b[?u")],
        reason: "kitty: the query is for \"the current values of the flags\".",
    },
    Case {
        number: 43,
        title: "DECRQM knows modes 47 and 1047",
        size: (4, 1),
        steps: &[Feed("\x1b[?47$p")],
        reason: "VT510, DECRPM: 0 is \"Mode not recognized\" and 2 is \"Reset\", and this library has the modes.",
    },
    Case {
        number: 44,
        title: "What a title is made of",
        size: (4, 1),
        steps: &[Raw(b"\x1b]2; a\x7f\xc2\x9b\xff\x07")],
        reason: "ctlseqs: a text parameter is \"composed of printable characters\", so control characters are left out, and \
                 the space stays. Ill-formed UTF-8 is U+FFFD, as on the screen. The other library leaves out the space at \
                 the ends, keeps control characters, and drops a title with ill-formed text or a part of it.",
    },
    Case {
        number: 45,
        title: "CAN and SUB drop an OSC string",
        size: (4, 1),
        steps: &[Feed("\x1b]2;a\x18")],
        reason: "VT100, CAN: \"If sent during a control sequence, the sequence is immediately terminated and not executed.\"",
    },
    Case {
        number: 46,
        title: "DECSTR has an effect",
        size: (4, 2),
        steps: &[Feed("\x1b[1m\x1b[4h\x1b[!pa\ra")],
        reason: "VT510, DECSTR, lists what it resets. Two choices: autowrap goes on, which is how this terminal starts, \
                 while the list has it off, as a VT510 starts; and an open hyperlink is closed, which the list is too old \
                 for.",
    },
    Case {
        number: 47,
        title: "DECRQSS, XTGETTCAP and DA3 get an answer",
        size: (4, 1),
        steps: &[Feed("\x1b[1m\x1bP$qm\x1b\\\x1bP+q436F\x1b\\\x1b[=c")],
        reason: "ctlseqs, DECRQSS: \"xterm responds with DCS 1 $ r Pt ST for valid requests\", XTGETTCAP: \"DCS 1 + r Pt \
                 ST\", and DA3: \"DCS ! | D...D ST\". An answer never has any of the text that was asked for.",
    },
    Case {
        number: 48,
        title: "Blinking and overlined text",
        size: (4, 1),
        steps: &[Feed("\x1b[5;53mx")],
        reason: "ctlseqs: \"Ps = 5 -> Blink\", and ECMA-48 8.3.117 has 6 for a rapid blink and 53 for overlined. The other \
                 library leaves them out.",
    },
    Case {
        number: 49,
        title: "Selective erase leaves protected characters",
        size: (4, 1),
        steps: &[Feed("a\x1b[1\"qb\x1b[0\"qc\x1b[?2K")],
        reason: "VT510, DECSCA: DECSED and DECSEL \"can only erase characters defined as erasable\". The other library has \
                 neither.",
    },
    Case {
        number: 50,
        title: "A prompt starts on a new line",
        size: (4, 2),
        steps: &[Feed("ab\x1b]133;A\x07$")],
        reason: "Per Bothner's text on OSC 133 (<https://gitlab.freedesktop.org/Per_Bothner/specifications>): A, N and L do \
                 a \"fresh-line\", which is a CR and LF if the cursor isn't in the first column.",
    },
    Case {
        number: 51,
        title: "DECSTBM with a bottom margin beyond the page is ignored",
        size: (4, 3),
        steps: &[Feed("ab\x1b[2;9r")],
        reason: "DEC STD 070, 5-25, note 3: \"If the value specified for the Bottom Margin is greater than the number of \
                 lines in the Logical Display Page, this control will be ignored (not executed).\"",
    },
    Case {
        number: 52,
        title: "`CSI ^` scrolls down",
        size: (4, 2),
        steps: &[Feed("ab\x1b[^")],
        reason: "ctlseqs: \"CSI Ps ^  Scroll down Ps lines (default = 1) (SD), ECMA-48.\" The first print of ECMA-48 has \
                 this final byte for SD.",
    },
    Case {
        number: 53,
        title: "Left and right margins, DECBI and DECFI",
        size: (6, 3),
        steps: &[Feed("\x1b[?69h\x1b[2;4sabcdefgh")],
        reason: "VT510, DECLRMM, DECSLRM, DECIC, DECDC, DECBI and DECFI. The other library has none of them. What the margins \
                 mean for the other controls is in DEC STD 070: printing, CR, BS and HT heed them only on the lines of \
                 the scroll region (5-139, 5-58, 5-63, 5-67), ICH, DCH, CUF and CUB on every line, and IND and RI scroll \
                 the region also with the cursor to the left or right of it (the table on 5-24).",
    },
    Case {
        number: 54,
        title: "Operations on rectangles",
        size: (6, 2),
        steps: &[Feed("abcdef\x1b[42;1;2;1;3$x")],
        reason: "VT510, DECFRA, DECERA, DECSERA, DECCRA, DECCARA, DECRARA and DECSACE. The other library has none of them. \
                 This one can't tell a cell that was never written from a space, so a stream of positions (DECSACE 1) \
                 changes both. New cells have the pen's background, as they do for the other erasing controls.",
    },
    Case {
        number: 55,
        title: "ED after a full row keeps its last character",
        size: (4, 2),
        steps: &[Feed("abcd\x1b[JX")],
        reason: "Against DEC STD 070, by choice. It has EL and ED end a pending wrap, and they would then erase the last \
                 character. A program that fills a row and erases the rest of it loses a character that way. Here the \
                 cursor is after that character while a wrap is pending, and EL, ED, DECSEL and DECSED leave both \
                 alone. That is what xterm.js 6.0.0 does, and what programs that run in it are used to. The other \
                 library does it for EL and not for ED.",
    },
    Case {
        number: 56,
        title: "A program can ask for modifyOtherKeys",
        size: (4, 1),
        steps: &[Feed("\x1b[>4;2m\x1b[?4m")],
        reason: "ctlseqs, XTMODKEYS and XTQMODKEYS. The other library keeps the setting for its host and doesn't answer.",
    },
];
