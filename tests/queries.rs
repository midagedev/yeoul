//! What a program can ask for, from "XTerm Control Sequences" (ctlseqs) and the text on synchronized output
//! (<https://github.com/contour-terminal/vt-extensions/blob/master/synchronized-output.md>).

use yeoul::{Colors, Event, Slot, Term};

const ST: &str = "\x1b\\";

fn replies(term: &mut Term, input: &str) -> Vec<String> {
    let mut replies = Vec::new();
    for event in term.feed(input.as_bytes()) {
        match event {
            Event::Reply(text) => replies.push(text),
            other => panic!("{other:?}"),
        }
    }
    replies
}

fn term() -> Term {
    Term::new(10, 4, 0)
}

/// With a host that has colours.
fn coloured() -> Term {
    let mut colors = Colors::from_ansi(&[(1, 2, 3); 16]);
    colors.set(Slot::Indexed(1), (0xcd, 0, 0x0a));
    colors.set(Slot::Foreground, (0xee, 0xee, 0xec));
    colors.set(Slot::Background, (0, 0x2b, 0x36));
    let mut term = term();
    term.set_host_colors(colors);
    term
}

#[track_caller]
fn check(term: &mut Term, input: &str, expected: &[&str]) {
    assert_eq!(replies(term, input), expected, "{input:?}");
}

#[test]
fn synchronized_output() {
    let mut term = term();
    check(&mut term, "\x1b[?2026$p", &["\x1b[?2026;2$y"]);
    check(&mut term, "\x1b[?2026hab\x1b[?2026$p", &["\x1b[?2026;1$y"]);
    assert!(term.modes().synchronized_output);
    // "The terminal emulator keeps processing incoming text and sequences."
    assert_eq!(term.row(0).unwrap().text(), "ab");
    for reset in ["\x1b[?2026l", "\x1b[!p", "\x1bc"] {
        term.feed(b"\x1b[?2026h");
        term.feed(reset.as_bytes());
        assert!(!term.modes().synchronized_output, "{reset:?}");
    }
}

#[test]
fn the_host_names_itself() {
    let mut term = term();
    check(&mut term, "\x1b[>q\x1b[>0q", &[]);
    term.set_host_name("Some Terminal(1.2)");
    let answer = format!("\x1bP>|Some Terminal(1.2){ST}");
    check(&mut term, "\x1b[>q\x1b[>0q\x1b[>1q", &[&answer, &answer]);
    // The host's settings are no state of the program's.
    check(&mut term, "\x1bc\x1b[>q", &[&answer]);
    term.set_host_name("a\x1b\\\r\n\u{9c}b");
    check(&mut term, "\x1b[>q", &[&format!("\x1bP>|a\\b{ST}")]);
}

#[test]
fn unit_id() {
    // "DCS ! | D D D D D D D D ST", hexadecimal digits.
    check(
        &mut term(),
        "\x1b[=c\x1b[=0c\x1b[=1c",
        &["\x1bP!|00000000\x1b\\"; 2],
    );
}

#[test]
fn colours_that_the_host_gave() {
    let mut term = coloured();
    check(
        &mut term,
        "\x1b]4;1;?\x1b\\",
        &["\x1b]4;1;rgb:cdcd/0000/0a0a\x1b\\"],
    );
    // "When xterm replies, it uses the same terminator used in a query."
    check(
        &mut term,
        "\x1b]4;1;?\x07",
        &["\x1b]4;1;rgb:cdcd/0000/0a0a\x07"],
    );
    check(
        &mut term,
        "\x1b]10;?\x07\x1b]11;?\x1b\\",
        &[
            "\x1b]10;rgb:eeee/eeee/ecec\x07",
            "\x1b]11;rgb:0000/2b2b/3636\x1b\\",
        ],
    );
    // "Each successive parameter changes the next color in the list." This host has no colour of its own for the cursor.
    check(
        &mut term,
        "\x1b]10;?;?;?\x07",
        &[
            "\x1b]10;rgb:eeee/eeee/ecec\x07",
            "\x1b]11;rgb:0000/2b2b/3636\x07",
        ],
    );
    // "Any number of c/spec pairs may be given." The cube and the greys of 256 colours.
    check(
        &mut term,
        "\x1b]4;16;?;196;?;231;?;232;?;255;?\x07",
        &[
            "\x1b]4;16;rgb:0000/0000/0000\x07",
            "\x1b]4;196;rgb:ffff/0000/0000\x07",
            "\x1b]4;231;rgb:ffff/ffff/ffff\x07",
            "\x1b]4;232;rgb:0808/0808/0808\x07",
            "\x1b]4;255;rgb:eeee/eeee/eeee\x07",
        ],
    );
}

