//! What single controls and sequences do, mostly those that the comparison in `differential/` can't cover because the
//! other library lacks them or does something else.

use yeoul::{Attrs, CellWidth, Color, Pen, Term, char_width};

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

/// Row, column, pending wrap.
fn cursor(term: &Term) -> (usize, usize, bool) {
    let cursor = term.cursor();
    (cursor.row, cursor.col, cursor.pending_wrap)
}

fn history(term: &Term) -> Vec<String> {
    let len = term.grid().history_len() as isize;
    (-len..0)
        .map(|line| term.row(line).expect("a row").text())
        .collect()
}

#[track_caller]
fn check(size: (usize, usize), input: &str, text: &str, at: (usize, usize, bool)) {
    let term = run(size.0, size.1, input);
    assert_eq!((screen(&term).as_str(), cursor(&term)), (text, at));
}

#[test]
fn printing_and_wrapping() {
    check((4, 2), "abcd", "abcd/", (0, 3, true));
    check((4, 2), "abcde", "abcd/e", (1, 1, false));
    check((4, 2), "\x1b[?7labcdef", "abcf/", (0, 3, true));
    check((4, 2), "abcd\rX", "Xbcd/", (0, 1, false));
    check((4, 2), "abcd\x08X", "abXd/", (0, 3, false));
    check((3, 1), "abcd", "d", (0, 1, false));
    assert_eq!(history(&run(3, 1, "abcd")), ["abc"]);
    check((5, 1), "abc\x1b[2G\x1b[4hXY", "aXYbc", (0, 3, false));
}

#[test]
fn wide_characters() {
    check((4, 2), "a漢b", "a漢b/", (0, 3, true));
    check((4, 2), "abc漢", "abc/漢", (1, 2, false));
    let term = run(4, 2, "abc漢");
    let row = term.row(0).unwrap();
    assert!(row.is_wrapped() && row.is_wide_pushed());
    // Overwriting one half blanks the other.
    check((4, 1), "漢\x1b[2Gx", " x", (0, 2, false));
    check((4, 1), "漢\rx", "x", (0, 1, false));
    // It doesn't fit and may not wrap.
    check((3, 2), "\x1b[?7lab漢", "ab/", (0, 2, true));
    let term = run(4, 1, "漢");
    let widths: Vec<_> = term.row(0).unwrap().cells().map(|c| c.width).collect();
    assert_eq!(
        widths,
        [
            CellWidth::Wide,
            CellWidth::Continuation,
            CellWidth::Single,
            CellWidth::Single
        ]
    );
}

#[test]
fn zero_width_characters() {
    let term = run(4, 1, "e\u{301}漢\u{fe0f}\u{301}");
    let cells: Vec<_> = term.row(0).unwrap().cells().collect();
    let marks = |col: usize| cells[col].marks().collect::<String>();
    assert_eq!((cells[0].ch, marks(0).as_str()), ('e', "\u{301}"));
    assert_eq!((cells[1].ch, marks(1).as_str()), ('漢', "\u{fe0f}\u{301}"));
    assert_eq!(cursor(&term), (0, 3, false));
    // On the last column, the mark goes on the character that is there.
    let term = run(2, 1, "ab\u{301}");
    assert_eq!(term.row(0).unwrap().text(), "ab\u{301}");
    assert_eq!(cursor(&term), (0, 1, true));
    assert_eq!(
        (char_width('\u{301}'), char_width('x'), char_width('漢')),
        (0, 1, 2)
    );
}

