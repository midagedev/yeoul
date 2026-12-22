//! Text at the start of bytes that may hold anything.
//!
//! The rows keep their text as bytes that were checked here, as making a `str` checks each of them once more. That took
//! a third of the time for text that isn't ASCII, and is left to those who read a row.

use crate::width::{char_width, table_width};

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x80 * ONES;

/// How many of the first bytes are printable ASCII.
#[inline]
pub(crate) fn ascii_run(bytes: &[u8]) -> usize {
    let mut run = 0;
    // Eight at a time. Of the bytes below 0x80, 1 more sets the highest bit in 0x7f only, and 0x60 more in all but C0.
    while let [a, b, c, d, e, f, g, h, ..] = bytes[run..] {
        let word = u64::from_le_bytes([a, b, c, d, e, f, g, h]);
        // Without the highest bits nothing carries into the next byte.
        let low = word & !HIGH;
        let others = (word | (low + ONES) | !(low + 0x60 * ONES)) & HIGH;
        if others != 0 {
            return run + others.trailing_zeros() as usize / 8;
        }
        run += 8;
    }
    while run < bytes.len() && matches!(bytes[run], 0x20..=0x7e) {
        run += 1;
    }
    run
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

/// The longest run of characters that take a column each, or two, and fit into `room` columns. Returns its length in
/// bytes and in columns. They are the same only if all of it is ASCII.
#[inline]
pub(crate) fn fit(bytes: &[u8], room: usize) -> (usize, usize) {
    let run = ascii_run(&bytes[..bytes.len().min(room)]);
    if run < bytes.len() && bytes[run] >= 0x80 {
        fit_any(bytes, room, run)
    } else {
        (run, run)
    }
}

/// The same after a run of ASCII that fits.
fn fit_any(bytes: &[u8], room: usize, ascii: usize) -> (usize, usize) {
    let mut len = ascii;
    let mut cols = ascii;
    while len < bytes.len() {
        if let [a @ 0xe0..=0xef, b @ 0x80..=0xbf, c @ 0x80..=0xbf, ..] = bytes[len..] {
            // Most of what isn't ASCII, so it doesn't take the way for every character.
            let point = u32::from(a & 0x0f) << 12 | u32::from(b & 0x3f) << 6 | u32::from(c & 0x3f);
            let width = if point < 0x800 || point & 0xf800 == 0xd800 {
                0
            } else {
                table_width(point)
            };
            if width == 0 || cols + width > room {
                break;
            }
            len += 3;
            cols += width;
            continue;
        }
        if bytes[len] < 0x80 {
            let end = bytes.len().min(len + room - cols);
            let run = ascii_run(&bytes[len..end]);
            if run == 0 {
                break;
            }
            len += run;
            cols += run;
            continue;
        }
        let Some((ch, size)) = decode(&bytes[len..]) else {
            break;
        };
        let width = char_width(ch);
        if width == 0 || cols + width > room {
            break;
        }
        len += size;
        cols += width;
    }
    (len, cols)
}

/// The last character of text that [`fit`] or [`decode`] has checked.
#[inline]
pub(crate) fn last(text: &[u8]) -> Option<char> {
    match *text {
        [.., byte @ 0..0x80] => Some(char::from(byte)),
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

/// Text that has been checked before, as a `str`.
#[inline]
pub(crate) fn checked(text: &[u8]) -> &str {
    let text = str::from_utf8(text);
    debug_assert!(text.is_ok());
    text.unwrap_or("")
}

/// Adds `ch` to the end of `text`.
pub(crate) fn push(text: &mut Vec<u8>, ch: char) {
    text.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster::apart;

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
                        assert_eq!(fit(&bytes[..fits.0.max(1)], 2), fits, "{bytes:x?}");
                        assert_eq!(fit(bytes, 1).0 > 0, fits.1 == 1, "{bytes:x?}");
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
            assert_eq!(fit(&text, 2), (fits, width), "{ch:?}");
            assert_eq!(fit(&text, 1).0 > 0, width == 1, "{ch:?}");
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
            assert_eq!(fit(text, room), expected, "{room}");
        }
        assert_eq!(fit("가\u{301}".as_bytes(), 9), (3, 2));
        assert_eq!(last("a한".as_bytes()), Some('한'));
        assert_eq!(last(b""), None);
    }
}
