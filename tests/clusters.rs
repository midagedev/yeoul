//! Mode 2027, from its specification (<https://github.com/contour-terminal/terminal-unicode-core>) and from Unicode
//! Standard Annex #29, which it refers to.

use rattle_vt::{CellWidth, Event, Row, Term};

const ON: &str = "\x1b[?2027h";

fn run(cols: usize, rows: usize, input: &str) -> Term {
    let mut term = Term::new(cols, rows, 100);
    term.feed(ON.as_bytes());
    term.feed(input.as_bytes());
    term
}

/// The cells of a row with a bar after each and `<` for the second half of a wide one, without the blank ones at the
/// end.
fn picture(row: Row) -> String {
    let mut text = String::new();
    let mut end = 0;
    for cell in row.cells() {
        if cell.width == CellWidth::Continuation {
            text.push('<');
        } else {
            text.push(cell.ch);
            text.extend(cell.marks());
        }
        let blank = cell.is_blank();
        text.push('|');
        if !blank {
            end = text.len();
        }
    }
    text.truncate(end);
    text
}

fn cursor(term: &Term) -> (usize, usize, bool) {
    let cursor = term.cursor();
    (cursor.row, cursor.col, cursor.pending_wrap)
}

#[track_caller]
fn check(size: (usize, usize), input: &str, rows: &[&str], at: (usize, usize, bool)) {
    let term = run(size.0, size.1, input);
    let pictures: Vec<String> = (0..size.1)
        .map(|line| picture(term.row(line as isize).unwrap()))
        .collect();
    assert_eq!(pictures, rows, "{input:?}");
    assert_eq!(cursor(&term), at, "{input:?}");
}

/// One cluster of `width` columns, then a `b`.
#[track_caller]
fn one(cluster: &str, width: usize) {
    let half = if width == 2 { "<|" } else { "" };
    check(
        (8, 1),
        &format!("{cluster}b"),
        &[&format!("{cluster}|{half}b|")],
        (0, width + 1, false),
    );
}

/// The replies to `input`.
fn replies(term: &mut Term, input: &str) -> Vec<String> {
    let reply = |event| match event {
        Event::Reply(text) => text,
        other => panic!("{other:?}"),
    };
    term.feed(input.as_bytes()).into_iter().map(reply).collect()
}

#[test]
fn the_mode_is_off_until_a_program_sets_it() {
    let mut term = Term::new(8, 1, 0);
    let ask = "\x1b[?2027$p";
    assert_eq!(replies(&mut term, ask), ["\x1b[?2027;2$y"]);
    // Each character by itself, as without the mode.
    term.feed("👩\u{200d}💻🇰🇷".as_bytes());
    assert_eq!(cursor(&term), (0, 6, false));
    term.feed(ON.as_bytes());
    assert_eq!(replies(&mut term, ask), ["\x1b[?2027;1$y"]);
    assert!(term.modes().grapheme_clusters);
    for reset in ["\x1b[?2027l", "\x1b[!p", "\x1bc"] {
        term.feed(ON.as_bytes());
        term.feed(reset.as_bytes());
        assert_eq!(replies(&mut term, ask), ["\x1b[?2027;2$y"], "{reset:?}");
        term.feed("\r❤\u{fe0f}".as_bytes());
        assert_eq!(cursor(&term), (0, 1, false));
    }
}

#[test]
fn a_cluster_is_one_cell() {
    // UAX 29: GB6 to GB8, conjoining jamo, also after a syllable and with two leading consonants.
    for jamo in [
        "\u{1112}\u{1161}",
        "\u{1112}\u{1161}\u{11ab}",
        "\u{1107}\u{1109}\u{1161}",
        "하\u{11ab}",
        "각\u{11ab}",
        "\u{1100}가",
    ] {
        one(jamo, 2);
    }
    // GB9 and GB9a: marks, also those that have a column by themselves.
    one("e\u{301}\u{302}", 1);
    one("न\u{93f}", 1);
    one("\u{ff76}\u{ff9e}", 1);
    // GB9b: a character that belongs to the next one.
    one("\u{600}1", 1);
    one("\u{600}한", 2);
    // GB9c: a conjunct.
    one("क\u{94d}ष", 1);
    one("क\u{94d}\u{200d}ष", 1);
}