#[test]
fn scrolling() {
    let lines = "1\r\n2\r\n3\r\n4";
    check((3, 4), &format!("{lines}\n"), "2/3/4/", (3, 1, false));
    check(
        (3, 4),
        &format!("{lines}\x1b[2;3r\x1b[3;2H\n"),
        "1/3//4",
        (2, 1, false),
    );
    check(
        (3, 4),
        &format!("{lines}\x1b[2;3r\x1b[2;2H\x1bM"),
        "1//2/4",
        (1, 1, false),
    );
    check((3, 4), &format!("{lines}\x1b[2S"), "3/4//", (3, 1, false));
    check((3, 4), &format!("{lines}\x1b[2T"), "//1/2", (3, 1, false));
    check(
        (3, 4),
        &format!("{lines}\x1b[2;2H\x1b[L"),
        "1//2/3",
        (1, 0, false),
    );
    check(
        (3, 4),
        &format!("{lines}\x1b[2;2H\x1b[M"),
        "1/3/4/",
        (1, 0, false),
    );
    // Outside the margins IL does nothing.
    check(
        (3, 4),
        &format!("{lines}\x1b[2;3r\x1b[4;2H\x1b[L"),
        "1/2/3/4",
        (3, 1, false),
    );
    check((3, 2), "ab\x1bEc", "ab/c", (1, 1, false));
    check((3, 2), "\x1b[20ha\nb", "a/b", (1, 1, false));
}

#[test]
fn only_the_top_of_the_main_screen_goes_to_the_scrollback() {
    assert_eq!(history(&run(3, 2, "1\r\n2\r\n3")), ["1"]);
    assert_eq!(
        history(&run(3, 3, "1\r\n2\r\n3\x1b[2;3r\x1b[3H\n")),
        [""; 0]
    );
    assert_eq!(history(&run(3, 3, "1\r\n2\r\n3\x1b[1;2r\x1b[2H\n")), ["1"]);
    assert_eq!(history(&run(3, 2, "\x1b[?1049h1\r\n2\r\n3")), [""; 0]);
    assert_eq!(history(&run(3, 2, "1\r\n2\r\n3\x1b[3J")), [""; 0]);
    let mut term = Term::new(3, 1, 2);
    term.feed(b"1\n2\n3\n4\n");
    assert_eq!(term.grid().history_len(), 2);
}

#[test]
fn erasing_and_shifting() {
    check((5, 1), "abcde\x1b[3G\x1b[K", "ab", (0, 2, false));
    check((5, 1), "abcde\x1b[3G\x1b[1K", "   de", (0, 2, false));
    check((5, 1), "abcde\x1b[3G\x1b[2K", "", (0, 2, false));
    check((5, 1), "abcde\x1b[3G\x1b[2X", "ab  e", (0, 2, false));
    check((5, 1), "abcde\x1b[3G\x1b[2P", "abe", (0, 2, false));
    check((5, 1), "abcde\x1b[3G\x1b[2@", "ab  c", (0, 2, false));
    check(
        (2, 3),
        "ab\r\ncd\r\nef\x1b[2;2H\x1b[J",
        "ab/c/",
        (1, 1, false),
    );
    check(
        (2, 3),
        "ab\r\ncd\r\nef\x1b[2;1H\x1b[1J",
        "/ d/ef",
        (1, 0, false),
    );
    // Erased cells keep the background and nothing else.
    let term = run(3, 1, "\x1b[1;4;31;44m\x1b[K");
    let pen = Pen {
        bg: Color::Indexed(4),
        ..Pen::default()
    };
    assert!(term.row(0).unwrap().cells().all(|cell| cell.pen() == pen));
}

#[test]
fn tab_stops() {
    check((20, 1), "\tx", "        x", (0, 9, false));
    check((20, 1), "\x1b[2Ix", &format!("{:16}x", ""), (0, 17, false));
    check((20, 1), "\x1b[3g\tx", &format!("{:19}x", ""), (0, 19, true));
    check((20, 1), "\x1b[4G\x1bH\r\tx", "   x", (0, 4, false));
    check(
        (20, 1),
        "\x1b[9G\x1b[g\r\tx",
        &format!("{:16}x", ""),
        (0, 17, false),
    );
    check((20, 1), "\x1b[12G\x1b[Zx", "        x", (0, 9, false));
}

