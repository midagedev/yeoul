//! Pictures that are made of characters: kitty's Unicode placeholders. Each cell has U+10EEEE, with the picture's number
//! as its colour, and marks that say which part of the picture it shows.

use crate::cell::{Cell, Color};

pub(crate) const PLACEHOLDER: char = '\u{10eeee}';

/// The marks that stand for numbers, from 0 on: the ranges of kitty's `rowcolumn-diacritics.txt`.
const NUMBERS: [(u32, u32); 114] = [
    (0x0305, 0x0305),
    (0x030d, 0x030d),
    (0x030e, 0x030e),
    (0x0310, 0x0310),
    (0x0312, 0x0312),
    (0x033d, 0x033d),
    (0x033e, 0x033e),
    (0x033f, 0x033f),
    (0x0346, 0x0346),
    (0x034a, 0x034a),
    (0x034b, 0x034b),
    (0x034c, 0x034c),
    (0x0350, 0x0350),
    (0x0351, 0x0351),
    (0x0352, 0x0352),
    (0x0357, 0x0357),
    (0x035b, 0x035b),
    (0x0363, 0x036f),
    (0x0483, 0x0487),
    (0x0592, 0x0595),
    (0x0597, 0x0599),
    (0x059c, 0x05a1),
    (0x05a8, 0x05a8),
    (0x05a9, 0x05a9),
    (0x05ab, 0x05ab),
    (0x05ac, 0x05ac),
    (0x05af, 0x05af),
    (0x05c4, 0x05c4),
    (0x0610, 0x0617),
    (0x0657, 0x065b),
    (0x065d, 0x065d),
    (0x065e, 0x065e),
    (0x06d6, 0x06dc),
    (0x06df, 0x06e2),
    (0x06e4, 0x06e4),
    (0x06e7, 0x06e7),
    (0x06e8, 0x06e8),
    (0x06eb, 0x06eb),
    (0x06ec, 0x06ec),
    (0x0730, 0x0730),
    (0x0732, 0x0732),
    (0x0733, 0x0733),
    (0x0735, 0x0735),
    (0x0736, 0x0736),
    (0x073a, 0x073a),
    (0x073d, 0x073d),
    (0x073f, 0x0741),
    (0x0743, 0x0743),
    (0x0745, 0x0745),
    (0x0747, 0x0747),
    (0x0749, 0x0749),
    (0x074a, 0x074a),
    (0x07eb, 0x07f1),
    (0x07f3, 0x07f3),
    (0x0816, 0x0819),
    (0x081b, 0x0823),
    (0x0825, 0x0827),
    (0x0829, 0x082d),
    (0x0951, 0x0951),
    (0x0953, 0x0953),
    (0x0954, 0x0954),
    (0x0f82, 0x0f82),
    (0x0f83, 0x0f83),
    (0x0f86, 0x0f86),
    (0x0f87, 0x0f87),
    (0x135d, 0x135f),
    (0x17dd, 0x17dd),
    (0x193a, 0x193a),
    (0x1a17, 0x1a17),
    (0x1a75, 0x1a7c),
    (0x1b6b, 0x1b6b),
    (0x1b6d, 0x1b73),
    (0x1cd0, 0x1cd2),
    (0x1cda, 0x1cda),
    (0x1cdb, 0x1cdb),
    (0x1ce0, 0x1ce0),
    (0x1dc0, 0x1dc0),
    (0x1dc1, 0x1dc1),
    (0x1dc3, 0x1dc9),
    (0x1dcb, 0x1dcb),
    (0x1dcc, 0x1dcc),
    (0x1dd1, 0x1de6),
    (0x1dfe, 0x1dfe),
    (0x20d0, 0x20d0),
    (0x20d1, 0x20d1),
    (0x20d4, 0x20d7),
    (0x20db, 0x20db),
    (0x20dc, 0x20dc),
    (0x20e1, 0x20e1),
    (0x20e7, 0x20e7),
    (0x20e9, 0x20e9),
    (0x20f0, 0x20f0),
    (0x2cef, 0x2cf1),
    (0x2de0, 0x2dff),
    (0xa66f, 0xa66f),
    (0xa67c, 0xa67c),
    (0xa67d, 0xa67d),
    (0xa6f0, 0xa6f0),
    (0xa6f1, 0xa6f1),
    (0xa8e0, 0xa8f1),
    (0xaab0, 0xaab0),
    (0xaab2, 0xaab2),
    (0xaab3, 0xaab3),
    (0xaab7, 0xaab7),
    (0xaab8, 0xaab8),
    (0xaabe, 0xaabe),
    (0xaabf, 0xaabf),
    (0xaac1, 0xaac1),
    (0xfe20, 0xfe26),
    (0x10a0f, 0x10a0f),
    (0x10a38, 0x10a38),
    (0x1d185, 0x1d189),
    (0x1d1aa, 0x1d1ad),
    (0x1d242, 0x1d244),
];

fn number(mark: char) -> Option<usize> {
    let mark = u32::from(mark);
    let mut before = 0usize;
    for (first, last) in NUMBERS {
        if mark < first {
            return None;
        }
        if mark <= last {
            return Some(before.saturating_add((mark - first) as usize));
        }
        before = (last.saturating_sub(first) as usize + 1).saturating_add(before);
    }
    None
}

/// The number that a colour stands for.
fn color(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::Indexed(index) => u32::from(index),
        Color::Rgb(r, g, b) => u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b),
    }
}

/// Which part of which picture a cell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tile {
    pub(crate) image: u32,
    /// 0 for any.
    pub(crate) placement: u32,
    pub(crate) row: usize,
    pub(crate) col: usize,
}

impl Tile {
    /// `left` is what the cell before it shows. What the marks leave out goes on from there.
    pub(crate) fn of(cell: &Cell<'_>, left: Option<Tile>) -> Option<Tile> {
        if cell.ch != PLACEHOLDER {
            return None;
        }
        let pen = cell.pen();
        let (low, placement) = (color(pen.fg), color(pen.underline));
        let mut marks = cell.marks().map(number);
        let (row, col, high) = (
            marks.next().flatten(),
            marks.next().flatten(),
            marks.next().flatten(),
        );
        let left = left.filter(|left| {
            left.image & 0xff_ffff == low
                && left.placement == placement
                && row.is_none_or(|row| row == left.row)
                && col.is_none_or(|col| col == left.col.saturating_add(1))
                && high.is_none_or(|high| high as u32 == left.image >> 24)
        });
        let high = high.map(|high| (high as u32 & 0xff) << 24);
        Some(Tile {
            image: low
                | high
                    .or(left.map(|left| left.image & 0xff00_0000))
                    .unwrap_or(0),
            placement,
            row: row.or(left.map(|left| left.row)).unwrap_or(0),
            col: col
                .or(left.map(|left| left.col.saturating_add(1)))
                .unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_numbers() {
        assert_eq!(number('\u{305}'), Some(0));
        assert_eq!(number('\u{30d}'), Some(1));
        assert_eq!(number('\u{363}'), Some(17));
        assert_eq!(number('\u{1d244}'), Some(296));
        assert_eq!(number('\u{301}'), None);
        assert_eq!(number('a'), None);
    }
}