#[test]
fn colours_that_nobody_gave() {
    let mut term = term();
    check(
        &mut term,
        "\x1b]4;1;?\x07\x1b]10;?\x07\x1b]11;?\x07\x1b]12;?\x07",
        &[],
    );
    assert_eq!(term.color(Slot::Background), None);
    // What the program set itself is known.
    check(
        &mut term,
        "\x1b]12;#0a0b0c\x07\x1b]12;?\x07",
        &["\x1b]12;rgb:0a0a/0b0b/0c0c\x07"],
    );
}

#[test]
fn colours_that_the_program_sets() {
    let mut term = coloured();
    // XParseColor: 1 to 4 digits for each part are scaled after `rgb:`, and are the highest ones after `#`.
    for (spec, rgb) in [
        ("rgb:12/34/56", (0x12, 0x34, 0x56)),
        ("rgb:f/0/8", (0xff, 0, 0x88)),
        ("rgb:fff/800/7ff", (0xff, 0x80, 0x7f)),
        ("rgb:ffff/1212/0000", (0xff, 0x12, 0)),
        ("RGB:AB/cD/ef", (0xab, 0xcd, 0xef)),
        ("#3a7", (0x30, 0xa0, 0x70)),
        ("#123456", (0x12, 0x34, 0x56)),
        ("#123456789", (0x12, 0x45, 0x78)),
        ("#123456789abc", (0x12, 0x56, 0x9a)),
    ] {
        term.feed(format!("\x1b]104\x07\x1b]4;1;{spec}\x07").as_bytes());
        assert_eq!(term.color(Slot::Indexed(1)), Some(rgb), "{spec}");
    }
    let host = Some((0xcd, 0, 0x0a));
    for wrong in [
        "",
        "x",
        "rgb:",
        "rgb:1/2",
        "rgb:1/2/3/4",
        "rgb:12345/0/0",
        "rgb:g/0/0",
        "rgb:/0/0",
        "rgb:+1/0/0",
        "#12",
        "#12345",
        "#",
        "#gggggg",
        "rgb:é/0/0",
    ] {
        term.feed(format!("\x1b]104\x07\x1b]4;1;{wrong}\x07").as_bytes());
        assert_eq!(term.color(Slot::Indexed(1)), host, "{wrong}");
    }
    // Several at once; a wrong one is left out.
    term.feed(b"\x1b]4;2;#010101;300;#020202;x;#030303;3;?;4;#040404\x07\x1b]10;#050505;#060606;#070707;#080808\x07");
    assert_eq!(term.color(Slot::Indexed(2)), Some((1, 1, 1)));
    assert_eq!(term.color(Slot::Indexed(4)), Some((4, 4, 4)));
    assert_eq!(term.color(Slot::Foreground), Some((5, 5, 5)));
    assert_eq!(term.color(Slot::Background), Some((6, 6, 6)));
    assert_eq!(term.color(Slot::Cursor), Some((7, 7, 7)));
    // The host changes its colours. What the program set stays.
    let mut colors = Colors::default();
    colors.set(Slot::Indexed(3), (9, 9, 9));
    term.set_host_colors(colors);
    assert_eq!(term.color(Slot::Indexed(3)), Some((9, 9, 9)));
    assert_eq!(term.color(Slot::Indexed(2)), Some((1, 1, 1)));
}

#[test]
fn colours_that_go_back() {
    let set = "\x1b]4;1;#010101;2;#010101;3;#010101\x07\x1b]10;#010101;#010101;#010101\x07";
    let slots = [
        Slot::Indexed(1),
        Slot::Indexed(2),
        Slot::Indexed(3),
        Slot::Foreground,
        Slot::Background,
        Slot::Cursor,
    ];
    for (reset, back) in [
        (
            "\x1b]104;1;3\x07",
            &[true, false, true, false, false, false],
        ),
        ("\x1b]104\x07", &[true, true, true, false, false, false]),
        ("\x1b]104;\x07", &[true, true, true, false, false, false]),
        (
            "\x1b]104;x;2\x07",
            &[false, true, false, false, false, false],
        ),
        ("\x1b]110\x07", &[false, false, false, true, false, false]),
        ("\x1b]111\x1b\\", &[false, false, false, false, true, false]),
        ("\x1b]112;\x07", &[false, false, false, false, false, true]),
        ("\x1bc", &[true; 6]),
    ] {
        let mut term = coloured();
        let host = slots.map(|slot| term.color(slot));
        term.feed(set.as_bytes());
        term.feed(reset.as_bytes());
        for (at, slot) in slots.into_iter().enumerate() {
            let expected = if back[at] { host[at] } else { Some((1, 1, 1)) };
            assert_eq!(term.color(slot), expected, "{reset:?} {slot:?}");
        }
    }
}