#[test]
fn origin_mode() {
    let term = run(4, 4, "\x1b[2;3r\x1b[?6h\x1b[9;2Hx");
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("// x/", (2, 2, false))
    );
    assert_eq!(term.scroll_region(), (1, 3));
    check((4, 4), "\x1b[2;3r\x1b[?6hx", "/x//", (1, 1, false));
}

fn pen(input: &str) -> Pen {
    run(10, 1, input).cursor().pen
}

#[test]
fn colours() {
    assert_eq!(pen("\x1b[31;102m").fg, Color::Indexed(1));
    assert_eq!(pen("\x1b[31;102m").bg, Color::Indexed(10));
    assert_eq!(pen("\x1b[31;39m").fg, Color::Default);
    for (input, color) in [
        ("\x1b[38;5;200m", Color::Indexed(200)),
        ("\x1b[38:5:200m", Color::Indexed(200)),
        ("\x1b[38;2;1;2;3m", Color::Rgb(1, 2, 3)),
        ("\x1b[38:2:1:2:3m", Color::Rgb(1, 2, 3)),
        ("\x1b[38:2::1:2:3m", Color::Rgb(1, 2, 3)),
    ] {
        assert_eq!(
            pen(input),
            Pen {
                fg: color,
                ..Pen::default()
            },
            "{input:?}"
        );
    }
    assert_eq!(pen("\x1b[58:2::1:2:3m").underline, Color::Rgb(1, 2, 3));
    assert_eq!(pen("\x1b[58:5:9m\x1b[59m").underline, Color::Default);
    // What follows a semicolon colour is still read.
    assert_eq!(pen("\x1b[48;5;7;1m").attrs, Attrs::BOLD);
}

#[test]
fn rendition() {
    for (input, attrs) in [
        ("\x1b[1;2;3m", Attrs::BOLD | Attrs::DIM | Attrs::ITALIC),
        ("\x1b[1;2;22m", Attrs::empty()),
        (
            "\x1b[7;8;9m",
            Attrs::INVERSE | Attrs::HIDDEN | Attrs::STRIKETHROUGH,
        ),
        ("\x1b[7;8;9;27;28;29m", Attrs::empty()),
        ("\x1b[4m", Attrs::UNDERLINE),
        ("\x1b[4:2m", Attrs::DOUBLE_UNDERLINE),
        ("\x1b[21m", Attrs::DOUBLE_UNDERLINE),
        ("\x1b[4;4:3m", Attrs::CURLY_UNDERLINE),
        ("\x1b[4:4m", Attrs::DOTTED_UNDERLINE),
        ("\x1b[4:5m", Attrs::DASHED_UNDERLINE),
        ("\x1b[4:3;4:0m", Attrs::empty()),
        ("\x1b[4:3;24m", Attrs::empty()),
        ("\x1b[1;4m\x1b[m", Attrs::empty()),
    ] {
        assert_eq!(pen(input).attrs, attrs, "{input:?}");
    }
}

#[test]
fn character_sets() {
    check((9, 1), "\x1b(0qx\x1b(Bqx", "─│qx", (0, 4, false));
    check((9, 1), "\x1b)0q\x0eq\x0fq", "q─q", (0, 3, false));
    // G2 and G3, for one character and for good.
    check((9, 1), "\x1b*0\x1bNqq", "─q", (0, 2, false));
    check((9, 1), "\x1b+0\x1bOqq", "─q", (0, 2, false));
    check((9, 1), "\x1b*0\x1bnqq", "──", (0, 2, false));
    check((9, 1), "\x1b+0\x1boqq", "──", (0, 2, false));
}

#[test]
fn saved_cursor() {
    let term = run(5, 3, "\x1b[2;3H\x1b[31m\x1b(0\x1b7\x1b[H\x1b[m\x1b(B\x1b8q");
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("/  ─/", (1, 3, false))
    );
    assert_eq!(term.cursor().pen.fg, Color::Indexed(1));
    // The pending wrap too.
    check((3, 2), "abc\x1b7\r\x1b8d", "abc/d", (1, 1, false));
    check((3, 2), "\x1b[2;2H\x1b[s\x1b[H\x1b[ux", "/ x", (1, 2, false));
}

