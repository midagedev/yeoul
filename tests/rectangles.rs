//! The operations on rectangles of a VT400, from the VT510 manual and DEC STD 070.

use rattle_vt::{Attrs, CellWidth, Color, Event, Term};

const FULL: &str = "abcdef\r\nghijkl\r\nmnopqr\r\nstuvwx\x1b[1;1H";
const TEXT: &str = "abcdef/ghijkl/mnopqr/stuvwx";

fn run(input: &str) -> Term {
    let mut term = Term::new(6, 4, 100);
    term.feed(input.as_bytes());
    term
}

/// The visible rows, joined with `/`.
fn screen(term: &Term) -> String {
    let text = term.text();
    text[..text.len() - 1].replace('\n', "/")
}

/// On a full screen. The cursor never moves.
#[track_caller]
fn check(input: &str, text: &str) {
    let term = run(&format!("{FULL}\x1b[2;2H{input}"));
    assert_eq!(screen(&term), text, "{input:?}");
    assert_eq!((term.cursor().row, term.cursor().col), (1, 1), "{input:?}");
}

/// One character for each cell: `#` if the flags are set.
fn flags(term: &Term, flags: Attrs) -> String {
    let rows = (0..term.rows() as isize).map(|row| {
        let cells = term.row(row).unwrap().cells();
        cells
            .map(|cell| {
                if cell.pen().attrs.contains(flags) {
                    '#'
                } else {
                    '.'
                }
            })
            .collect::<String>()
    });
    rows.collect::<Vec<_>>().join("/")
}

#[test]
fn filling() {
    check("\x1b[42;2;2;3;4$x", "abcdef/g***kl/m***qr/stuvwx");
    check("\x1b[42$x", "******/******/******/******");
    // Beyond the page counts as its last line and column.
    check("\x1b[42;3;5;99;99$x", "abcdef/ghijkl/mnop**/stuv**");
    check("\x1b[42;99;99$x", "abcdef/ghijkl/mnopqr/stuvw*");
    // "If Pch is not in this range, then the terminal ignores the DECFRA command", and so for borders the wrong way.
    for bad in ["31", "127", "159", "256", "42;3;1;2;1", "42;1;3;1;2"] {
        check(&format!("\x1b[{bad}$x"), TEXT);
    }
    check("\x1b[233;1;1;1;2$x", "éécdef/ghijkl/mnopqr/stuvwx");
    // "The decimal value refers to the character in the current GL".
    check("\x1b(0\x1b[113;1;1;1;2$x", "──cdef/ghijkl/mnopqr/stuvwx");
    // With the current rendition.
    let term = run(&format!("{FULL}\x1b[1;31m\x1b[42;2;2;3;4$x"));
    assert_eq!(flags(&term, Attrs::BOLD), "....../.###../.###../......");
    let cell = term.row(1).unwrap().cells().nth(1).unwrap();
    assert_eq!(cell.pen().fg, Color::Indexed(1));
}

#[test]
fn erasing() {
    check("\x1b[2;2;3;4$z", "abcdef/g   kl/m   qr/stuvwx");
    check("\x1b[$z", "///");
    check("\x1b[3;1;2;1$z", TEXT);
    // Protection doesn't matter to DECERA, and the rendition goes.
    let bold = "\x1b[1m\x1b[1\"qabc\x1b[m\x1b[0\"q";
    let term = run(&format!("{bold}\x1b[1;2;1;2$z"));
    assert_eq!(screen(&term), "a c///");
    assert!(term.row(0).unwrap().cells().nth(1).unwrap().is_blank());
    // DECSERA: the protected ones stay, and so do the attributes of the others.
    let term = run("a\x1b[1\"qb\x1b[0\"q\x1b[1mcdef\x1b[1;1;1;4${");
    assert_eq!(screen(&term), " b  ef///");
    assert_eq!(flags(&term, Attrs::BOLD), "..####/....../....../......");
}

#[test]
fn copying() {
    check("\x1b[1;1;2;2;1;3;4;1$v", "abcdef/ghijkl/mnoabr/stughx");
    // Overlapping, in both directions.
    check("\x1b[1;1;3;6;1;2;1;1$v", "abcdef/abcdef/ghijkl/mnopqr");
    check("\x1b[2;1;4;6;1;1;1;1$v", "ghijkl/mnopqr/stuvwx/stuvwx");
    check("\x1b[1;1;4;5;1;1;2;1$v", "aabcde/gghijk/mmnopq/sstuvw");
    check("\x1b[1;2;4;6;1;1;1;1$v", "bcdeff/hijkll/nopqrr/tuvwxx");
    // Everything by default onto itself, and what leaves the page is cut.
    check("\x1b[$v", TEXT);
    check("\x1b[1;1;2;3;1;4;5;1$v", "abcdef/ghijkl/mnopqr/stuvab");
    check("\x1b[2;1;1;1;1;1;1;1$v", TEXT);
    // With attributes and marks.
    let term = run("\x1b[1me\u{301}\x1b[mx\x1b[1;1;1;2;1;2;3;1$v");
    assert_eq!(screen(&term), "e\u{301}x/  e\u{301}x//");
    assert_eq!(flags(&term, Attrs::BOLD), "#...../..#.../....../......");
}

