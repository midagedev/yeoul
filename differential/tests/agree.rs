//! Apart from the deliberate differences, both do the same.
//!
//! The seeds are fixed. `VT_SEED` moves them and `VT_PROGRAMS` changes how many programs run.

use differential::program::{Kinds, random};
use differential::reference::Reference;
use differential::snapshot::Snapshot;
use differential::{Stats, compare_counting, raw, shrink};
use rattle_vt::Term;

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn check(kinds: Kinds, len: usize, share: u64) {
    let first = setting("VT_SEED", 1);
    let mut stats = Stats::default();
    for seed in first..first + setting("VT_PROGRAMS", 4000) / share {
        let program = random(seed, kinds, len);
        if compare_counting(&program, false, &mut stats).is_some() {
            let small = shrink(&program, false);
            let what = compare_counting(&small, false, &mut stats).map(|mismatch| mismatch.what);
            panic!("seed {seed}: {small:?}\n{}", what.unwrap_or_default());
        }
    }
    println!("{stats:?}");
    // The known differences must not swallow the test.
    assert!(stats.compared > 4 * stats.skipped, "{stats:?}");
}

#[test]
fn narrow_text() {
    let kinds = Kinds {
        wide: false,
        resize: false,
        alt: false,
        own: false,
    };
    check(kinds, 100, 1);
}

#[test]
fn wide_text_and_both_screens() {
    let kinds = Kinds {
        resize: false,
        ..Kinds::ALL
    };
    check(kinds, 100, 1);
}

#[test]
fn everything_with_resizes() {
    check(Kinds::ALL, 40, 1);
}

#[test]
fn random_bytes() {
    let first = setting("VT_SEED", 1);
    for seed in first..first + setting("VT_PROGRAMS", 4000) {
        let bytes = raw::random(seed);
        if raw::compare(&bytes.concat()).is_some() {
            let small = raw::shrink(&bytes, |bytes| raw::compare(bytes).is_some()).concat();
            panic!(
                "seed {seed}: \"{}\"\n{}",
                small.escape_ascii(),
                raw::compare(&small).unwrap_or_default()
            );
        }
    }
}

/// Runs one program on both, with nothing avoided, and expects this screen of both.
fn same(cols: usize, rows: usize, input: &str, screen: &[&str]) {
    let mut ours = Term::new(cols, rows, 100);
    let mut theirs = Reference::new(cols, rows, 100);
    let events = ours.feed(input.as_bytes());
    theirs.feed(input.as_bytes());
    if let Some(what) = {
        let their_events = theirs.events();
        Snapshot::of(&ours)
            .with(events)
            .difference(&theirs.snapshot().with(their_events))
    } {
        panic!("{input:?}\n{what}");
    }
    let text = ours.text();
    assert_eq!(text.lines().collect::<Vec<_>>(), screen, "{input:?}");
}

#[test]
fn everyday_output() {
    same(8, 2, "one\r\ntwo\r\nthree", &["two", "three"]);
    same(4, 3, "abcdefgh", &["abcd", "efgh", ""]);
    same(4, 2, "한글한", &["한글", "한"]);
    same(5, 2, "한글한", &["한글", "한"]);
    same(4, 1, "e\u{301}x", &["e\u{301}x"]);
    same(6, 1, "\x1b(0lqk\x1b(B|", &["┌─┐|"]);
    same(8, 1, "abcdef\x1b[3D\x1b[1P\x1b[2@", &["abc  ef"]);
    same(8, 1, "abcdef\x1b[3D\x1b[2X", &["abc  f"]);
    same(
        4,
        4,
        "a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[3H\n",
        &["a", "c", "", "d"],
    );
    same(
        4,
        4,
        "a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[2H\x1bM",
        &["a", "", "b", "d"],
    );
    same(4, 3, "a\r\nb\r\nc\x1b[2S", &["c", "", ""]);
    same(4, 3, "a\r\nb\r\nc\x1b[2T", &["", "", "a"]);
    same(20, 1, "a\tb\x1b[3g\r\tc", &["a       b          c"]);
    same(6, 2, "main\x1b[?1049halt\x1b[?1049l!", &["main!", ""]);
    same(6, 1, "ab\x1b7cd\x1b8X", &["abXd"]);
    same(6, 1, "abc\r\x1b[4hX\x1b[4lY", &["XYbc"]);
    same(6, 1, "\x1b[?7labcdefgh", &["abcdeh"]);
    same(6, 2, "x\x1b[4b", &["xxxxx", ""]);
}

/// Both take the same number of columns for every character, apart from those of difference 37.
#[test]
fn widths() {
    let mut different: Vec<(u32, usize, usize)> = Vec::new();
    for ch in ('\u{20}'..=char::MAX).filter(|&ch| ch != '\u{7f}') {
        let mut theirs = Reference::new(8, 1, 0);
        let mut bytes = [0; 4];
        theirs.feed(ch.encode_utf8(&mut bytes).as_bytes());
        let (ours, theirs) = (rattle_vt::char_width(ch), theirs.snapshot().cursor.1);
        if ours != theirs {
            different.push((u32::from(ch), ours, theirs));
        }
    }
    let ranges = ranges(&different);
    assert_eq!(ranges, differential::cases::WIDTHS, "{ranges:x?}");
}

/// First and last code point, our width and theirs.
fn ranges(all: &[(u32, usize, usize)]) -> Vec<(u32, u32, usize, usize)> {
    let mut out: Vec<(u32, u32, usize, usize)> = Vec::new();
    for &(point, ours, theirs) in all {
        match out.last_mut() {
            Some(last) if last.1 + 1 == point && (last.2, last.3) == (ours, theirs) => {
                last.1 = point
            }
            _ => out.push((point, point, ours, theirs)),
        }
    }
    out
}
