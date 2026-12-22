//! Left and right margins (DECLRMM, DECSLRM), from the text of DEC STD 070 and the VT510 manual.

use rattle_vt::{CellWidth, Color, Event, Term};

fn run(cols: usize, rows: usize, input: &str) -> Term {
    let mut term = Term::new(cols, rows, 100);
    term.feed(input.as_bytes());
    term
}

/// The visible rows, joined with `/`.
fn screen(term: &Term) -> String {
    let text = term.text();
    text[..text.len() - 1].replace('\n', "/")
}

fn at(term: &Term) -> (usize, usize) {
    (term.cursor().row, term.cursor().col)
}

/// Rows 2 to 4 of 5 and columns 3 to 6 of 8 between the margins, on a full screen.
const FULL: &str = "\x1b[?7labcdefgh\r\nijklmnop\r\nqrstuvwx\r\nyz012345\r\nABCDEFGH\x1b[?7h";
const REGION: &str = "\x1b[2;4r\x1b[?69h\x1b[3;6s";

#[track_caller]
fn check(input: &str, text: &str, cursor: (usize, usize)) {
    let term = run(8, 5, &format!("{FULL}{REGION}{input}"));
    assert_eq!((screen(&term).as_str(), at(&term)), (text, cursor));
}

/// The same on an empty screen.
#[track_caller]
fn check_empty(input: &str, text: &str, cursor: (usize, usize)) {
    let term = run(8, 5, &format!("{REGION}{input}"));
    assert_eq!((screen(&term).as_str(), at(&term)), (text, cursor));
}

#[track_caller]
fn moves(input: &str, cursor: (usize, usize)) {
    let term = run(8, 5, &format!("{REGION}{input}"));
    assert_eq!(at(&term), cursor, "{input:?}");
}

#[test]
fn setting_them() {
    let sides = |input: &str| run(8, 5, input).side_margins();
    assert_eq!(sides("\x1b[3;6s"), (0, 8), "only under DECLRMM");
    assert_eq!(sides("\x1b[?69h"), (0, 8));
    assert_eq!(sides("\x1b[?69h\x1b[3;6s"), (2, 6));
    assert_eq!(sides("\x1b[?69h\x1b[3s"), (2, 8));
    assert_eq!(sides("\x1b[?69h\x1b[;6s"), (0, 6));
    assert_eq!(sides("\x1b[?69h\x1b[3;6s\x1b[s"), (0, 8));
    // STD 070, 5-27, notes 2 and 3: these are ignored.
    for bad in ["6;6", "7;6", "3;9", "9"] {
        let term = run(8, 5, &format!("\x1b[?69h\x1b[3;6s\x1b[2;2H\x1b[{bad}s"));
        assert_eq!((term.side_margins(), at(&term)), ((2, 6), (1, 1)), "{bad}");
    }
    // Note 1: the cursor goes home, "obeying Origin Mode".
    moves("\x1b[3;3H\x1b[3;6s", (0, 0));
    moves("\x1b[?6h\x1b[2;2H\x1b[3;6s", (1, 2));
    // "When DECLRMM is reset [...] the margins are set to the page borders".
    assert_eq!(sides("\x1b[?69h\x1b[3;6s\x1b[?69l"), (0, 8));
    assert_eq!(sides("\x1b[?69h\x1b[3;6s\x1b[?69l\x1b[?69h"), (0, 8));
    // DECSTR and DECALN reset them too, and so do RIS and a new size.
    assert_eq!(sides("\x1b[?69h\x1b[3;6s\x1b[!p"), (0, 8));
    assert_eq!(sides("\x1b[?69h\x1b[3;6s\x1b#8"), (0, 8));
    let term = run(8, 5, "\x1b[?69h\x1b[3;6s\x1bc");
    assert!(term.side_margins() == (0, 8) && !term.modes().left_right_margins);
    let mut term = run(8, 5, "\x1b[?69h\x1b[3;6s");
    term.resize(9, 5);
    assert_eq!(term.side_margins(), (0, 9));
    // Without the mode, CSI s still saves the cursor.
    let term = run(8, 5, "\x1b[2;3H\x1b[s\x1b[H\x1b[u");
    assert_eq!(at(&term), (1, 2));
}

