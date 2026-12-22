//! Random bytes, for the parser: malformed sequences, strings, cut and ill-formed UTF-8.
//!
//! The bytes are drawn so that the only complete sequence that does anything is SGR. The screen is large enough for
//! no line to end, so the differences of `known.rs` can't show. The byte 0x9C is left out, as it is difference 29.

use crate::program::Random;
use crate::reference::Reference;
use crate::snapshot::Snapshot;
use rattle_vt::{Attrs, Term};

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
        && after
            .row(0)
            .is_some_and(|row| row.cells()[col - 1].ch == char::REPLACEMENT_CHARACTER)
}

/// What differs, if anything, on an empty screen of 400 by 2.
#[must_use]
pub fn compare(bytes: &[u8]) -> Option<String> {
    let mut ours = Term::new(400, 2, 0);
    let mut theirs = Reference::new(400, 2, 0);
    // The last two show whether a sequence is still open.
    for &byte in bytes.iter().chain(b"mx") {
        let before = ours.clone();
        ours.feed(&[byte]);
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
        theirs.feed(&[byte]);
    }
    // 30: a colour component over 255.
    if bytes.windows(4).any(|part| part == b"8;2;") {
        return None;
    }
    Snapshot::of(&ours).difference(&theirs.snapshot())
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
