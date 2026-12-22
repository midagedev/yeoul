//! No input makes the memory grow without limit. `docs/differences.md` lists the limits.

use yeoul::{Event, Term};

/// `Debug` shows every field of the terminal, so its length follows what the terminal keeps.
fn size(term: &Term) -> usize {
    format!("{term:?}").len()
}

/// Feeds what `part` makes until everything is full, and then as much again, which must add nothing. The numbers in
/// `part` have to be of one length for that, so they start at 100000.
#[track_caller]
fn stays_the_same(rounds: usize, part: impl Fn(usize) -> String) {
    let mut term = Term::new(10, 3, 5);
    let mut sizes = [0; 2];
    for (half, size_then) in sizes.iter_mut().enumerate() {
        for round in 0..rounds {
            term.feed(part(100_000 + half * rounds + round).as_bytes());
        }
        *size_then = size(&term);
    }
    assert_eq!(sizes[0], sizes[1]);
}

#[test]
fn what_a_program_can_repeat() {
    // Marks on one character, once by themselves and once with REP.
    stays_the_same(100, |_| "\u{301}".to_owned());
    stays_the_same(3, |_| "\u{301}\x1b[1000b".to_owned());
    // The parts of a sequence and of strings that never end.
    stays_the_same(50, |round| {
        if round == 100_000 {
            "\x1b[1".into()
        } else {
            ";7".into()
        }
    });
    stays_the_same(50, |round| {
        if round == 100_000 {
            "\x1b[".into()
        } else {
            "99999".into()
        }
    });
    stays_the_same(50, |round| {
        if round == 100_000 {
            "\x1b[".into()
        } else {
            " ".into()
        }
    });
    stays_the_same(5000, |round| {
        if round == 100_000 {
            "\x1b]2;".into()
        } else {
            "x".into()
        }
    });
    stays_the_same(5000, |round| {
        if round == 100_000 {
            "\x1bP".into()
        } else {
            "x".into()
        }
    });
    stays_the_same(5000, |round| {
        if round == 100_000 {
            "\x1bP$q".into()
        } else {
            "x".into()
        }
    });
    // Colours, once all of them are set.
    stays_the_same(300, |round| {
        let index = round % 300;
        format!("\x1b]4;{index};#123\x07\x1b]10;#123;#123;#123;#123\x07")
    });
    // Clusters that never end, alone and with REP.
    stays_the_same(100, |_| "\x1b[?2027h👩\u{200d}".to_owned());
    stays_the_same(100, |_| "\x1b[?2027h👩\u{200d}\x1b[99999b".to_owned());
    // Stacks, titles, links and scrollback.
    stays_the_same(300, |_| "\x1b[>5u".to_owned());
    stays_the_same(300, |_| "\x1b[?1049h\x1b[>5u\x1b[?1049l\x1b[>5u".to_owned());
    stays_the_same(100, |round| format!("\x1b]2;{round}\x07\x1b[22t"));
    // As many as it takes for the count of dropped rows to be of one length too.
    stays_the_same(5000, |_| "line\r\n".to_owned());
    // Queries that nobody waits for.
    stays_the_same(100, |_| "\x1b[c\x1b[6n\x07".to_owned());
}

#[test]
fn marks() {
    let mut term = Term::new(4, 1, 0);
    term.feed(format!("e{}x", "\u{301}".repeat(1000)).as_bytes());
    let cells: Vec<_> = term.row(0).unwrap().cells().collect();
    assert_eq!(cells[0].marks().count(), 30);
    let marks: String = cells[1].marks().collect();
    assert_eq!((cells[1].ch, marks.as_str()), ('x', ""));
}

#[test]
fn titles() {
    let mut term = Term::new(4, 1, 0);
    // Whole characters only.
    let events = term.feed(format!("\x1b]2;{}\x07", "한".repeat(3000)).as_bytes());
    assert_eq!(events, [Event::Title("한".repeat(341))]);
    for title in 0..100 {
        term.feed(format!("\x1b]2;{title}\x07\x1b[22t").as_bytes());
    }
    let back = term.feed("\x1b[23t".repeat(100).as_bytes());
    // The first one brings back the title that is set already.
    assert_eq!((back.len(), term.title()), (63, "36"));
}

#[test]
fn text_for_the_clipboard() {
    // The string has 1 MiB, of which "52;c;" takes 5 bytes.
    let most = (1 << 20) - 5;
    for (digits, kept) in [(most / 4 * 4, true), (most / 4 * 4 + 4, false)] {
        let mut term = Term::new(4, 1, 0);
        let mut events = Vec::new();
        for part in format!("\x1b]52;c;{}\x07x", "YWFh".repeat(digits / 4))
            .as_bytes()
            .chunks(65536)
        {
            events.extend(term.feed(part));
        }
        let expected = [Event::Copy("a".repeat(digits / 4 * 3))];
        assert_eq!(events, if kept { &expected[..] } else { &[] }, "{digits}");
        assert_eq!(term.row(0).unwrap().text(), "x");
    }
}