#[test]
fn alternate_screens() {
    // 1049 saves the cursor, clears the screen it goes to and brings the cursor back.
    let mut term = run(5, 2, "ab\x1b[?1049hcd");
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("  cd/", (0, 4, false))
    );
    assert_eq!(term.main_grid().row(0).unwrap().text(), "ab");
    term.feed(b"\x1b[2;1Hx\x1b[?1049l");
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("ab/", (0, 2, false))
    );
    term.feed(b"\x1b[?1049h");
    assert_eq!(screen(&term), "/");
    // 47 only swaps, and 1047 clears the alternate screen on the way out.
    check(
        (5, 1),
        "ab\x1b[?47hcd\x1b[?47le\x1b[?47h",
        "  cd",
        (0, 5 - 1, true),
    );
    check(
        (5, 1),
        "ab\x1b[?1047hc\x1b[?1047l\x1b[?1047h",
        "",
        (0, 3, false),
    );
    check((5, 1), "ab\x1b[?1048hc\x1b[?1048lX", "abX", (0, 3, false));
}

#[test]
fn modes() {
    let on = run(
        5,
        2,
        "\x1b[?1;1002;1004;1006;2004h\x1b[?25;7;1007l\x1b[4;20h\x1b=",
    );
    let modes = *on.modes();
    assert!(modes.application_cursor && modes.mouse_drag && modes.focus_reporting);
    assert!(modes.mouse_sgr && modes.bracketed_paste && modes.application_keypad);
    assert!(modes.insert && modes.linefeed_newline);
    assert!(!modes.cursor_visible && !modes.autowrap && !modes.alternate_scroll);
    // One kind of mouse tracking at a time.
    let modes = *run(5, 2, "\x1b[?1000h\x1b[?1003h").modes();
    assert!(modes.mouse_motion && !modes.mouse_click);
    assert_eq!(
        run(5, 2, "\x1b[?1;1003;2004h\x1b[4h\x1bc").modes(),
        Term::new(5, 2, 0).modes()
    );
}

#[test]
fn kitty_keyboard_flags() {
    let flags = |input: &str| run(5, 2, input).grid().kitty_keyboard();
    assert_eq!(flags("\x1b[>1u\x1b[>5u"), 5);
    assert_eq!(flags("\x1b[>1u\x1b[>5u\x1b[<u"), 1);
    assert_eq!(flags("\x1b[>1u\x1b[<9u"), 0);
    assert_eq!(flags("\x1b[=1u\x1b[=4;2u"), 5);
    assert_eq!(flags("\x1b[=5u\x1b[=4;3u"), 1);
    // Each screen has its own.
    assert_eq!(flags("\x1b[>1u\x1b[?1049h"), 0);
    assert_eq!(flags("\x1b[>1u\x1b[?1049h\x1b[>3u\x1b[?1049l"), 1);
    // Many pushes keep a bounded stack, and the last one counts.
    assert_eq!(flags(&("\x1b[>1u".repeat(5000) + "\x1b[>3u")), 3);
}

#[test]
fn reflow() {
    let mut term = run(6, 3, "abcdef\r\n12");
    term.resize(4, 3);
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("abcd/ef/12", (2, 2, false))
    );
    assert!(term.row(0).unwrap().is_wrapped() && !term.row(1).unwrap().is_wrapped());
    term.resize(3, 2);
    assert_eq!(
        (history(&term), screen(&term).as_str()),
        (vec!["abc".to_owned()], "def/12")
    );
    term.resize(8, 3);
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("abcdef/12/", (1, 2, false))
    );
    // The column that a wide character left empty isn't text.
    let mut term = run(4, 2, "abc漢d");
    term.resize(8, 2);
    assert_eq!(screen(&term), "abc漢d/");
    // The alternate screen is cut instead.
    let mut term = run(6, 2, "\x1b[?1049habcdef");
    term.resize(4, 2);
    assert_eq!(screen(&term), "abcd/");
}

