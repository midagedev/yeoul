//! The compressed format of RFC 1950 and 1951, only to read it: programs may send pictures in it.

/// Reads a bit stream, lowest bit first.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
    held: u64,
    count: u32,
}

impl Bits<'_> {
    /// Holds 56 bits or more, or all that there are.
    #[inline]
    fn fill(&mut self) {
        let bytes = self.bytes;
        if let Some([a, b, c, d, e, f, g, h, ..]) = bytes.get(self.at..) {
            // What doesn't fit is cut off, and comes again at the same place.
            self.held |= u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]) << self.count;
            let more = (63 - self.count) / 8;
            self.at += more as usize;
            self.count += more * 8;
            return;
        }
        while self.count < 56
            && let Some(&byte) = bytes.get(self.at)
        {
            self.held |= u64::from(byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
    }

    /// Goes on `count` bits further, which are held.
    #[inline]
    fn skip(&mut self, count: u32) {
        self.held >>= count;
        self.count -= count;
    }

    /// The next `count` bits, at most 16. None at the end.
    fn take(&mut self, count: u32) -> Option<u32> {
        if self.count < count {
            self.fill();
            if self.count < count {
                return None;
            }
        }
        let value = self.held as u32 & ((1 << count) - 1);
        self.skip(count);
        Some(value)
    }

    /// Goes on at the next whole byte.
    fn align(&mut self) {
        self.at -= self.count as usize / 8;
        self.held = 0;
        self.count = 0;
    }
}

const MAX_BITS: usize = 15;
/// Codes up to this length are looked up, which nearly all are that a stream has.
const SHORT: u32 = 10;

/// A Huffman code: how many symbols have each length, and the symbols in the order of their codes.
struct Code {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
    /// For what the next [`SHORT`] bits may be, the length of the code that they start with and, from the fifth bit on,
    /// where its symbol is. 0 if the code is longer or there is none.
    short: Vec<u16>,
}

/// Fills [`Code::short`].
fn look_up(counts: &[u16; MAX_BITS + 1]) -> Vec<u16> {
    let mut short = vec![0; 1 << SHORT];
    let (mut code, mut index) = (0u32, 0u16);
    for length in 1..=SHORT {
        for _ in 0..counts[length as usize] {
            // The bits of a code come from the highest one on.
            let mut at = (code.reverse_bits() >> (32 - length)) as usize;
            while let Some(entry) = short.get_mut(at) {
                *entry = index << 4 | length as u16;
                at += 1 << length;
            }
            code += 1;
            index += 1;
        }
        code *= 2;
    }
    short
}

impl Code {
    fn new(lengths: &[u8]) -> Option<Code> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut starts = [0u16; MAX_BITS + 2];
        let mut left = 1u32;
        for length in 1..=MAX_BITS {
            left = (left * 2).checked_sub(u32::from(counts[length]))?;
            starts[length + 1] = starts[length] + counts[length];
        }
        let mut symbols = vec![0; usize::from(starts[MAX_BITS + 1])];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                let start = &mut starts[usize::from(length)];
                symbols[usize::from(*start)] = symbol as u16;
                *start += 1;
            }
        }
        let short = look_up(&counts);
        Some(Code {
            counts,
            symbols,
            short,
        })
    }

    #[inline]
    fn read(&self, bits: &mut Bits<'_>) -> Option<usize> {
        if bits.count < MAX_BITS as u32 {
            bits.fill();
        }
        let next = bits.held as usize % (1 << SHORT);
        let entry = self.short.get(next).copied().unwrap_or(0);
        let length = u32::from(entry & 15);
        if length > 0 && length <= bits.count {
            bits.skip(length);
            let symbol = self.symbols.get(usize::from(entry >> 4))?;
            return Some(usize::from(*symbol));
        }
        self.read_long(bits)
    }

    #[inline(never)]
    fn read_long(&self, bits: &mut Bits<'_>) -> Option<usize> {
        // The first code of each length, and where its symbol is. No code here comes before that.
        let (mut code, mut first, mut index) = (0usize, 0usize, 0usize);
        for length in 1..=MAX_BITS {
            code += bits.take(1)? as usize;
            let count = usize::from(self.counts[length]);
            if code < first + count {
                let symbol = self.symbols.get(index + code - first)?;
                return Some(usize::from(*symbol));
            }
            index += count;
            first = (first + count) * 2;
            code *= 2;
        }
        None
    }
}

