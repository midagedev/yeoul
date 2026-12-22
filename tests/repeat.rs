//! REP with a count does the same as one REP for each.

use yeoul::Term;

/// Everything but the parser, which still has the last number.
fn screen(term: &Term) -> String {
    let all = format!("{term:?}");
    let start = all.find("screen:").expect("the screen");
    all[start..].to_owned()
}

#[test]
fn a_count_is_as_many_single_ones() {
    let states = [
        "",
        "\x1b[?7l",
        "\x1b[4h",
        "\x1b[4h\x1b[?7l",
        "moved on\x1b[4h\x1b[H",
        "\x1b[?69h\x1b[3;8s\x1b[2;4r",
        "\x1b[2;3r\x1b[3H",
        "\x1b[31mlong enough to go on in the next row\x1b[4D",
        "\x1b[44m\x1b[2J\x1b[2;9H",
        "\x1b(0",
        "\x1b*0\x1bN",
    ];
    let texts = [
        "a",
        "q",
        "é",
        "한",
        "🙂",
        "🇰",
        "👩",
        "👩\u{200d}",
        "e\u{301}",
        "ᄀ",
        "ᅡ",
        "क",
        "❤",
        "\u{ad}",
        "\u{600}",
        "abcdefghij",
        "a\x1b(0",
        "a\x1b*0\x1bN",
    ];
    for clusters in ["", "\x1b[?2027h"] {
        for state in states {
            for text in texts {
                for count in [1, 2, 3, 9, 10, 11, 25, 64, 300, 1000] {
                    let input = [format!("\x1b[{count}b"), "\x1b[1b".repeat(count)];
                    let [together, apart] = input.map(|input| {
                        let mut term = Term::new(10, 5, 20);
                        // What comes after shows whether they agree about the cluster before the cursor.
                        term.feed(format!("{clusters}{state}{text}{input}").as_bytes());
                        let before = screen(&term);
                        term.feed("\u{301}\u{200d}👩\x1b[1b".as_bytes());
                        before + &screen(&term)
                    });
                    assert!(
                        together == apart,
                        "{clusters:?} {state:?} {text:?} {count}\n{together}\n\n{apart}"
                    );
                }
            }
        }
    }
}
