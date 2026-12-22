//! Blinking and overlined text, protected characters, the British set, modes put aside, and prompts.
//!
//! The sources are "XTerm Control Sequences" (ctlseqs), the VT510 manual, DEC STD 070, and Per Bothner's text on OSC 133
//! (<https://gitlab.freedesktop.org/Per_Bothner/specifications/blob/master/proposals/semantic-prompts.md>).

use rattle_vt::{Attrs, Color, Event, Term};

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

#[track_caller]
fn check(size: (usize, usize), input: &str, text: &str) {
    assert_eq!(screen(&run(size.0, size.1, input)), text, "{input:?}");
}

fn attrs(term: &Term, col: usize) -> Attrs {
    term.row(0).unwrap().cells().nth(col).unwrap().pen().attrs
}

fn reply(term: &mut Term, input: &str) -> String {
    match term.feed(input.as_bytes()).as_slice() {
        [Event::Reply(text)] => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn blinking_and_overlined() {
    // ctlseqs: 5 is blink, 25 steady. ECMA-48 has 6 for a rapid blink, and 53 and 55 for the line above.
    let term = run(
        8,
        1,
        "\x1b[5ma\x1b[25mb\x1b[6mc\x1b[md\x1b[53me\x1b[55mf\x1b[5;53mg\x1b[mh",
    );
    let both = Attrs::BLINK | Attrs::OVERLINE;
    let expected = [
        Attrs::BLINK,
        Attrs::empty(),
        Attrs::BLINK,
        Attrs::empty(),
        Attrs::OVERLINE,
        Attrs::empty(),
        both,
        Attrs::empty(),
    ];
    for (col, expected) in expected.into_iter().enumerate() {
        assert_eq!(attrs(&term, col), expected, "{col}");
    }
    assert_eq!(format!("{both:?}"), "{\"blink\", \"overline\"}");
    let mut term = run(8, 1, "\x1b[5;53m");
    assert_eq!(reply(&mut term, "\x1bP$qm\x1b\\"), "\x1bP1$r0;5;53m\x1b\\");
    // A line above a space can be seen, so the space is kept when the size changes.
    let mut term = run(4, 1, "a\x1b[53m \x1b[5m\x1b[55m ");
    term.resize(2, 2);
    assert!(attrs(&term, 1).contains(Attrs::OVERLINE));
    assert!(!term.row(0).unwrap().is_wrapped());
}

#[test]
fn protected_characters() {
    // DECSCA: 1 protects, 0 and 2 don't, and nor does no number at all.
    check(
        (8, 1),
        "a\x1b[1\"qb\x1b[0\"qc\x1b[1\"qd\x1b[2\"qe\x1b[1\"qf\x1b[\"qg\x1b[?2K",
        " b d f",
    );
    // DECSEL and DECSED by their parts.
    let line = "abc\x1b[1\"qde\x1b[\"qfgh";
    check((8, 1), &format!("{line}\x1b[5G\x1b[?K"), "abcde");
    check((8, 1), &format!("{line}\x1b[5G\x1b[?1K"), "   defgh");
    check((8, 1), &format!("{line}\x1b[5G\x1b[?3K"), "abcdefgh");
    let lines = "a\x1b[1\"qb\x1b[\"qc\r\nd\x1b[1\"qe\x1b[\"qf\r\ng\x1b[1\"qh\x1b[\"qi\x1b[2;1H";
    check((3, 3), &format!("{lines}\x1b[?J"), "abc/ e/ h");
    check((3, 3), &format!("{lines}\x1b[?1J"), " b/ ef/ghi");
    check((3, 3), &format!("{lines}\x1b[?2J"), " b/ e/ h");
    check((3, 3), &format!("{lines}\x1b[?3J"), "abc/def/ghi");
    // DECSCA: "DECSCA does not affect visual character attributes set by SGR", and SGR 0 leaves it alone.
    check((8, 1), "\x1b[1\"q\x1b[ma\x1b[?2K", "a");
    // The others erase everything.
    check((8, 1), "\x1b[1\"qab\x1b[2K", "");
    check((8, 1), "\x1b[1\"qab\x1b[2J", "");
    check((8, 1), "\x1b[1\"qab\r\x1b[X", " b");
    // What they leave is not protected.
    check(
        (8, 1),
        "\x1b[1\"q\x1b[2K\x1b[\"qa\x1b[1\"q\x1b[2Kb\x1b[\"q\ra\x1b[?2K",
        " b",
    );
}

/// DECSEL and DECSED "do not change any visual character attribute", and STD 070 has "the character rendition and
/// attributes associated with each position do not change".
#[test]
fn selective_erase_keeps_the_rendition() {
    let term = run(8, 1, "\x1b[1;41mab\x1b[m\x1b[42m\x1b[?2K");
    let cells: Vec<_> = term.row(0).unwrap().cells().collect();
    for cell in &cells[..2] {
        assert_eq!((cell.ch, cell.pen().bg), (' ', Color::Indexed(1)));
        assert!(cell.pen().attrs.contains(Attrs::BOLD));
    }
    assert!(cells[2].is_blank());
    // Wide characters and marks go as a whole, and stay as a whole.
    check(
        (8, 1),
        "한e\u{301}\x1b[1\"q글e\u{301}\x1b[?2K",
        "   글e\u{301}",
    );
    check((8, 1), "a한b\x1b[3G\x1b[?K", "a");
    check((8, 1), "a한b\x1b[2G\x1b[?1K", "   b");
    check((8, 1), "a\x1b[1\"q한\x1b[\"qb\x1b[3G\x1b[?K", "a한");
}

#[test]
fn protection_is_saved_and_reset() {
    let ask = "\x1bP$q\"q\x1b\\";
    let mut term = run(4, 1, "");
    assert_eq!(reply(&mut term, ask), "\x1bP1$r0\"q\x1b\\");
    term.feed(b"\x1b[1\"q");
    assert_eq!(reply(&mut term, ask), "\x1bP1$r1\"q\x1b\\");
    // DECSC, "the selective erase attribute", and DECSTR, "normal (erasable by DECSEL and DECSED)".
    term.feed(b"\x1b7\x1b[0\"q\x1b8");
    assert_eq!(reply(&mut term, ask), "\x1bP1$r1\"q\x1b\\");
    term.feed(b"\x1b[!p");
    assert_eq!(reply(&mut term, ask), "\x1bP1$r0\"q\x1b\\");
}

#[test]
fn protection_lasts_in_the_scrollback() {
    let mut term = run(4, 2, "\x1b[1\"qab\x1b[\"q\r\n\n\n");
    let pen = |term: &Term, line| term.row(line).unwrap().cells().next().unwrap().pen();
    assert!(pen(&term, -2).attrs.contains(Attrs::PROTECTED));
    term.resize(5, 4);
    term.feed(b"\x1b[?2J");
    assert_eq!(screen(&term), "ab///");
}

#[test]
fn the_british_set() {
    // VT100: the pound sign in place of the number sign, and nothing else.
    check((8, 1), "\x1b(A#$a\x1b(B#", "£$a#");
    check((8, 1), "\x1b)A#\x0e#\x0f#", "#£#");
    check((8, 1), "\x1b*A\x1bN##", "£#");
}

#[test]
fn modes_put_aside() {
    // "The value of Ps previously saved is restored."
    check((3, 2), "\x1b[?7s\x1b[?7l\x1b[?7rabcd", "abc/d");
    check((3, 2), "\x1b[?7l\x1b[?7s\x1b[?7h\x1b[?7rabcd", "abd/");
    // Several, each by itself, and more than once.
    let mut term = run(3, 2, "\x1b[?1;25;2004s\x1b[?1;25;2004h\x1b[?25l\x1b[?1;25r");
    let modes = *term.modes();
    assert!(!modes.application_cursor && modes.cursor_visible && modes.bracketed_paste);
    term.feed(b"\x1b[?2004r");
    assert!(!term.modes().bracketed_paste);
    // One that was never saved, or that doesn't exist, stays as it is.
    let mut term = run(3, 2, "\x1b[?1h\x1b[?1;9999;25r\x1b[?9999s\x1b[?9999r");
    assert!(term.modes().application_cursor && term.modes().cursor_visible);
    // A mode that is as it was does nothing, so the cursor stays.
    term.feed(b"\x1b[?6s\x1b[2;2H\x1b[?6r");
    assert_eq!((term.cursor().row, term.cursor().col), (1, 1));
    // The mouse modes exclude each other.
    term.feed(b"\x1b[?1000h\x1b[?1000;1002s\x1b[?1002h\x1b[?1000;1002r");
    let modes = term.modes();
    assert!(modes.mouse_click && !modes.mouse_drag);
    // The alternate screen.
    term.feed(b"\x1b[?1049s\x1b[?1049h\x1b[?1049r");
    assert!(!term.modes().alt_screen);
    // RIS forgets them.
    term.feed(b"\x1b[?1h\x1b[?1s\x1bc\x1b[?1r");
    assert!(!term.modes().application_cursor);
}

#[test]
fn prompts_start_on_a_new_line() {
    let osc = |text: &str| format!("\x1b]133;{text}\x07");
    for mark in ["L", "A", "N", "A;aid=1;cl=m"] {
        let mark = osc(mark);
        // "If the cursor is the initial column, do nothing. Otherwise, do the equivalent of \r\n."
        check((5, 3), &format!("ab{mark}x"), "ab/x/");
        check((5, 3), &format!("ab\r\n{mark}x"), "ab/x/");
        check((5, 3), &format!("ab\r{mark}x"), "xb//");
        check((5, 2), &format!("1\r\nab{mark}x"), "ab/x");
        // A pending wrap goes with it.
        check((2, 3), &format!("ab{mark}x"), "ab/x/");
        assert!(
            !run(2, 3, &format!("ab{mark}x"))
                .row(0)
                .unwrap()
                .is_wrapped()
        );
    }
    for mark in ["P", "P;k=i", "B", "C", "D", "D;0", "I", "Lx", "AB", "", "Z"] {
        check((5, 3), &format!("ab{}x", osc(mark)), "abx//");
    }
    check((5, 3), "ab\x1b]133\x07x", "abx//");
    check((5, 3), "ab\x1b]133;A\x1b\\x", "ab/x/");
    check((5, 3), "ab\x1b]133;A\x18x", "abx//");
}
