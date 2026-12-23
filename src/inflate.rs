//! The compressed format of RFC 1950 and 1951, only to read it: programs may send pictures in it.

/// Reads a bit stream, lowest bit first.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
    held: u32,
    count: u32,
}

impl Bits<'_> {
    /// The next `count` bits, at most 16. None at the end.
    fn take(&mut self, count: u32) -> Option<u32> {
        while self.count < count {
            self.held |= u32::from(*self.bytes.get(self.at)?) << self.count;
            self.at += 1;
            self.count += 8;
        }
        let value = self.held & ((1 << count) - 1);
        self.held >>= count;
        self.count -= count;
        Some(value)
    }

    /// Goes on at the next whole byte.
    fn align(&mut self) {
        self.held = 0;
        self.count = 0;
    }
}

const MAX_BITS: usize = 15;

/// A Huffman code: how many symbols have each length, and the symbols in the order of their codes.
struct Code {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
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
        Some(Code { counts, symbols })
    }

    fn read(&self, bits: &mut Bits<'_>) -> Option<usize> {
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
    loop {
        let last = bits.take(1)? == 1;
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
            1 => fixed()?,
            2 => dynamic(&mut bits)?,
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
            for at in from..from + len {
                out.push(out[at]);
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