#[test]
fn keyboard_flags() {
    let mut term = Term::new(4, 1, 0);
    term.feed(b"\x1b[>7u");
    term.feed("\x1b[>1u".repeat(256).as_bytes());
    assert_eq!(term.grid().kitty_stack(), [1; 256]);
}

fn target(term: &Term, line: isize, col: usize) -> Option<&str> {
    let link = term.row(line).unwrap().cells().nth(col).unwrap().pen().link;
    term.hyperlink(link).map(|link| link.uri.as_str())
}

#[test]
fn long_links() {
    for (id, uri, kept) in [
        (250, 2083, true),
        (251, 1, false),
        (0, 2084, false),
        (0, 9999, false),
    ] {
        let mut term = Term::new(4, 1, 0);
        let input = format!(
            "\x1b]8;;X\x07a\x1b]8;id={};{}\x07b",
            "i".repeat(id),
            "u".repeat(uri)
        );
        term.feed(input.as_bytes());
        assert_eq!(target(&term, 0, 0), Some("X"));
        assert_eq!(target(&term, 0, 1).map(str::len), kept.then_some(uri));
    }
}

fn link(number: usize) -> String {
    format!("\x1b]8;;{number}\x07x")
}

#[test]
fn links_that_nothing_shows_make_room() {
    let mut term = Term::new(4, 2, 0);
    // One link stays on the main screen while others come and go on the alternate one.
    term.feed(b"\x1b]8;id=keep;KEEP\x07k\x1b]8;;SAVED\x07\x1b[?1049h");
    for number in 0..20_000 {
        term.feed(link(number).as_bytes());
    }
    assert_eq!(target(&term, 1, 0).map(str::len), Some(5));
    term.feed(b"\x1b[?1049ls\x1b]8;id=keep;KEEP\x07k");
    assert_eq!(target(&term, 0, 0), Some("KEEP"));
    assert_eq!(target(&term, 0, 1), Some("SAVED"));
    let cells: Vec<_> = term.row(0).unwrap().cells().collect();
    assert_eq!(cells[0].pen().link, cells[2].pen().link);
}

#[test]
fn the_oldest_links_go_first() {
    let mut term = Term::new(100, 10, 1000);
    for number in 0..4096 {
        term.feed(link(number).as_bytes());
    }
    let shown = |term: &Term| {
        let mut shown = Vec::new();
        for line in -(term.grid().history_len() as isize)..10 {
            for col in 0..100 {
                if term.row(line).unwrap().cells().nth(col).unwrap().ch == 'x' {
                    shown.push(target(term, line, col).map(str::to_owned));
                }
            }
        }
        shown
    };
    let number = |number: usize| Some(number.to_string());
    assert_eq!(shown(&term), (0..4096).map(number).collect::<Vec<_>>());
    term.feed(link(4096).as_bytes());
    // 3072 were left when the last one came.
    let expected = |at| if at < 1024 { None } else { number(at) };
    assert_eq!(shown(&term), (0..4097).map(expected).collect::<Vec<_>>());
    for number in 4097..20_000 {
        term.feed(link(number).as_bytes());
    }
    let shown = shown(&term);
    let kept = shown.iter().filter(|target| target.is_some()).count();
    assert!((3072..=4096).contains(&kept), "{kept}");
    assert!(shown[shown.len() - kept..].iter().all(Option::is_some));
}

#[test]
fn links_that_went_leave_no_runs() {
    // The screen has more links than are kept, so a sweep takes those of its first rows. Their cells are in one style
    // then, and must not go to the scrollback as a run each.
    let mut term = Term::new(120, 40, 1000);
    for number in 0..200_000 {
        term.feed(link(number).as_bytes());
    }
    let oldest = -(term.grid().history_len() as isize);
    let runs = (oldest..oldest + 900).map(|line| term.row(line).unwrap().runs().count());
    assert_eq!(runs.max(), Some(1));
}

#[test]
fn a_cell_that_was_in_the_scrollback_still_has_all_marks_it_may_have() {
    let mut term = Term::new(8, 2, 10);
    term.feed(format!("x{}\r\n", "\u{301}".repeat(30)).as_bytes());
    // Into the scrollback, and back.
    term.resize(8, 1);
    assert_eq!(term.grid().history_len(), 1);
    term.resize(8, 2);
    assert_eq!(term.grid().history_len(), 0);
    term.feed("\x1b[1;2H\u{302}".as_bytes());
    let cell = term.row(0).unwrap().cells().next().unwrap();
    assert_eq!((cell.ch, cell.marks().count()), ('x', 30));
}