/// The scrollback, the screen and the cursor after each of these sizes, with a scrollback that stays.
fn stays(size: (usize, usize), input: &str, sizes: &[(usize, usize)]) -> Vec<String> {
    let mut term = run(size.0, size.1, input);
    term.set_scrollback_stays(true);
    let mut all = Vec::new();
    for &(cols, rows) in sizes {
        term.resize(cols, rows);
        let (row, col, _) = cursor(&term);
        let history = history(&term).join("/");
        all.push(format!("{history} | {} | {row},{col}", screen(&term)));
    }
    all
}

#[test]
fn the_scrollback_stays() {
    // Taller, and then shorter: rows still go where the cursor needs them to.
    assert_eq!(
        stays((6, 3), "1\r\n2\r\n3\r\n4\r\n5", &[(6, 5), (6, 2), (6, 3)]),
        [
            "1/2 | 3/4/5// | 2,1",
            "1/2/3 | 4/5 | 1,1",
            "1/2/3 | 4/5/ | 1,1"
        ]
    );
    // Wider: rows that are one now don't make room for the scrollback. Narrower: empty rows are used up first.
    assert_eq!(
        stays((3, 3), "1\r\n2\r\nabcdef\r\n5", &[(6, 3), (3, 3), (3, 2)]),
        [
            "1/2 | abcdef/5/ | 1,1",
            "1/2 | abc/def/5 | 2,1",
            "1/2/abc | def/5 | 1,1"
        ]
    );
    // Both at once.
    assert_eq!(
        stays((3, 3), "1\r\n2\r\nabcdef\r\n5", &[(6, 5), (2, 4)]),
        ["1/2 | abcdef/5/// | 1,1", "1/2 | ab/cd/ef/5 | 3,1"]
    );
    // A line that began in the scrollback stays there whole.
    assert_eq!(
        stays((3, 2), "abcdef\r\n5", &[(6, 2)]),
        ["abcdef | 5/ | 0,1"]
    );
    // But never the row of the cursor, which is always on the screen.
    assert_eq!(stays((3, 1), "abcde", &[(6, 1)]), [" | abcde | 0,5"]);
}

#[test]
fn the_scrollback_stays_with_wide_characters() {
    // In 5 columns the third one doesn't fit into the last, which stays empty.
    assert_eq!(
        stays(
            (6, 2),
            "1\r\n가나다\r\n5",
            &[(5, 3), (6, 3), (3, 4), (6, 2)]
        ),
        [
            "1 | 가나/다/5 | 2,1",
            "1 | 가나다/5/ | 1,1",
            "1 | 가/나/다/5 | 3,1",
            "1 | 가나다/5 | 1,1"
        ]
    );
}

/// The console of Windows counts the cell of the cursor as text, and draws its screen by that.
#[test]
fn the_cursor_has_a_cell_while_the_scrollback_stays() {
    // One less than the new width, as many, one more, and twice as many.
    for (prompt, now) in [
        ("abc", "1/2 | 3/abc/ | 1,3"),
        ("abcd", "1/2 | 3/abcd/ | 2,0"),
        ("abcde", "1/2 | 3/abcd/e | 2,1"),
        ("abcdefgh", "1/2/3 | abcd/efgh/ | 2,0"),
    ] {
        let input = format!("1\r\n2\r\n3\r\n{prompt}");
        let wide = format!("1/2 | 3/{prompt} | 1,{}", prompt.len());
        assert_eq!(stays((10, 2), &input, &[(10, 2), (4, 3)]), [&wide, now]);
        // And it is one line again, with the cursor where it was.
        let mut term = run(10, 3, prompt);
        term.set_scrollback_stays(true);
        term.resize(4, 3);
        term.resize(10, 3);
        assert_eq!(screen(&term), format!("{prompt}//"));
        assert_eq!(cursor(&term), (0, prompt.len(), false));
    }
    // A wide character in the last columns, and one that doesn't fit there.
    assert_eq!(stays((10, 3), "ab한", &[(4, 3)]), [" | ab한// | 1,0"]);
    assert_eq!(stays((10, 3), "abc한", &[(4, 3)]), [" | abc/한/ | 1,2"]);
    // A cursor away from the text takes the cells before it along.
    assert_eq!(stays((10, 3), "ab\x1b[7G", &[(4, 3)]), [" | ab// | 1,2"]);
    // One that is about to wrap has no cell yet.
    assert_eq!(
        stays((8, 3), "abcdefgh", &[(4, 3)]),
        [" | abcd/efgh/ | 1,3"]
    );
    // Elsewhere it stays right behind the text.
    let mut term = run(10, 3, "abcd");
    term.resize(4, 3);
    assert_eq!(
        (screen(&term).as_str(), cursor(&term)),
        ("abcd//", (0, 3, true))
    );
}

