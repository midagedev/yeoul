//! Base64, which is how OSC 52 has its text.

/// The bytes that `text` stands for, or None if it isn't base64. It may lack the padding, or some of it.
pub(crate) fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let mut end = text.len();
    while end > 0 && text.len() - end < 2 && text[end - 1] == b'=' {
        end -= 1;
    }
    let digits = &text[..end];
    let padding = text.len() - end;
    if digits.len() % 4 == 1 || padding > 0 && digits.len() % 4 + padding != 4 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    let (fours, rest) = digits.as_chunks::<4>();
    let mut wrong = 0;
    for [a, b, c, d] in fours {
        let (a, b) = (VALUES[usize::from(*a)], VALUES[usize::from(*b)]);
        let (c, d) = (VALUES[usize::from(*c)], VALUES[usize::from(*d)]);
        wrong |= a | b | c | d;
        out.extend_from_slice(&[a << 2 | b >> 4, b << 4 | c >> 2, c << 6 | d]);
    }
    if wrong > 63 {
        return None;
    }
    for group in rest.chunks(4) {
        let mut bits = 0;
        for &digit in group {
            bits = bits << 6 | value(digit)?;
        }
        bits <<= 6 * (4 - group.len());
        for byte in 0..group.len() - 1 {
            out.push((bits >> (16 - 8 * byte)) as u8);
        }
    }
    Some(out)
}

/// What each digit stands for, and 255 for what is none.
static VALUES: [u8; 256] = values();

const fn values() -> [u8; 256] {
    let mut values = [255; 256];
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut value = 0;
    while value < digits.len() {
        values[digits[value] as usize] = value as u8;
        value += 1;
    }
    values
}

fn value(digit: u8) -> Option<u32> {
    let value = match digit {
        b'A'..=b'Z' => digit - b'A',
        b'a'..=b'z' => digit - b'a' + 26,
        b'0'..=b'9' => digit - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_texts() {
        // RFC 4648, section 10.
        for (text, bytes) in [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg==", "foob"),
            ("Zm9vYmE=", "fooba"),
            ("Zm9vYmFy", "foobar"),
            ("Zg", "f"),
            ("Zm8", "fo"),
            ("7ZWc6riA", "한글"),
        ] {
            assert_eq!(decode(text.as_bytes()), Some(bytes.into()), "{text}");
        }
        assert_eq!(decode(b"+/+/"), Some(vec![0xfb, 0xff, 0xbf]));
    }

    #[test]
    fn what_is_not_base64() {
        for text in [
            "?", "Z", "Zm9vY", "Z===", "Zg=", "=", "====", "Zg==Zg==", "Zm 9", "Zm9-", "한",
        ] {
            assert_eq!(decode(text.as_bytes()), None, "{text}");
        }
    }
}