#[test]
fn changing_attributes() {
    let bold = |input: &str| flags(&run(&format!("{FULL}{input}")), Attrs::BOLD);
    // DECSACE 2: a rectangle. Otherwise the text from the one position to the other.
    assert_eq!(
        bold("\x1b[2*x\x1b[2;2;3;3;1$r"),
        "....../.##.../.##.../......"
    );
    let stream = "....../.#####/####../......";
    assert_eq!(bold("\x1b[2;2;3;4;1$r"), stream);
    assert_eq!(bold("\x1b[1*x\x1b[2;2;3;4;1$r"), stream);
    assert_eq!(bold("\x1b[2*x\x1b[*x\x1b[2;2;3;4;1$r"), stream);
    assert_eq!(bold("\x1b[2;2;2;4;1$r"), "....../.###../....../......");
    check("\x1b[2;2;3;3;1$r", TEXT);

    let first = |input: &str| {
        let term = run(input);
        let cell = term.row(0).unwrap().cells().next().unwrap();
        cell.pen()
    };
    let four = Attrs::BOLD | Attrs::UNDERLINE | Attrs::BLINK | Attrs::INVERSE;
    assert_eq!(first("a\x1b[1;1;1;1;1;4;5;7$r").attrs, four);
    // In sequence, and other numbers count for nothing.
    assert_eq!(first("a\x1b[1;1;1;1;1;22;4;3;9$r").attrs, Attrs::UNDERLINE);
    assert_eq!(
        first("\x1b[1;4;5;7ma\x1b[1;1;1;1;22;24;25;27$r").attrs,
        Attrs::empty()
    );
    // "Attributes off" are these four, also if there is no number. Colours and the rest stay.
    for off in ["", ";0", ";9"] {
        let pen = first(&format!("\x1b[1;4:3;5;7;3;31ma\x1b[1;1;1;1{off}$r"));
        assert_eq!((pen.attrs, pen.fg), (Attrs::ITALIC, Color::Indexed(1)));
    }
    // DECRARA turns them over.
    assert_eq!(
        first("\x1b[1;3ma\x1b[1;1;1;1;1;4$t").attrs,
        Attrs::UNDERLINE | Attrs::ITALIC
    );
    assert_eq!(
        first("\x1b[1;7ma\x1b[1;1;1;1;0$t").attrs,
        Attrs::UNDERLINE | Attrs::BLINK
    );
    assert_eq!(first("\x1b[4:3ma\x1b[1;1;1;1;4$t").attrs, Attrs::empty());
    // The pen stays as it is.
    assert!(run("\x1b[1;1;1;1;1$r").cursor().pen.attrs.is_empty());
}

/// "The coordinates of the rectangular area are affected by the setting of origin mode", and not "by the page margins".
#[test]
fn margins_and_origin_mode() {
    let margins = "\x1b[?69h\x1b[2;4s\x1b[2;3r";
    let full = |input: &str| screen(&run(&format!("{FULL}{margins}{input}")));
    assert_eq!(full("\x1b[42;1;1;2;2$x"), "**cdef/**ijkl/mnopqr/stuvwx");
    assert_eq!(
        full("\x1b[?6h\x1b[42;1;1;2;2$x"),
        "abcdef/g**jkl/m**pqr/stuvwx"
    );
    assert_eq!(full("\x1b[?6h\x1b[42;2;2$x"), "abcdef/ghijkl/mn****/st****");
    assert_eq!(
        full("\x1b[?6h\x1b[1;1;1;1;1;2;2;1$v"),
        "abcdef/ghijkl/mnhpqr/stuvwx"
    );
}

#[test]
fn wide_characters_at_the_edges() {
    let wide = "한글漢";
    let row = |input: &str| {
        let term = run(&format!("{wide}{input}"));
        let cells: Vec<_> = term.row(0).unwrap().cells().collect();
        for (col, cell) in cells.iter().enumerate() {
            let next = cells.get(col + 1).map(|cell| cell.width);
            assert_eq!(
                cell.width == CellWidth::Wide,
                next == Some(CellWidth::Continuation)
            );
        }
        screen(&term).split('/').next().unwrap().to_owned()
    };
    assert_eq!(row("\x1b[42;1;2;1;3$x"), " ** 漢");
    assert_eq!(row("\x1b[1;2;1;3$z"), "    漢");
    // Not protected, so the whole character goes.
    assert_eq!(row("\x1b[1;2;1;3${"), "    漢");
    // Halves aren't copied, and the source stays.
    let term = run(&format!("{wide}\x1b[1;2;1;4;1;4;1;1$v"));
    assert_eq!(screen(&term), format!("{wide}/// 글"));
    let term = run(&format!("{wide}\x1b[1;2;1;5;1;2;2;1$v"));
    assert_eq!(screen(&term), format!("{wide}/  글//"));
    // Attributes belong to the whole character.
    let term = run(&format!("{wide}\x1b[2*x\x1b[1;2;1;3;1$r"));
    assert_eq!(flags(&term, Attrs::BOLD), "####../....../....../......");
}

#[test]
fn lines_that_run_on() {
    // A new last cell ends the run, a new cell before it doesn't.
    let wrapped = |input: &str| run(&format!("abcdefg{input}")).row(0).unwrap().is_wrapped();
    assert!(wrapped("\x1b[42;1;1;1;5$x"));
    assert!(!wrapped("\x1b[42;1;1;1;6$x"));
    assert!(!wrapped("\x1b[1;6;1;6$z"));
    assert!(!wrapped("\x1b[1;1;1;1;1;1;6;1$v"));
    assert!(wrapped("\x1b[1;1;1;6;1$r"));
}

#[test]
fn the_extent_can_be_asked_for() {
    let mut term = run("\x1b[2*x");
    let ask = b"\x1bP$q*x\x1b\\";
    let reply = |text: &str| vec![Event::Reply(text.into())];
    assert_eq!(term.feed(ask), reply("\x1bP1$r2*x\x1b\\"));
    term.feed(b"\x1b[7*x");
    assert_eq!(term.feed(ask), reply("\x1bP1$r2*x\x1b\\"));
    term.feed(b"\x1bc");
    assert_eq!(term.feed(ask), reply("\x1bP1$r0*x\x1b\\"));
}
