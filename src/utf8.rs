//! Text at the start of bytes that may hold anything.
//!
//! The rows keep their text as bytes that were checked here, as making a `str` checks each of them once more. That took
//! a third of the time for text that isn't ASCII, and is left to those who read a row.

use crate::width::{char_width, table_width};

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x80 * ONES;
const SPACES: u64 = 0x20 * ONES;

/// How many of the first bytes are printable ASCII.
#[inline(always)]
pub(crate) fn ascii_run(bytes: &[u8]) -> usize {
    let mut rest = bytes;
    // Eight at a time.
    while let [a, b, c, d, e, f, g, h, more @ ..] = rest {
        let others = not_printable(u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]));
        if others != 0 {
            return bytes.len() - rest.len() + others.trailing_zeros() as usize / 8;
        }
        rest = more;
    }
    while let [0x20..=0x7e, more @ ..] = rest {
        rest = more;
    }
    bytes.len() - rest.len()
}

/// Of eight bytes, the highest bit of the first one that isn't printable ASCII is the lowest bit that is set here.
#[inline]
fn not_printable(word: u64) -> u64 {
    // Of the bytes below 0x80, 1 more sets the highest bit in 0x7f only, and 0x20 less in C0 only. What is carried into
    // the next byte or borrowed from it comes from one that is found already.
    (word | word.wrapping_add(ONES) | word.wrapping_sub(SPACES)) & HIGH
}

/// The first character and its length in bytes, if it is well-formed, complete, and neither a C0 control nor DEL.
#[inline]
pub(crate) fn decode(bytes: &[u8]) -> Option<(char, usize)> {
    let (point, least, len) = match *bytes {
        [a @ 0x20..=0x7e, ..] => (u32::from(a), 0x20, 1),
        [a @ 0xc2..=0xdf, b @ 0x80..=0xbf, ..] => {
            (u32::from(a & 0x1f) << 6 | u32::from(b & 0x3f), 0x80, 2)
        }
        [a @ 0xe0..=0xef, b @ 0x80..=0xbf, c @ 0x80..=0xbf, ..] => {
            let point = u32::from(a & 0x0f) << 12 | u32::from(b & 0x3f) << 6 | u32::from(c & 0x3f);
            (point, 0x800, 3)
        }
        [
            a @ 0xf0..=0xf4,
            b @ 0x80..=0xbf,
            c @ 0x80..=0xbf,
            d @ 0x80..=0xbf,
            ..,
        ] => {
            let point = u32::from(a & 0x07) << 18
                | u32::from(b & 0x3f) << 12
                | u32::from(c & 0x3f) << 6
                | u32::from(d & 0x3f);
            (point, 0x10000, 4)
        }
        _ => return None,
    };
    if point < least {
        return None;
    }
    Some((char::from_u32(point)?, len))
}

/// Whether `bytes` start with a character from U+4000 to U+9FFF or from U+B000 to U+CFFF, which is most of Chinese and
/// Korean. All of them are wide, and none joins another in a cluster.
#[inline]
pub(crate) fn is_common(bytes: &[u8]) -> bool {
    matches!(
        bytes,
        [0xe4..=0xe9 | 0xeb | 0xec, 0x80..=0xbf, 0x80..=0xbf, ..]
    )
}

/// The most marks that a character keeps. The Unicode Standard Annex #15 has this number in its Stream-Safe Text Format, as
/// more than any language needs.
pub(crate) const MAX_MARKS: usize = 30;

/// The longest run of characters that take a column each, or two, and fit into `room` columns. With `marks`, each of them
/// can have marks behind it. Returns its length in bytes and in columns, and how many marks the last character has. The
/// first two are the same only if all of it is ASCII.
#[inline(always)]
pub(crate) fn fit(bytes: &[u8], room: usize, marks: bool) -> (usize, usize, usize) {
    let run = ascii_run(&bytes[..bytes.len().min(room)]);
    if run < bytes.len() && bytes[run] >= 0x80 {
        fit_any(bytes, room, run, marks)
    } else {
        (run, run, 0)
    }
}

/// The same after a run of ASCII that fits.
fn fit_any(bytes: &[u8], room: usize, ascii: usize, marks: bool) -> (usize, usize, usize) {
    let most = if marks { MAX_MARKS } else { 0 };
    let mut rest = &bytes[ascii..];
    let mut left = room - ascii;
    // The marks of the last character. As long as there is none, it's as if it had them all.
    let mut stacked = if ascii == 0 { most } else { 0 };
    loop {
        if let [a, b, c, d, e, f, g, h, ..] = rest {
            // Most of what isn't ASCII has three bytes.
            let word = u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]);
            if word & 0xc0_c0f0 == 0x80_80e0 {
                let point = (word & 0x0f) << 12 | (word >> 2) & 0xfc0 | (word >> 16) & 0x3f;
                let width = table_width(point as u32);
                if point < 0x800 || width > left {
                    break;
                }
                if width > 0 {
                    left -= width;
                    rest = &rest[3..];
                    stacked = 0;
                    continue;
                }
            }
        }
        if let [0..0x80, ..] = rest {
            let run = ascii_run(&rest[..rest.len().min(left)]);
            if run == 0 {
                break;
            }
            left -= run;
            rest = &rest[run..];
            stacked = 0;
        }
        let (size, width) = measure(rest);
        if width > left {
            break;
        }
        left -= width;
        if width == 0 {
            if size == 0 || stacked == most {
                break;
            }
            stacked += 1;
        } else {
            stacked = 0;
        }
        rest = &rest[size..];
    }
    (bytes.len() - rest.len(), room - left, stacked)
}