#[test]
fn the_scrollback_stays_below_the_alternate_screen() {
    let mut term = run(6, 3, "1\r\n2\r\n3\r\n4\r\n5\x1b[?1049h\x1b[Hfull");
    term.set_scrollback_stays(true);
    term.resize(3, 5);
    assert_eq!(screen(&term), "ful////");
    term.resize(6, 5);
    term.feed(b"\x1b[?1049l");
    assert_eq!(
        (history(&term).join("/"), screen(&term), cursor(&term)),
        ("1/2".to_owned(), "3/4/5//".to_owned(), (2, 1, false))
    );
}

#[test]
fn no_text_is_lost_while_the_scrollback_stays() {
    let lines: String = (0..60)
        .map(|n| format!("{n} 가나다라마바사 abcdefghij\r\n"))
        .collect();
    let mut term = Term::new(40, 12, 100_000);
    term.feed(lines.as_bytes());
    term.set_scrollback_stays(true);
    let text = |term: &Term, end: isize| {
        let from = -(term.grid().history_len() as isize);
        let rows = (from..end).filter_map(|line| term.row(line));
        let mut all = String::new();
        for row in rows {
            all.push_str(row.text().trim_end());
            if !row.is_wrapped() {
                all.push('\n');
            }
        }
        all.replace(' ', "").trim_end().to_owned()
    };
    let before = text(&term, 12);
    let mut away = text(&term, 0);
    for n in 0..200usize {
        let rows = 1 + n * 13 % 40;
        term.resize(2 + n * 37 % 90, rows);
        assert_eq!(text(&term, rows as isize), before, "{n}");
        // And what is in the scrollback never comes back.
        let now = text(&term, 0);
        assert!(now.starts_with(&away), "{n}: {now} after {away}");
        away = now;
    }
}

#[test]
fn strings_and_malformed_input_leave_no_trace() {
    for input in [
        "a\x1b]0;title\x07b",
        "a\x1b]8;;http://example.com\x1b\\b",
        "a\x1bP1$r0m\x1b\\b",
        "a\x1b_payload\x1b\\b",
        "a\x1b[31\x18b",
        "a\x1b[1;2zb",
        "a\x1b[?99hb",
        "a\x1b[1 qb",
        "a\x7f\0b",
    ] {
        check((9, 1), input, "ab", (0, 2, false));
    }
    let mut term = Term::new(9, 1, 0);
    term.feed(b"a\xe2\x98b\xffc");
    assert_eq!(screen(&term), "a\u{fffd}b\u{fffd}c");
}

#[test]
fn extreme_sizes_and_counts() {
    let mut term = Term::new(0, 0, 0);
    assert_eq!((term.cols(), term.rows()), (2, 1));
    for last in "@ABCDEFGHIJKLMPSTXZ`abdefgrsu".chars() {
        term.feed(format!("漢\x1b[65535;65535{last}\x1b[99999999{last}").as_bytes());
    }
    for (cols, rows) in [(300, 100), (2, 1), (2, 200), (300, 1)] {
        term.resize(cols, rows);
        term.feed("漢字 text".as_bytes());
    }
    assert_eq!((term.cols(), term.rows()), (300, 1));
}