#[test]
fn emoji_take_two_columns() {
    for emoji in [
        "👍🏽",
        "☝🏽",
        "👩\u{200d}💻",
        "👨\u{200d}👩\u{200d}👧\u{200d}👦",
        "🧑🏻\u{200d}🚀",
        "❤\u{fe0f}\u{200d}🔥",
        "❤\u{200d}🔥",
        "👁\u{200d}🗨",
        "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
        "🇰🇷",
        "🇰",
        "❤\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "#\u{fe0f}\u{20e3}",
        "©\u{fe0f}",
        "☔\u{fe0e}",
        "☔\u{fe0f}",
    ] {
        one(emoji, 2);
    }
    // "VS15 will not change the underlying width."
    one("✔\u{fe0e}", 1);
    // Only a base of an emoji variation sequence has an emoji presentation.
    one("a\u{fe0f}", 1);
    one("e\u{301}\u{fe0f}", 1);
    one("한\u{fe0f}", 2);
}

#[test]
fn where_clusters_end() {
    // GB12 and GB13: indicators go in pairs, and only side by side.
    check((12, 1), "🇰🇷🇯🇵🇺b", &["🇰🇷|<|🇯🇵|<|🇺|<|b|"], (0, 7, false));
    check(
        (12, 1),
        "🇰\u{200d}🇷b",
        &["🇰\u{200d}|<|🇷|<|b|"],
        (0, 5, false),
    );
    // GB11 needs a pictograph on both sides, and nothing but Extend before the joiner.
    check(
        (12, 1),
        "a\u{200d}👩b",
        &["a\u{200d}|👩|<|b|"],
        (0, 4, false),
    );
    check(
        (12, 1),
        "👩\u{200d}ab",
        &["👩\u{200d}|<|a|b|"],
        (0, 4, false),
    );
    check(
        (12, 1),
        "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}",
        &["\u{1112}\u{1161}\u{11ab}|<|\u{1100}\u{1173}|<|"],
        (0, 4, false),
    );
    check((12, 1), "각\u{1161}x", &["각\u{1161}|<|x|"], (0, 3, false));
    // No linker between them.
    check((12, 1), "कष", &["क|ष|"], (0, 2, false));
    // Controls break on both sides (GB4 and GB5).
    check(
        (12, 1),
        "\u{ad}\u{ff9e}",
        &["\u{ad}|\u{ff9e}|"],
        (0, 2, false),
    );
    // So do those in UTF-8 that are ignored otherwise.
    check((12, 1), "🇰\u{85}🇷b", &["🇰|<|🇷|<|b|"], (0, 5, false));
    check((12, 1), "🇰🇷\u{9b}🇯b", &["🇰🇷|<|🇯|<|b|"], (0, 5, false));
}

/// "Consecutively written": what moves the cursor starts anew, and what doesn't doesn't.
#[test]
fn what_comes_between() {
    for quiet in [
        "\x1b[31m",
        "\x1b[m",
        "\x07",
        "\x1b]2;title\x07",
        "\x1b]8;;\x1b\\",
    ] {
        let term = run(8, 1, &format!("👩{quiet}\u{200d}{quiet}💻"));
        assert_eq!(
            picture(term.row(0).unwrap()),
            "👩\u{200d}💻|<|",
            "{quiet:?}"
        );
    }
    for moving in ["\x08\x1b[C", "\x1b[3G", "\x1b7\x1b8", "\x1b[K", "\x1b[1@"] {
        let term = run(8, 1, &format!("🇰{moving}🇷"));
        assert_eq!(picture(term.row(0).unwrap()), "🇰|<|🇷|<|", "{moving:?}");
    }
    // "This grid cell's contents will be erased and overwritten."
    check((4, 1), "e\x1b[Hx\u{301}", &["x\u{301}|"], (0, 1, false));
    check((4, 1), "👩\u{200d}💻\rx", &["x|"], (0, 1, false));
    check((4, 1), "👩\u{200d}💻\x1b[2Gx", &[" |x|"], (0, 2, false));
    // The size changes.
    let mut term = run(8, 2, "🇰");
    term.resize(9, 2);
    term.feed("🇷".as_bytes());
    assert_eq!(picture(term.row(0).unwrap()), "🇰|<|🇷|<|");
}

#[test]
fn a_cluster_that_gets_wide() {
    // What is under its second half goes, a wide character as a whole.
    check(
        (6, 1),
        "ab한\x1b[Hx\r❤\u{fe0f}",
        &["❤\u{fe0f}|<|한|<|"],
        (0, 2, false),
    );
    check(
        (6, 1),
        "a한b\x1b[H❤\u{fe0f}",
        &["❤\u{fe0f}|<| |b|"],
        (0, 2, false),
    );
    // Insert mode makes room for both halves.
    check(
        (6, 1),
        "abcdef\x1b[4h\x1b[H❤\u{fe0f}",
        &["❤\u{fe0f}|<|a|b|c|d|"],
        (0, 2, false),
    );
    // It ends in the last column.
    check((3, 1), "a❤\u{fe0f}", &["a|❤\u{fe0f}|<|"], (0, 2, true));
}