/// The length and the columns of the character that `bytes` start with. Neither if there is none, or a control.
#[inline(always)]
fn measure(bytes: &[u8]) -> (usize, usize) {
    if let [a, b, c, d, e, f, g, h, ..] = bytes {
        // Most of what isn't ASCII has three bytes.
        let word = u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]);
        if word & 0xc0_c0f0 == 0x80_80e0 {
            let point = (word & 0x0f) << 12 | (word >> 2) & 0xfc0 | (word >> 16) & 0x3f;
            let width = table_width(point as u32);
            // The table has 0 for surrogates too, which are no characters.
            if point < 0x800 || width == 0 && matches!(point, 0xd800..0xe000) {
                return (0, 0);
            }
            return (3, width);
        }
        if word & 0xc0c0_c0f8 == 0x8080_80f0 {
            // Most emoji. The others go the way for every character.
            let point = (word & 0x07) << 18
                | (word << 4) & 0x3_f000
                | (word >> 10) & 0xfc0
                | (word >> 24) & 0x3f;
            if matches!(point, 0x1f000..0x20000) {
                return (4, table_width(point as u32));
            }
        }
    }
    let Some((ch, size)) = decode(bytes) else {
        return (0, 0);
    };
    if matches!(ch, '\u{7f}'..'\u{a0}') {
        return (0, 0);
    }
    (size, char_width(ch))
}

/// The last character of text that [`fit`] or [`decode`] has checked.
#[inline]
pub(crate) fn last(text: &[u8]) -> Option<char> {
    match *text {
        [.., byte @ 0..0x80] => Some(char::from(byte)),
        // Most of what isn't ASCII has three bytes.
        [.., a @ 0xe0..=0xef, b, c] => char::from_u32(
            u32::from(a & 0x0f) << 12 | u32::from(b & 0x3f) << 6 | u32::from(c & 0x3f),
        ),
        _ => last_of_any(text),
    }
}

fn last_of_any(text: &[u8]) -> Option<char> {
    let mut start = text.len().checked_sub(1)?;
    while start > 0 && matches!(text[start], 0x80..=0xbf) {
        start -= 1;
    }
    decode(&text[start..]).map(|(ch, _)| ch)
}

/// `text` up to the last byte that isn't a space.
#[inline]
pub(crate) fn without_spaces(text: &[u8]) -> &[u8] {
    let mut text = text;
    while let [more @ .., b' '] = text {
        text = more;
    }
    text
}

/// Adds `text` to `out`.
///
/// Rattle's copy goes through what is left over from 8 bytes one by one, so its end comes as 16 bytes, some of which the
/// first copy may have brought already. And a copy of a few bytes costs it as much as ten or so that come one by one.
#[inline]
pub(crate) fn append(out: &mut Vec<u8>, text: &[u8]) {
    if text.len() < 8 {
        let mut rest = text;
        while let [byte, more @ ..] = rest {
            out.push(*byte);
            rest = more;
        }
    } else if let Some(last) = text.last_chunk::<16>() {
        let end = out.len() + text.len();
        out.extend_from_slice(&text[..text.len() / 16 * 16]);
        out.truncate(end - 16);
        out.extend_from_slice(last);
    } else {
        out.extend_from_slice(text);
    }
}

/// Text that has been checked before, as a `str`.
#[inline]
pub(crate) fn checked(text: &[u8]) -> &str {
    str::from_utf8(text).unwrap_or("")
}