/// What a length or distance symbol starts at, and how many bits follow it.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// In what order the lengths of the code for the lengths come.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn dynamic(bits: &mut Bits<'_>) -> Option<(Code, Code)> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let count = bits.take(4)? as usize + 4;
    let mut lengths = [0u8; 19];
    for &at in &ORDER[..count] {
        lengths[at] = bits.take(3)? as u8;
    }
    let code = Code::new(&lengths)?;
    let mut lengths = Vec::new();
    while lengths.len() < literals + distances {
        let (value, times) = match code.read(bits)? {
            16 => (*lengths.last()?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        for _ in 0..times {
            lengths.push(value);
        }
    }
    if lengths.len() > literals + distances {
        return None;
    }
    Some((
        Code::new(&lengths[..literals])?,
        Code::new(&lengths[literals..])?,
    ))
}

fn fixed() -> Option<(Code, Code)> {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Some((Code::new(&lengths)?, Code::new(&[5; 30])?))
}

/// The bytes that a zlib stream stands for, or None if it is none or stands for more than `most`. Its checksum isn't
/// looked at: what is wrong is only a wrong picture.
pub(crate) fn inflate(bytes: &[u8], most: usize) -> Option<Vec<u8>> {
    let [method, flags, ..] = *bytes else {
        return None;
    };
    let header = u32::from(method) << 8 | u32::from(flags);
    if method & 0x0f != 8 || flags & 0x20 != 0 || !header.is_multiple_of(31) {
        return None;
    }
    let mut bits = Bits {
        bytes,
        at: 2,
        held: 0,
        count: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    // Once, as a stream may have a great many blocks that are nearly empty.
    let usual = fixed()?;
    loop {
        let last = bits.take(1)? == 1;
        let own;
        let (literals, distances) = match bits.take(2)? {
            0 => {
                bits.align();
                let [a, b, c, d, rest @ ..] = bytes.get(bits.at..)? else {
                    return None;
                };
                let len = usize::from(*a) | usize::from(*b) << 8;
                if *a != !*c || *b != !*d || out.len() + len > most {
                    return None;
                }
                out.extend_from_slice(rest.get(..len)?);
                bits.at += 4 + len;
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => &usual,
            2 => {
                own = dynamic(&mut bits)?;
                &own
            }
            _ => return None,
        };
        loop {
            let symbol = literals.read(&mut bits)?;
            if symbol == 256 {
                break;
            }
            if symbol < 256 {
                if out.len() == most {
                    return None;
                }
                out.push(symbol as u8);
                continue;
            }
            let &(start, extra) = LENGTHS.get(symbol - 257)?;
            let len = usize::from(start) + bits.take(u32::from(extra))? as usize;
            let symbol = distances.read(&mut bits)?;
            let distance = match symbol {
                0..=3 => symbol + 1,
                4..=29 => {
                    let extra = symbol / 2 - 1;
                    ((2 + symbol % 2) << extra) + 1 + bits.take(extra as u32)? as usize
                }
                _ => return None,
            };
            let from = out.len().checked_sub(distance)?;
            if out.len() + len > most {
                return None;
            }
            if len <= distance {
                out.extend_from_within(from..from + len);
            } else {
                for at in from..from + len {
                    out.push(out[at]);
                }
            }
        }
        if last {
            return Some(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_that_zlib_made() {
        // Stored, with the fixed code, and with one of its own: `zlib.compress(text, level)`.
        let stored = b"\x78\x01\x01\x05\x00\xfa\xff\x68\x65\x6c\x6c\x6f\x06\x2c\x02\x15";
        assert_eq!(inflate(stored, 5).as_deref(), Some(&b"hello"[..]));
        let fixed = b"\x78\x01\xcb\x48\xcd\xc9\xc9\x57\xc8\x40\x27\x01\x68\x03\x08\xb1";
        let hellos = inflate(fixed, 100);
        assert_eq!(hellos.as_deref(), Some(&b"hello hello hello hello"[..]));
        for (stream, len) in [(&stored[..], 4), (&fixed[..], 22)] {
            assert_eq!(inflate(stream, len), None, "more than {len}");
        }
    }

    /// A stored block starts at a whole byte, and what is held by then is beyond that.
    #[test]
    fn a_stored_block_after_another() {
        let stream = b"\x78\xda\x4a\x4c\x4a\x4e\x44\x42\x00\x00\x00\x00\xff\xff\xab\xa8\xac\x02\x00\x42\x06\x07\x2a";
        assert_eq!(
            inflate(stream, 18).as_deref(),
            Some(&b"abcabcabcabcabcxyz"[..])
        );
    }

    /// Codes of each length, those that are looked up and the others: one after the other they give their symbols.
    #[test]
    fn short_and_long_codes() {
        let mut lengths: Vec<u8> = (1..=MAX_BITS as u8).collect();
        lengths.push(MAX_BITS as u8);
        lengths.reverse();
        let code = Code::new(&lengths).expect("a code");
        // The code of the length n is n - 1 ones and a zero, but the last one is all ones.
        let mut ones = Vec::new();
        for (symbol, &len) in lengths.iter().enumerate() {
            let len = usize::from(len);
            ones.extend((1..=len).map(|at| at < len || symbol == 1));
        }
        let mut bytes = vec![0u8; ones.len().div_ceil(8)];
        for (at, one) in ones.iter().enumerate() {
            bytes[at / 8] |= u8::from(*one) << (at % 8);
        }
        let bits = || Bits {
            bytes: &bytes,
            at: 0,
            held: 0,
            count: 0,
        };
        let (mut one, mut other) = (bits(), bits());
        for symbol in 0..lengths.len() {
            assert_eq!(code.read(&mut one), Some(symbol));
            assert_eq!(code.read_long(&mut other), Some(symbol));
        }
    }

    #[test]
    fn what_is_cut_or_wrong() {
        let whole = b"\x78\x01\xcb\x48\xcd\xc9\xc9\x57\xc8\x40\x27\x01\x68\x03\x08\xb1";
        for len in 0..whole.len() - 5 {
            assert_eq!(inflate(&whole[..len], 100), None, "{len} bytes");
        }
        // Every byte after the header in turn made into each other one ends, whatever it gives.
        for at in 2..whole.len() {
            for byte in 0..=255 {
                let mut wrong = whole.to_vec();
                wrong[at] = byte;
                assert!(inflate(&wrong, 1000).is_none_or(|out| out.len() <= 1000));
            }
        }
    }
}
