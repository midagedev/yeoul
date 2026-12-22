//! What goes to the host: titles, the bell, replies, the cursor's style and hyperlinks.

use yeoul::{CursorShape, CursorStyle, Event, Term};

fn events(input: &str) -> Vec<Event> {
    Term::new(80, 24, 100).feed(input.as_bytes())
}

fn title(text: &str) -> Event {
    Event::Title(text.to_owned())
}

/// The replies to `input`, joined, each without its ESC.
fn replies(input: &str) -> String {
    let reply = |event| match event {
        Event::Reply(reply) => Some(reply.trim_start_matches('\x1b').to_owned()),
        _ => None,
    };
    let replies: Vec<String> = events(input).into_iter().filter_map(reply).collect();
    replies.join(" ")
}

#[test]
fn titles() {
    assert_eq!(
        events("\x1b]0;one\x07\x1b]2;two; three\x1b\\"),
        [title("one"), title("two; three")]
    );
    // Only a change is told, and an icon's title isn't one.
    assert_eq!(
        events("\x1b]2;a\x07\x1b]0;a\x07\x1b]1;b\x07\x1b]2\x07"),
        [title("a")]
    );
    assert_eq!(events("\x1b]2;a\x07\x1bc"), [title("a"), title("")]);
    assert_eq!(
        events("\x1b]2;a\x07\x1b[22t\x1b]2;b\x07\x1b[23;1t\x1b[23;2t\x1b[23t"),
        [title("a"), title("b"), title("a")]
    );
    let mut term = Term::new(80, 24, 0);
    term.feed("\x1b]2;제목\x07".as_bytes());
    assert_eq!(term.title(), "제목");
}

#[test]
fn the_bell() {
    assert_eq!(events("a\x07\x07"), [Event::Bell, Event::Bell]);
    // This one ends a string.
    assert_eq!(events("\x1b]99;x\x07"), []);
    assert_eq!(events("\x1bPx\x07\x1b\\"), []);
}

#[test]
fn queries() {
    for (input, reply) in [
        ("\x1b[c", "[?62;22c"),
        ("\x1b[0c\x1b[1c", "[?62;22c"),
        ("\x1b[>c", "[>1;0;0c"),
        ("\x1b[5n", "[0n"),
        ("ab\r\ncde\x1b[6nf", "[2;4R"),
        ("\x1b[3;4H\x1b[?6n", "[?3;4R"),
        ("\x1b[5;9r\x1b[?6h\x1b[2;3H\x1b[6n", "[2;3R"),
        (
            "\x1b[?2004h\x1b[?2004$p\x1b[?2004l\x1b[?2004$p",
            "[?2004;1$y [?2004;2$y",
        ),
        ("\x1b[?1049h\x1b[?1049$p\x1b[?47$p", "[?1049;1$y [?47;1$y"),
        (
            "\x1b[4h\x1b[4$p\x1b[20$p\x1b[99$p",
            "[4;1$y [20;2$y [99;0$y",
        ),
        ("\x1b[?u\x1b[>5u\x1b[?u\x1b[<u\x1b[?u", "[?0u [?5u [?0u"),
        ("\x1b[=3u\x1b[?u", "[?3u"),
        ("\x1b[18t\x1b[14t", "[8;24;80t"),
        ("\x1b[?5n\x1b[=1c\x1b[1$q", ""),
    ] {
        assert_eq!(replies(input), reply, "{input:?}");
    }
}

#[test]
fn cursor_styles() {
    let style = |input: &str| {
        let mut term = Term::new(80, 24, 0);
        term.feed(input.as_bytes());
        term.cursor_style()
    };
    assert_eq!(style(""), None);
    for (number, shape, blinking) in [
        (1, CursorShape::Block, true),
        (2, CursorShape::Block, false),
        (3, CursorShape::Underline, true),
        (4, CursorShape::Underline, false),
        (5, CursorShape::Bar, true),
        (6, CursorShape::Bar, false),
    ] {
        let expected = Some(CursorStyle { shape, blinking });
        assert_eq!(style(&format!("\x1b[{number} q")), expected);
        assert_eq!(style(&format!("\x1b[{number} q\x1b[9 q")), expected);
        for reset in ["\x1b[ q", "\x1b[0 q", "\x1b[7 q", "\x1bc"] {
            assert_eq!(style(&format!("\x1b[{number} q{reset}")), None);
        }
    }
}