/// "May possibly cause reflowing of that symbol to the next line if on right margin with AutoWrap mode is set."
#[test]
fn a_cluster_that_gets_wide_in_the_last_column() {
    let input = "ab\x1b[31m❤\u{fe0f}\x1b[mc";
    check((3, 2), input, &["a|b| |", "❤\u{fe0f}|<|c|"], (1, 2, true));
    let term = run(3, 2, input);
    let row = term.row(0).unwrap();
    assert!(row.is_wrapped() && row.is_wide_pushed());
    // At the bottom it scrolls.
    let term = run(3, 1, "ab❤\u{fe0f}");
    assert_eq!(term.row(-1).unwrap().text(), "ab");
    assert_eq!(picture(term.row(0).unwrap()), "❤\u{fe0f}|<|");
    // Insert mode, in the next row too.
    check(
        (3, 2),
        "\r\nxyz\x1b[H\x1b[4hab❤\u{fe0f}",
        &["a|b|", "❤\u{fe0f}|<|x|"],
        (1, 2, false),
    );
    // Without autowrap there is no room, so it stays as it is, and so does the rest of the row.
    check(
        (3, 2),
        "\x1b[?7lab❤\u{fe0f}",
        &["a|b|❤\u{fe0f}|", ""],
        (0, 2, true),
    );
    check(
        (3, 2),
        "\x1b[?7lab👩\u{200d}💻\u{301}",
        &["a|b|", ""],
        (0, 2, true),
    );
}

/// ECMA-48, REP: the preceding character is repeated. That is the last one that came, not its cluster.
#[test]
fn repeating() {
    check((8, 1), "한\x1b[2b", &["한|<|한|<|한|<|"], (0, 6, false));
    check((8, 1), "🇰\x1b[2b", &["🇰🇰|<|🇰|<|"], (0, 4, false));
    check(
        (8, 1),
        "a\u{301}\x1b[2b",
        &["a\u{301}\u{301}\u{301}|"],
        (0, 1, false),
    );
}

#[test]
fn line_drawing() {
    check(
        (4, 1),
        "\x1b(0q\u{301}\x1b(Bq",
        &["─\u{301}|q|"],
        (0, 2, false),
    );
    check((4, 1), "\x1b(0\u{600}q", &["\u{600}─|"], (0, 1, false));
}

#[test]
fn in_the_scrollback_and_after_a_resize() {
    let text = "a👩\u{200d}💻🇰🇷1\u{fe0f}\u{20e3}\u{ff76}\u{ff9e}한न\u{93f}\u{1107}\u{1109}\u{1161}🇰☝🏽 e\u{301}z";
    let cells = "a|👩\u{200d}💻|<|🇰🇷|<|1\u{fe0f}\u{20e3}|<|\u{ff76}\u{ff9e}|한|<|न\u{93f}|\u{1107}\u{1109}\u{1161}|<|🇰|<|☝🏽|<| |e\u{301}|z|";
    let mut term = run(24, 2, text);
    assert_eq!(picture(term.row(0).unwrap()), cells);
    term.feed(b"\r\n\n\n");
    let row = term.row(-2).unwrap();
    assert_eq!(picture(row), cells);
    assert_eq!(row.text(), text);
    let mut all = String::new();
    row.push_text(&mut all);
    assert_eq!(all, text);
    // Narrower, no cluster is cut, and back again.
    for cols in [2, 3, 5, 7, 24] {
        term.resize(cols, 2);
        let mut joined = String::new();
        for line in -(term.grid().history_len() as isize)..2 {
            let row = term.row(line).unwrap();
            joined.push_str(&row.text());
        }
        assert_eq!(joined.replace(' ', ""), text.replace(' ', ""), "{cols}");
    }
    let first = -(term.grid().history_len() as isize);
    assert_eq!(picture(term.row(first).unwrap()), cells);
}

#[test]
fn a_cluster_without_end() {
    let mut term = run(4, 1, "👩");
    term.feed("\u{200d}👩".repeat(100_000).as_bytes());
    assert_eq!(cursor(&term), (0, 2, false));
    assert_eq!(
        term.row(0).unwrap().cells().next().unwrap().marks().count(),
        30
    );
    let mut flags = run(4, 1, "");
    flags.feed("🇰".repeat(100_001).as_bytes());
    assert_eq!(cursor(&flags), (0, 2, false));
}