#[test]
fn reports() {
    let reply = |input: &str| {
        let mut term = Term::new(8, 5, 0);
        match term.feed(input.as_bytes()).as_slice() {
            [Event::Reply(text)] => text.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(reply("\x1b[?69$p"), "\x1b[?69;2$y");
    assert_eq!(reply("\x1b[?69h\x1b[?69$p"), "\x1b[?69;1$y");
    assert_eq!(
        reply(&format!("{REGION}\x1bP$qs\x1b\\")),
        "\x1bP1$r3;6s\x1b\\"
    );
    assert_eq!(reply("\x1bP$qs\x1b\\"), "\x1bP1$r1;8s\x1b\\");
    // CPR counts from both margins in origin mode.
    let report = reply(&format!("{REGION}\x1b[?6h\x1b[2;3H\x1b[6n"));
    assert_eq!(report, "\x1b[2;3R");
}

#[test]
fn origin_mode() {
    moves("\x1b[?6h", (1, 2));
    moves("\x1b[?6h\x1b[2;2H", (2, 3));
    moves("\x1b[?6h\x1b[99;99H", (3, 5));
    moves("\x1b[?6h\x1b[2G", (1, 3));
    moves("\x1b[?6h\x1b[2;2H\x1b[3d", (3, 3));
    moves("\x1b[?6h\x1b[9a", (1, 5));
    // A cursor that comes back goes to the closest place inside.
    moves("\x1b[1;1H\x1b7\x1b[?6h\x1b8", (0, 0));
    moves("\x1b[?6h\x1b[3;4H\x1b7\x1b[4;5s\x1b[2;3r\x1b8", (2, 4));
}

#[test]
fn printing() {
    // Between the margins: from the right margin to the left one.
    check_empty("\x1b[2;3Habcdef", "/  abcd/  ef//", (2, 4));
    // STD 070, 5-139: "If the Active Position is within the Scroll Area, it will advance to the Right Margin", also
    // from the left of the area.
    check_empty("\x1b[2;1Habcdefgh", "/abcdef/  gh//", (2, 4));
    // From the right of it to the last column, and then to the left margin.
    check_empty("\x1b[2;7Habc", "/      ab/  c//", (2, 3));
    // Above and below, the last column and the first one count.
    check_empty("\x1b[1;5Habcdef", "    abcd/ef///", (1, 2));
    check_empty("\x1b[5;5Habcdef", "////ef  abcd", (4, 2));
    // It scrolls at the bottom margin, only what is between the margins, and nothing goes to the scrollback.
    check(
        "\x1b[4;5HXYZ",
        "abcdefgh/ijstuvop/qr01XYwx/yzZ   45/ABCDEFGH",
        (3, 3),
    );
    let term = run(8, 5, &format!("{FULL}\x1b[?69h\x1b[3;6s\x1b[5;6HXY"));
    assert_eq!(term.grid().history_len(), 0);
    // Without autowrap the last column of the area is written over.
    check_empty("\x1b[?7l\x1b[2;3Habcdef", "/  abcf///", (1, 5));
    // Insert mode moves up to the margin.
    check(
        "\x1b[4h\x1b[2;4HXY",
        "abcdefgh/ijkXYlop/qrstuvwx/yz012345/ABCDEFGH",
        (1, 5),
    );
    check(
        "\x1b[4h\x1b[2;7HX",
        "abcdefgh/ijklmnXo/qrstuvwx/yz012345/ABCDEFGH",
        (1, 7),
    );
    check(
        "\x1b[4h\x1b[1;4HXY",
        "abcXYdef/ijklmnop/qrstuvwx/yz012345/ABCDEFGH",
        (0, 5),
    );
}

/// A line runs on in the next one only from the last column to the first.
#[test]
fn what_counts_as_one_line() {
    let wrapped = |input: &str| {
        let term = run(8, 5, &format!("{REGION}{input}"));
        (0..5)
            .map(|row| term.row(row).unwrap().is_wrapped())
            .collect::<Vec<_>>()
    };
    assert_eq!(wrapped("\x1b[2;3Habcdef"), [false; 5]);
    assert_eq!(wrapped("\x1b[2;7Habc"), [false; 5]);
    assert_eq!(wrapped("\x1b[1;7Habc"), [true, false, false, false, false]);
    let mut term = run(8, 5, &format!("{REGION}\x1b[2;3Habcdef"));
    term.resize(4, 5);
    assert_eq!(screen(&term).replace(' ', ""), "/ab/cd/ef/");
}

#[test]
fn wide_characters_at_the_margins() {
    // One column is left before the margin.
    check_empty("\x1b[2;3Habc한d", "/  abc/  한d//", (2, 5));
    let term = run(8, 5, &format!("{REGION}\x1b[2;3Habc한"));
    assert!(!term.row(1).unwrap().is_wide_pushed());
    // A margin that runs through wide characters: what scrolls takes its half away, and the other becomes a space.
    let text = "\x1b[2;2H한ab한\x1b[3;2H글cd글\x1b[4;2H漢ef漢";
    let term = run(8, 5, &format!("{text}{REGION}\x1b[4;3H\n"));
    assert_eq!(screen(&term), "/   cd/   ef//");
    for row in 1..4 {
        for cell in term.row(row).unwrap().cells() {
            assert_eq!(cell.width, CellWidth::Single);
        }
    }
    // Whole ones inside move whole, with their marks.
    let term = run(8, 5, &format!("{REGION}\x1b[3;3H한e\u{301}\x1b[2;3H\x1b[M"));
    assert_eq!(screen(&term), "/  한e\u{301}///");
    let term = run(8, 5, &format!("{REGION}\x1b[2;3H한e\u{301}\x1b[2;3H\x1b[@"));
    assert_eq!(screen(&term), "/   한e\u{301}///");
    // The last one has no room.
    let term = run(8, 5, &format!("{REGION}\x1b[2;3Hab한\x1b[2;3H\x1b[@"));
    assert_eq!(screen(&term), "/   ab///");
    // Insert mode and a wide character that crosses the margin.
    let term = run(8, 5, &format!("\x1b[2;6H한{REGION}\x1b[4h\x1b[2;3Ha"));
    assert_eq!(screen(&term), "/  a///");
}

/// A cluster that gets wider at the right margin goes to the next line between the margins.
#[test]
fn clusters_at_the_margin() {
    check_empty("\x1b[?2027h\x1b[2;6H❤\u{fe0f}x", "//  ❤\u{fe0f}x//", (2, 5));
    check_empty(
        "\x1b[?2027h\x1b[2;5H❤\u{fe0f}x",
        "/    ❤\u{fe0f}/  x//",
        (2, 3),
    );
}

#[test]
fn moving() {
    // CUF, 5-45: from the left or between, it stops at the right margin; from beyond, at the last column.
    moves("\x1b[2;1H\x1b[9C", (1, 5));
    moves("\x1b[2;4H\x1b[9C", (1, 5));
    moves("\x1b[1;4H\x1b[9C", (0, 5));
    moves("\x1b[2;7H\x1b[9C", (1, 7));
    // CUB likewise.
    moves("\x1b[2;8H\x1b[9D", (1, 2));
    moves("\x1b[1;4H\x1b[9D", (0, 2));
    moves("\x1b[2;2H\x1b[9D", (1, 0));
    // BS, 5-63: "at or inside the Left Margin and within the Scroll Area".
    moves("\x1b[2;4H\x08\x08\x08", (1, 2));
    moves("\x1b[2;2H\x08\x08", (1, 0));
    moves("\x1b[1;4H\x08\x08\x08", (0, 0));
    // CR: "before the left margin, or outside the top and bottom margins", to the first column.
    moves("\x1b[2;5H\r", (1, 2));
    moves("\x1b[2;8H\r", (1, 2));
    moves("\x1b[2;2H\r", (1, 0));
    moves("\x1b[1;5H\r", (0, 0));
    // NEL is CR and LF, CNL and CPL go to where CR goes.
    moves("\x1b[2;5H\x1bE", (2, 2));
    moves("\x1b[2;5H\x1b[E", (2, 2));
    moves("\x1b[3;5H\x1b[F", (1, 2));
    // CUP doesn't care for the margins without origin mode.
    moves("\x1b[5;8H", (4, 7));
    // A prompt's new line starts where CR goes.
    moves("\x1b[2;3H\x1b]133;A\x07", (1, 2));
    moves("\x1b[2;4H\x1b]133;A\x07", (2, 2));
}

/// HT, 5-67: the right margin stops it "within the Scroll Area".
#[test]
fn tabs() {
    let region = "\x1b[2;4r\x1b[?69h\x1b[3;12s";
    let after = |input: &str| at(&run(30, 5, &format!("{region}{input}")));
    assert_eq!(after("\x1b[2;3H\t"), (1, 8));
    assert_eq!(after("\x1b[2;3H\t\t"), (1, 11));
    assert_eq!(after("\x1b[2;3H\x1b[9I"), (1, 11));
    assert_eq!(after("\x1b[2;13H\t"), (1, 16));
    assert_eq!(after("\x1b[1;3H\t\t"), (0, 16));
}

#[test]
fn changing_characters() {
    // ICH and DCH: any line, but only between the left and right margins.
    check(
        "\x1b[1;4H\x1b[@",
        "abc degh/ijklmnop/qrstuvwx/yz012345/ABCDEFGH",
        (0, 3),
    );
    check(
        "\x1b[2;4H\x1b[9@",
        "abcdefgh/ijk   op/qrstuvwx/yz012345/ABCDEFGH",
        (1, 3),
    );
    check(
        "\x1b[2;3H\x1b[2P",
        "abcdefgh/ijmn  op/qrstuvwx/yz012345/ABCDEFGH",
        (1, 2),
    );
    check(
        "\x1b[2;3H\x1b[9P",
        "abcdefgh/ij    op/qrstuvwx/yz012345/ABCDEFGH",
        (1, 2),
    );
    for col in [2, 7] {
        let input = format!("\x1b[2;{col}H\x1b[P\x1b[@");
        check(&input, &FULL_TEXT.join("/"), (1, col - 1));
    }
    // ECH and EL don't care.
    check(
        "\x1b[2;5H\x1b[4X",
        "abcdefgh/ijkl/qrstuvwx/yz012345/ABCDEFGH",
        (1, 4),
    );
    check(
        "\x1b[2;5H\x1b[K",
        "abcdefgh/ijkl/qrstuvwx/yz012345/ABCDEFGH",
        (1, 4),
    );
}

const FULL_TEXT: [&str; 5] = ["abcdefgh", "ijklmnop", "qrstuvwx", "yz012345", "ABCDEFGH"];

#[test]
fn changing_lines() {
    check(
        "\x1b[3;5H\x1b[L",
        "abcdefgh/ijklmnop/qr    wx/yzstuv45/ABCDEFGH",
        (2, 2),
    );
    check(
        "\x1b[2;5H\x1b[M",
        "abcdefgh/ijstuvop/qr0123wx/yz    45/ABCDEFGH",
        (1, 2),
    );
    check(
        "\x1b[2;5H\x1b[9M",
        "abcdefgh/ij    op/qr    wx/yz    45/ABCDEFGH",
        (1, 2),
    );
    // Outside any of the four margins they do nothing.
    for (row, col) in [(1, 4), (5, 4), (3, 2), (3, 7)] {
        let input = format!("\x1b[{row};{col}H\x1b[L\x1b[M");
        check(&input, &FULL_TEXT.join("/"), (row - 1, col - 1));
    }
}

#[test]
fn scrolling() {
    let up = "abcdefgh/ijstuvop/qr0123wx/yz    45/ABCDEFGH";
    let down = "abcdefgh/ij    op/qrklmnwx/yzstuv45/ABCDEFGH";
    check("\x1b[S", up, (0, 0));
    check("\x1b[T", down, (0, 0));
    check("\x1b[4;4H\n", up, (3, 3));
    check("\x1b[4;4H\x1bD", up, (3, 3));
    check("\x1b[2;4H\x1bM", down, (1, 3));
    // The table on 5-24 has "Not affected. Continues to work outside these margins" for IND and RI and the left and
    // right margins, and their algorithms only look at the line.
    check("\x1b[4;1H\x1bD", up, (3, 0));
    check("\x1b[2;8H\x1bM", down, (1, 7));
    // Above and below there is no scrolling.
    check("\x1b[5;4H\n", &FULL_TEXT.join("/"), (4, 3));
    check("\x1b[1;4H\x1bM", &FULL_TEXT.join("/"), (0, 3));
    // New cells get the background, as they do everywhere here.
    let term = run(8, 5, &format!("{REGION}\x1b[41m\x1b[S"));
    let cells: Vec<_> = term
        .row(3)
        .unwrap()
        .cells()
        .map(|cell| cell.pen().bg)
        .collect();
    let red = Color::Indexed(1);
    let none = Color::Default;
    assert_eq!(cells, [none, none, red, red, red, red, none, none]);
}

#[test]
fn changing_columns() {
    let right = "abcdefgh/ij klmop/qr stuwx/yz 01245/ABCDEFGH";
    let left = "abcdefgh/ijlmn op/qrtuv wx/yz123 45/ABCDEFGH";
    check("\x1b[3;3H\x1b['}", right, (2, 2));
    check("\x1b[3;3H\x1b['~", left, (2, 2));
    check(
        "\x1b[3;5H\x1b[9'}",
        "abcdefgh/ijkl  op/qrst  wx/yz01  45/ABCDEFGH",
        (2, 4),
    );
    check(
        "\x1b[3;5H\x1b[9'~",
        "abcdefgh/ijkl  op/qrst  wx/yz01  45/ABCDEFGH",
        (2, 4),
    );
    for (row, col) in [(1, 4), (5, 4), (3, 2), (3, 7)] {
        let input = format!("\x1b[{row};{col}H\x1b['}}\x1b['~");
        check(&input, &FULL_TEXT.join("/"), (row - 1, col - 1));
    }
    // DECFI and DECBI: a move, or a scroll at the margin, and nothing at the edge of the page.
    check("\x1b[3;3H\x1b6", right, (2, 2));
    check("\x1b[3;6H\x1b9", left, (2, 5));
    let full = FULL_TEXT.join("/");
    check("\x1b[3;4H\x1b6", &full, (2, 2));
    check("\x1b[3;4H\x1b9", &full, (2, 4));
    check("\x1b[3;1H\x1b6", &full, (2, 0));
    check("\x1b[3;8H\x1b9", &full, (2, 7));
    // Without margins the whole page moves.
    let term = run(3, 2, "abc\r\nde\x1b[1;1H\x1b6");
    assert_eq!(screen(&term), " ab/ de");
    let term = run(3, 2, "abc\r\nde\x1b[1;3H\x1b9");
    assert_eq!(screen(&term), "bc/e");
}

/// What a pending wrap means depends on where the margins are.
#[test]
fn pending_wraps() {
    // It comes back with DECRC.
    check_empty("\x1b[2;3Habcd\x1b7\x1b[H\x1b8e", "/  abcd/  e//", (2, 3));
    // Not if the margin has gone from there.
    let gone = "\x1b[2;3Habcd\x1b[?69le";
    check_empty(gone, "/  abce///", (1, 6));
    check_empty("\x1b[2;3Habcd\x1b7\x1b[?69l\x1b8e", "/  abce///", (1, 6));
    check_empty("\x1b[2;3Habcd\x1b[!pe", "/  abce///", (1, 6));
    for input in ["\x1b[2;3Habcd", "\x1b[2;3Habcd\x1b7"] {
        for (cols, rows) in [(8, 4), (7, 5), (9, 6), (6, 5)] {
            let mut term = run(8, 5, &format!("{REGION}{input}"));
            term.resize(cols, rows);
            let cursor = term.cursor();
            assert!(!cursor.pending_wrap || cursor.col + 1 == cols);
        }
    }
}