#[test]
fn settings() {
    let status = |setting: &str| format!("\x1bP$q{setting}{ST}");
    let is = |text: &str| format!("\x1bP1$r{text}{ST}");
    for (input, setting, answer) in [
        ("", "m", "0m"),
        ("\x1b[1m", "m", "0;1m"),
        ("\x1b[1;2;3;4;7;8;9m", "m", "0;1;2;3;4;7;8;9m"),
        ("\x1b[21m", "m", "0;4:2m"),
        ("\x1b[4:3m", "m", "0;4:3m"),
        ("\x1b[4:4m", "m", "0;4:4m"),
        ("\x1b[4:5m", "m", "0;4:5m"),
        ("\x1b[31;102m", "m", "0;31;102m"),
        ("\x1b[95;44m", "m", "0;95;44m"),
        (
            "\x1b[38;5;200;48;2;1;2;3;58;5;9m",
            "m",
            "0;38:5:200;48:2::1:2:3;58:5:9m",
        ),
        ("", "r", "1;4r"),
        ("\x1b[2;3r", "r", "2;3r"),
        ("", " q", "0 q"),
        ("\x1b[1 q", " q", "1 q"),
        ("\x1b[4 q", " q", "4 q"),
        ("\x1b[5 q", " q", "5 q"),
    ] {
        let mut term = term();
        check(
            &mut term,
            &format!("{input}{}", status(setting)),
            &[&is(answer)],
        );
        // Setting what was reported changes nothing.
        let before = (*term.cursor(), term.scroll_region(), term.cursor_style());
        term.feed(format!("\x1b7\x1b[{answer}\x1b8").as_bytes());
        let pen = term.cursor().pen;
        assert_eq!(
            (*term.cursor(), term.scroll_region(), term.cursor_style()),
            before
        );
        term.feed(format!("\x1b[1;35;4:3m\x1b[{answer}").as_bytes());
        if setting == "m" {
            assert_eq!(term.cursor().pen, pen, "{answer}");
        }
    }
}

/// "DCS 0 $ r ST for invalid requests." Nothing that the program sent may come back: a reply is typed into whatever reads
/// next, and that can be a shell.
#[test]
fn settings_that_do_not_exist() {
    let long = "m".repeat(9000);
    for setting in [
        "z",
        "",
        "mm",
        " r",
        "\necho x\n",
        "$(x)",
        "|",
        "m;",
        "é",
        &long,
    ] {
        check(
            &mut term(),
            &format!("\x1bP$q{setting}{ST}"),
            &[&format!("\x1bP0$r{ST}")],
        );
    }
}

#[test]
fn capabilities() {
    // "The strings are encoded in hexadecimal": Co is 436F, 256 is 323536.
    let ask = |names: &str| format!("\x1bP+q{names}{ST}");
    let colors = format!("\x1bP1+r436F=323536{ST}");
    let no = format!("\x1bP0+r{ST}");
    check(&mut term(), &ask("436F"), &[&colors]);
    check(&mut term(), &ask("436f"), &[&colors]);
    check(
        &mut term(),
        &ask("636F6C6F7273"),
        &[&format!("\x1bP1+r636F6C6F7273=323536{ST}")],
    );
    check(
        &mut term(),
        &ask("524742"),
        &[&format!("\x1bP1+r524742=382F382F38{ST}")],
    );
    // 24 bits of colour, as tmux has it, and curly underlines, as kitty: they have no value.
    check(
        &mut term(),
        &ask("5463;5375"),
        &[&format!("\x1bP1+r5463{ST}"), &format!("\x1bP1+r5375{ST}")],
    );
    check(
        &mut term(),
        &ask("436F;5858;436F"),
        &[&colors, &no, &colors],
    );
    for wrong in ["", "4", "436F4", "zz", "Co", "`x`"] {
        check(&mut term(), &ask(wrong), &[&no]);
    }
}