/// DEC STD 070, D-13: "The Last Column Flag should also be reset by executing any control which potentially changes the
/// Active Position from the end-of-line position". HORIZONTAL_TAB and RESET_MODE (AUTO_WRAP_MODE) are in its list, and
/// SET_MODE (AUTO_WRAP_MODE) isn't.
#[test]
fn tabs_and_autowrap_off_end_a_pending_wrap() {
    check((4, 2), "abcd\tX", "abcX/", (0, 3, true));
    check((4, 2), "abcd\x1b[IX", "abcX/", (0, 3, true));
    check((4, 2), "abcd\x1b[?7l\x1b[?7hX", "abcX/", (0, 3, true));
    check((4, 2), "abcd\x1b[?7hX", "abcd/X", (1, 1, false));
}

/// EL and ED leave a pending wrap alone, and the cursor is then after the last character, so that what they erase from the
/// cursor on starts there. DEC STD 070 has them end the wrap. A program that fills a row and then erases the rest of it
/// loses a character that way, and hosts of xterm.js rely on keeping it: xterm.js 6.0.0 does all of the below.
#[test]
fn erasing_after_a_full_row_keeps_its_last_character() {
    let after = |sequence: &str, text: &str, cursor: (usize, usize, bool)| {
        for full in ["abcd", "ab한"] {
            let text = text.replace("FULL", full);
            let input = format!("\x1b[3Hnext\x1b[Htop\r\n{full}{sequence}");
            check((4, 4), &input, &text, cursor);
        }
    };
    let pending = (1, 3, true);
    for select in ["", "?"] {
        after(&format!("\x1b[{select}K"), "top/FULL/next/", pending);
        after(&format!("\x1b[{select}1K"), "top//next/", pending);
        after(&format!("\x1b[{select}2K"), "top//next/", pending);
        after(&format!("\x1b[{select}J"), "top/FULL//", pending);
        after(&format!("\x1b[{select}1J"), "//next/", pending);
        after(&format!("\x1b[{select}2J"), "///", pending);
        after(&format!("\x1b[{select}KX"), "top/FULL/Xext/", (2, 1, false));
        after(&format!("\x1b[{select}2KX"), "top//Xext/", (2, 1, false));
        after(&format!("\x1b[{select}JX"), "top/FULL/X/", (2, 1, false));
    }
    // The others work on the character under the cursor, and end the wrap.
    for sequence in ["\x1b[X", "\x1b[3X", "\x1b[@", "\x1b[P"] {
        check((4, 2), &format!("abcd{sequence}"), "abc/", (0, 3, false));
        check((4, 2), &format!("abcd{sequence}X"), "abcX/", (0, 3, true));
    }
}

/// DEC STD 070, 5-25: "If the value specified for the Bottom Margin is greater than the number of lines in the Logical
/// Display Page, this control will be ignored".
#[test]
fn margins_beyond_the_page_are_ignored() {
    let mut term = Term::new(4, 5, 0);
    term.feed(b"\x1b[2;4rab\x1b[3;6r");
    assert_eq!(term.scroll_region(), (1, 4));
    assert_eq!(term.cursor().col, 2);
    term.feed(b"\x1b[3;5r");
    assert_eq!((term.scroll_region(), term.cursor().col), ((2, 5), 0));
}

/// ctlseqs: "CSI Ps ^  Scroll down Ps lines (default = 1) (SD), ECMA-48. This was a publication error in the original
/// ECMA-48 5th edition (1991) corrected in 2003."
#[test]
fn scroll_down_as_first_published() {
    check((4, 3), "a\r\nb\r\nc\x1b[^", "/a/b", (2, 1, false));
    check((4, 3), "a\r\nb\r\nc\x1b[2^", "//a", (2, 1, false));
    check((4, 3), "a\r\nb\r\nc\x1b[?2^", "a/b/c", (2, 1, false));
}
