//! Random bytes, for the parser: malformed sequences, strings, cut and ill-formed UTF-8.
//!
//! The bytes are drawn so that the only complete sequence that does anything is SGR. The screen is large enough for
//! no line to end, so the differences of `known.rs` can't show. The byte 0x9C is left out, as it is difference 29. Titles
//! are compared without what difference 44 is about, and answers to DCS strings are left out for difference 47.

use crate::program::Random;
use crate::reference::Reference;
use crate::snapshot::Snapshot;
use rattle_vt::{Attrs, Event, Term};

const PIECES: [&[u8]; 58] = [
    b"\x1b",
    b"\x1b",
    b"\x1b[",
    b"\x1b[",
    b"\x1b[",
    b"\x1b]",
    b"\x1bP",
    b"\x1bX",
    b"\x1b^",
    b"\x1b_",
    b"\x1b\\",
    b"\x1b\\",
    b";",
    b";",
    b":",
    b"0",
    b"1",
    b"3",
    b"4",
    b"5",
    b"38",
    b"48",
    b"2",
    b"255",
    b"256",
    b"99999",
    b"?",
    b">",
    b"<",
    b"=",
    b" ",
    b"$",
    b"#",
    b"m",
    b"m",
    b"m",
    b"q",
    b"y",
    b"\x07",
    b"\x18",
    b"\x1a",
    b"\x7f",
    b"\r",
    b"\0",
    b"\xc2",
    b"\xa9",
    b"\xe2\x98",
    b"\x83",
    b"\xe2\x98\x83",
    b"\xf0\x9f\x98\x80",
    b"\xf0\x9f",
    b"\xed",
    b"\xa0",
    b"\xff",
    b"\x9d",
    b"\x80",
    "é".as_bytes(),
    "글".as_bytes(),
];

#[must_use]
pub fn random(seed: u64) -> Vec<&'static [u8]> {
    let mut random = Random::new(seed);
    let len = 1 + random.below(40);
    (0..len)
        .map(|_| PIECES[random.below(PIECES.len())])
        .collect()
}

fn printed_replacement(before: &Term, after: &Term) -> bool {
    let col = after.cursor().col;
    col > before.cursor().col
        && after.row(0).is_some_and(|row| {
            row.cells().nth(col - 1).expect("a cell").ch == char::REPLACEMENT_CHARACTER
        })
}

/// Titles without control characters and without space around them, and only if they still change.
fn plain_titles(events: Vec<Event>) -> (Vec<Event>, String) {
    let mut last = String::new();
    let mut out = Vec::new();
    for event in events {
        if let Event::Title(title) = event {
            let kept: String = title.chars().filter(|ch| !ch.is_control()).collect();
            if kept.trim() != last {
                last = kept.trim().to_owned();
                out.push(Event::Title(last.clone()));
            }
        } else {
            out.push(event);
        }
    }
    (out, last)
}

/// What differs, if anything, on an empty screen of 400 by 2.
#[must_use]
pub fn compare(bytes: &[u8]) -> Option<String> {
    let mut ours = Term::new(400, 2, 0);
    let mut theirs = Reference::new(400, 2, 0);
    let (mut events, mut their_events) = (Vec::new(), Vec::new());
    // The last two show whether a sequence is still open.
    for &byte in bytes.iter().chain(b"mx") {
        let before = ours.clone();
        let new = ours.feed(&[byte]);
        // 27: a byte that could be a C1 control where no character goes on.
        if (0x80..0xa0).contains(&byte) && printed_replacement(&before, &ours) {
            ours = before;
            continue;
        }
        // 28: SGR 21.
        let double = |term: &Term| term.cursor().pen.attrs.contains(Attrs::DOUBLE_UNDERLINE);
        if double(&ours) && !double(&before) {
            return None;
        }
        // 47: DECRQSS and XTGETTCAP.
        // 56: the answer to XTQMODKEYS.
        let ours_only = |text: &str| text.starts_with("\x1bP") || text.starts_with("\x1b[>4;");
        events.extend(
            new.into_iter()
                .filter(|event| !matches!(event, Event::Reply(text) if ours_only(text))),
        );
        theirs.feed(&[byte]);
        their_events.extend(theirs.events());
        // 45: a title that CAN or SUB interrupts.
        if matches!(byte, 0x18 | 0x1a) && events.len() != their_events.len() {
            return None;
        }
    }
    // 53: DECBI and DECFI. Controls and other bytes that mean nothing may come between their two.
    let mut printing = bytes
        .iter()
        .filter(|&&byte| matches!(byte, 0x20..=0x7e | 0x1b));
    while let Some(&byte) = printing.next() {
        if byte == 0x1b && matches!(printing.clone().next(), Some(b'6' | b'9')) {
            return None;
        }
    }
    // 30: a colour component over 255.
    if bytes.windows(4).any(|part| part == b"8;2;") {
        return None;
    }
    // 44: a title with ill-formed text.
    let ill_formed = |event: &Event| matches!(event, Event::Title(title) if title.contains(char::REPLACEMENT_CHARACTER));
    if events.iter().any(ill_formed) {
        return None;
    }
    // 48: these two are here only.
    let mut now = Snapshot::of(&ours);
    let cells = now.rows.iter_mut().flat_map(|row| row.cells.iter_mut());
    for pen in cells.map(|cell| &mut cell.pen).chain([&mut now.pen]) {
        pen.attrs.remove(Attrs::BLINK | Attrs::OVERLINE);
    }
    let shot = |snapshot: Snapshot, events| {
        let (events, title) = plain_titles(events);
        Snapshot { title, ..snapshot }.with(events)
    };
    shot(now, events).difference(&shot(theirs.snapshot(), their_events))
}

/// Removes pieces for as long as `differs` holds.
#[must_use]
pub fn shrink<'a>(pieces: &[&'a [u8]], differs: impl Fn(&[u8]) -> bool) -> Vec<&'a [u8]> {
    let mut best = pieces.to_vec();
    loop {
        let before = best.len();
        let mut at = best.len();
        while at > 0 {
            at -= 1;
            let mut trial = best.clone();
            trial.remove(at);
            if differs(&trial.concat()) {
                best = trial;
            }
        }
        if best.len() == before {
            return best;
        }
    }
}