#[test]
fn strings_that_ask_for_nothing() {
    for input in [
        // Not ended yet, or dropped.
        "\x1bP$qm",
        "\x1bP$qm\x18",
        "\x1b]4;1;?",
        "\x1b]4;1;?\x1a",
        // Other strings.
        "\x1bPq$qm\x1b\\",
        "\x1b_$qm\x1b\\",
        "\x1bP1$qm\x1b\\",
        "\x1bP$\x1b\\",
        "\x1bP\x1b\\",
        // No such colours.
        "\x1b]4;256;?\x07",
        "\x1b]4;-1;?\x07",
        "\x1b]4;+1;?\x07",
        "\x1b]4;;?\x07",
        "\x1b]4;1\x07",
        "\x1b]4\x07",
        "\x1b]10\x07",
        "\x1b]13;?\x07",
        "\x1b]04;1;?\x07",
    ] {
        let mut term = coloured();
        assert_eq!(term.feed(input.as_bytes()), [], "{input:?}");
        assert_eq!(term.text().trim(), "");
    }
}

/// Reports that need no question to be asked twice are an old way to make a terminal type commands.
#[test]
fn the_title_is_never_reported() {
    let mut term = term();
    term.feed(b"\x1b]2;echo x\x07");
    for ask in ["\x1b[21t", "\x1b[20t", "\x1b]2;?\x07", "\x1bP$q2\x1b\\"] {
        for event in term.feed(ask.as_bytes()) {
            assert!(!format!("{event:?}").contains("echo"), "{ask:?}");
        }
    }
}

#[test]
fn a_string_full_of_questions() {
    let mut term = coloured();
    let events = term.feed(format!("\x1b]4{}\x07", ";1;?".repeat(1000)).as_bytes());
    assert_eq!(events.len(), 256);
    let events = term.feed(format!("\x1bP+q{}{ST}", "436F;".repeat(2000)).as_bytes());
    assert_eq!(events.len(), 256);
    // Every colour once is no more than that.
    let all: String = (0..256).map(|index| format!(";{index};?")).collect();
    assert_eq!(term.feed(format!("\x1b]4{all}\x07").as_bytes()).len(), 256);
}

#[test]
fn modify_other_keys() {
    let mut term = Term::new(20, 2, 0);
    let mut ask = |input: &str| {
        let events = term.feed(format!("{input}\x1b[?4m").as_bytes());
        (term.modes().modify_other_keys, events)
    };
    let answer = |value| (value, vec![Event::Reply(format!("\x1b[>4;{value}m"))]);
    assert_eq!(ask(""), answer(0));
    assert_eq!(ask("\x1b[>4;2m"), answer(2));
    // Another resource, and a value that there isn't.
    assert_eq!(ask("\x1b[>1;1m\x1b[>4;9m"), answer(2));
    assert_eq!(ask("\x1b[>4m"), answer(0));
    assert_eq!(ask("\x1b[>4;1m"), answer(1));
    assert_eq!(ask("\x1b[>4n"), answer(0));
    assert_eq!(ask("\x1b[>4;1m\x1b[>m"), answer(0));
    assert_eq!(ask("\x1b[>4;1m\x1b[!p"), answer(0));
}

/// <https://github.com/contour-terminal/contour/blob/master/docs/vt-extensions/color-palette-update-notifications.md>
#[test]
fn a_program_hears_whether_the_host_is_dark() {
    let mut term = Term::new(20, 3, 0);
    let ask = "\x1b[?996n";
    assert_eq!(replies(&mut term, ask), [""; 0]);
    assert_eq!(term.set_host_dark(true), None);
    assert_eq!(replies(&mut term, ask), ["\x1b[?997;1n"]);
    assert_eq!(replies(&mut term, "\x1b[?2031$p"), ["\x1b[?2031;2$y"]);
    term.feed(b"\x1b[?2031h");
    assert_eq!(replies(&mut term, "\x1b[?2031$p"), ["\x1b[?2031;1$y"]);
    assert_eq!(term.set_host_dark(true), None);
    assert_eq!(term.set_host_dark(false), Some("\x1b[?997;2n"));
    // A reset ends the messages, and the host is as it was.
    term.feed(b"\x1bc");
    assert_eq!(term.set_host_dark(true), None);
    assert_eq!(replies(&mut term, ask), ["\x1b[?997;1n"]);
}