/// Adds `ch` to the end of `text`.
#[inline]
pub(crate) fn push(text: &mut Vec<u8>, ch: char) {
    if ch.is_ascii() {
        text.push(ch as u8);
        return;
    }
    append(text, ch.encode_utf8(&mut [0; 4]).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster::apart;

    /// How long the run without marks is, and its columns.
    fn both(bytes: &[u8], room: usize) -> (usize, usize) {
        let (len, cols, marks) = fit(bytes, room, false);
        assert_eq!(marks, 0);
        (len, cols)
    }

    /// What the standard library says of the first character.
    fn expected(bytes: &[u8]) -> Option<(char, usize)> {
        let valid = match str::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => str::from_utf8(&bytes[..error.valid_up_to()]).unwrap(),
        };
        let ch = valid.chars().next()?;
        (!matches!(ch, ..'\u{20}' | '\u{7f}')).then_some((ch, ch.len_utf8()))
    }

    #[test]
    fn every_start_of_a_character() {
        // Every kind of byte that the tables of well-formed UTF-8 tell apart.
        const NEXT: [u8; 13] = [
            0, b' ', 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xc2, 0xe1, 0xff,
        ];
        for a in 0..=u8::MAX {
            assert_eq!(decode(&[a]), expected(&[a]));
            for b in 0..=u8::MAX {
                assert_eq!(decode(&[a, b]), expected(&[a, b]));
                for c in NEXT {
                    for bytes in [&[a, b, c][..], &[a, b, c, 0x80], &[a, b, c, b'a']] {
                        assert_eq!(decode(bytes), expected(bytes), "{bytes:x?}");
                        let fits = match expected(bytes) {
                            Some((ch, len)) if char_width(ch) > 0 => (len, char_width(ch)),
                            _ => (0, 0),
                        };
                        // The rest may fit too.
                        assert_eq!(both(&bytes[..fits.0.max(1)], 2), fits, "{bytes:x?}");
                        assert_eq!(both(bytes, 1).0 > 0, fits.1 == 1, "{bytes:x?}");
                    }
                }
            }
        }
        assert_eq!(decode(&[]), None);
    }

    #[test]
    fn every_character() {
        for ch in '\u{a0}'..=char::MAX {
            let mut text = Vec::new();
            push(&mut text, ch);
            let common = matches!(ch, '\u{4000}'..'\u{a000}' | '\u{b000}'..'\u{d000}');
            assert_eq!(is_common(&text), common);
            assert!(!common || char_width(ch) == 2 && apart(&text) == 3);
            assert_eq!(decode(&text), Some((ch, text.len())));
            assert_eq!(last(&text), Some(ch));
            let width = char_width(ch);
            let fits = if width == 0 { 0 } else { text.len() };
            assert_eq!(both(&text, 2), (fits, width), "{ch:?}");
            assert_eq!(both(&text, 1).0 > 0, width == 1, "{ch:?}");
        }
    }

    #[test]
    fn runs_of_ascii() {
        for byte in 0..=u8::MAX {
            for at in 0..20 {
                let mut bytes = [b' ', b'~', b'a', 0x7d, b'@'].repeat(4);
                bytes[at] = byte;
                let run = if matches!(byte, 0x20..=0x7e) { 20 } else { at };
                assert_eq!(ascii_run(&bytes), run, "{byte:x} at {at}");
            }
        }
    }

    #[test]
    fn what_fits() {
        let text = "ab한글cdefghijklé日".as_bytes();
        for (room, expected) in [
            (0, (0, 0)),
            (1, (1, 1)),
            (3, (2, 2)),
            (4, (5, 4)),
            (6, (8, 6)),
            (15, (17, 15)),
            (17, (20, 17)),
            (18, (20, 17)),
            (19, (23, 19)),
            (99, (23, 19)),
        ] {
            assert_eq!(both(text, room), expected, "{room}");
        }
        assert_eq!(both("가\u{301}".as_bytes(), 9), (3, 2));
        assert_eq!(last("a한".as_bytes()), Some('한'));
        assert_eq!(last(b""), None);
    }
    /// Every text of a few of these, against what goes one character at a time.
    #[test]
    fn marks_go_with_their_character() {
        const PIECES: [&str; 9] = [
            "a",
            "\u{e9}",
            "\u{301}",
            "\u{94d}",
            "\u{fe0f}",
            "한",
            "\u{1f600}",
            "\u{85}",
            "        ",
        ];
        for number in 0..PIECES.len().pow(5) {
            let mut text = String::new();
            let mut left = number;
            for _ in 0..5 {
                text.push_str(PIECES[left % PIECES.len()]);
                left /= PIECES.len();
            }
            for room in [0, 1, 2, 3, 5, 40] {
                let (mut len, mut cols, mut stacked) = (0, 0, 0);
                for ch in text.chars() {
                    let width = char_width(ch);
                    if ch == '\u{85}' || width == 0 && len == 0 || cols + width > room {
                        break;
                    }
                    stacked = if width == 0 { stacked + 1 } else { 0 };
                    len += ch.len_utf8();
                    cols += width;
                }
                let bytes = text.as_bytes();
                let fits = fit(bytes, room, true);
                assert_eq!((fits.0, fits.1), (len, cols), "{text:?} in {room}");
                assert!(len == 0 || fits.2 == stacked, "{text:?} in {room}");
            }
        }
        // No more of them than a cell keeps.
        let many = "e".to_string() + &"\u{301}".repeat(MAX_MARKS + 1);
        assert_eq!(
            fit(many.as_bytes(), 9, true),
            (1 + 2 * MAX_MARKS, 1, MAX_MARKS)
        );
        // Half of a surrogate pair is no mark.
        assert_eq!(fit(b"a\xed\xa0\x80bcdef", 9, true), (1, 1, 0));
    }
}