#[test]
fn a_soft_reset() {
    let mut term = Term::new(8, 4, 10);
    term.feed(b"ab\r\n\x1b[1;31m\x1b]8;;u\x07\x1b(0\x1b[2;3r\x1b[?6h\x1b[2;2H\x1b7");
    term.feed(b"\x1b[4h\x1b[?7;25l\x1b[?1;2004h\x1b=\x1b]2;t\x07\x1b[!p");
    let expected = {
        let mut term = Term::new(8, 4, 10);
        term.feed(b"\x1b[?2004h");
        *term.modes()
    };
    assert_eq!(*term.modes(), expected, "the list has no bracketed paste");
    assert_eq!(term.scroll_region(), (0, 4));
    assert_eq!((term.cursor().row, term.cursor().col), (2, 1));
    assert_eq!(
        (term.row(0).unwrap().text().as_str(), term.title()),
        ("ab", "t")
    );
    term.feed(b"q");
    let cell = term.row(2).unwrap().cells().nth(1).unwrap();
    assert_eq!((cell.ch, cell.pen()), ('q', yeoul::Pen::default()));
    term.feed(b"\x1b8");
    assert_eq!((term.cursor().row, term.cursor().col), (0, 0));
}

/// The target at each column of the first row, `-` for none.
fn links(term: &Term) -> String {
    let row = term.row(0).unwrap();
    let target = |cell: yeoul::Cell| {
        term.hyperlink(cell.pen().link)
            .map_or("-", |link| link.uri.as_str())
            .to_owned()
    };
    row.cells().map(target).collect()
}

#[test]
fn hyperlinks() {
    let run = |input: &str| {
        let mut term = Term::new(6, 2, 10);
        term.feed(input.as_bytes());
        term
    };
    let term = run("a\x1b]8;;X\x1b\\bc\x1b]8;;Y\x07d\x1b]8;;\x07e");
    assert_eq!(links(&term), "-XXY--");
    // SGR leaves it open, and what is erased has none.
    assert_eq!(
        links(&run("\x1b]8;;X\x07a\x1b[mbcd\x1b[2D\x1b[K")),
        "XX----"
    );
    // Both halves of a wide character.
    assert_eq!(links(&run("\x1b]8;;X\x07漢")), "XX----");
    // The target may have semicolons. Other parameters than `id` mean nothing.
    let term = run("\x1b]8;a=b:id=7:c;X;Y\x07a");
    let link = term
        .hyperlink(term.row(0).unwrap().cells().next().unwrap().pen().link)
        .unwrap();
    assert_eq!((link.id.as_str(), link.uri.as_str()), ("7", "X;Y"));
    // The same `id` and target are one link. Without an `id` they are two.
    for (id, same) in [("id=1", true), ("", false), ("id=", false)] {
        let term = run(&format!(
            "\x1b]8;{id};X\x07a\x1b]8;;\x07b\x1b]8;{id};X\x07c"
        ));
        let cells: Vec<_> = term.row(0).unwrap().cells().collect();
        assert_eq!(cells[0].pen().link == cells[2].pen().link, same, "{id:?}");
    }
    assert!(run("\x1b]8;;X\x07\x1bc").cursor().pen.link.is_none());
}

fn copies(input: &str) -> Vec<String> {
    let copy = |event| match event {
        Event::Copy(text) => Some(text),
        _ => None,
    };
    events(input).into_iter().filter_map(copy).collect()
}

#[test]
fn text_for_the_clipboard() {
    // "hello" and "한글\n", ended either way, with the names of selections that mean the clipboard.
    assert_eq!(
        copies("\x1b]52;c;aGVsbG8=\x07\x1b]52;;7ZWc6riACg==\x1b\\\x1b]52;ps;aGVsbG8\x07"),
        ["hello", "한글\n", "hello"]
    );
    // The selection of X11, a query, nothing, no base64, no UTF-8, no second semicolon and no end.
    for input in [
        "\x1b]52;p;aGVsbG8=\x07",
        "\x1b]52;c;?\x07",
        "\x1b]52;c;\x07",
        "\x1b]52;c;!\x07",
        "\x1b]52;c;//8=\x07",
        "\x1b]52;aGVsbG8=\x07",
        "\x1b]52\x07",
        "\x1b]52;c;aGVsbG8=",
        "\x1b]52;c;aGVsbG8=\x18",
        "\x1b]520;c;aGVsbG8=\x07",
    ] {
        assert_eq!(events(input), [], "{input:?}");
    }
}
