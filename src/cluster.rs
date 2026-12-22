//! Which characters share a cell under mode 2027: the extended grapheme clusters of Unicode Standard Annex #29.

use crate::break_table::{BREAKS, TEXT_EMOJI};
use crate::width::{char_width, contains};

/// What the rules know a character as: a value of the property Grapheme_Cluster_Break, or a part of one that has a rule
/// of its own.
pub(crate) type Class = u8;

/// Also a control. A line or soft hyphen that doesn't join is one, but no C0 or C1 control gets here.
const CONTROL: Class = 1;
/// The three kinds of Extend, by their Indic_Conjunct_Break. These have none, Extend and Linker.
const EXTEND: Class = 2;
const CONJUNCT_EXTEND: Class = 3;
const LINKER: Class = 4;
const ZWJ: Class = 5;
const REGIONAL: Class = 6;
const PREPEND: Class = 7;
const SPACING: Class = 8;
const L: Class = 9;
const V: Class = 10;
const T: Class = 11;
const LV: Class = 12;
const LVT: Class = 13;
const PICTOGRAPH: Class = 14;
const CONSONANT: Class = 15;
/// A linker that is no Extend.
const LINKING_LETTER: Class = 16;
/// Every other character.
const OTHER: Class = 0;

const VS16: char = '\u{fe0f}';

pub(crate) fn class(ch: char) -> Class {
    let point = ch as u32;
    if point < 0xa0 {
        return OTHER;
    }
    // Hangul syllables, and ideographs, which are none of these.
    if matches!(point, 0xac00..0xd7a4) {
        return if (point - 0xac00).is_multiple_of(28) {
            LV
        } else {
            LVT
        };
    }
    if matches!(point, 0x3400..0xa000) {
        return OTHER;
    }
    let next = BREAKS.partition_point(|&entry| entry >> 5 <= point);
    if next == 0 {
        OTHER
    } else {
        (BREAKS[next - 1] & 0x1f) as Class
    }
}

/// Whether a character starts a cluster after every one for which this holds too.
pub(crate) fn is_apart(class: Class) -> bool {
    matches!(class, OTHER | LV | LVT | PICTOGRAPH | CONSONANT)
}

pub(crate) fn is_regional(ch: char) -> bool {
    matches!(ch, '\u{1f1e6}'..='\u{1f1ff}')
}

/// The cluster that the next character may join: what the rules have to know about its characters so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cluster {
    last: char,
    class: Class,
    /// The last character is the first regional indicator of a pair.
    half_flag: bool,
    /// The end is a pictograph with any number of Extend and then possibly a joiner.
    pictograph: bool,
    /// The end is a linker with any number of those that let a conjunct go on.
    linked: bool,
    /// Whether it is on the screen. It isn't if it is wide and there was no room.
    pub(crate) drawn: bool,
}

impl Cluster {
    /// A cluster that starts with `ch`, or `None` if nothing can join that. A character without a column that starts one
    /// is stacked on the cell before, which nothing joins either.
    pub(crate) fn new(ch: char, drawn: bool) -> Option<Cluster> {
        let class = class(ch);
        if class == CONTROL || char_width(ch) == 0 {
            return None;
        }
        Some(Cluster::start(ch, class, drawn))
    }

    fn start(ch: char, class: Class, drawn: bool) -> Cluster {
        Cluster {
            last: ch,
            class,
            half_flag: class == REGIONAL,
            pictograph: class == PICTOGRAPH,
            linked: matches!(class, LINKER | LINKING_LETTER),
            drawn,
        }
    }

    /// Whether there is no break before a character of the class `next`.
    pub(crate) fn takes(&self, next: Class) -> bool {
        match (self.class, next) {
            // GB4 and GB5. Nothing is after a control, see `new`.
            (_, CONTROL) => false,
            // GB6 to GB8.
            (L, L | V | LV | LVT) | (V | LV, V | T) | (T | LVT, T) => true,
            // GB9, GB9a and GB9b.
            (_, EXTEND | CONJUNCT_EXTEND | LINKER | ZWJ | SPACING) | (PREPEND, _) => true,
            // GB9c.
            (_, CONSONANT) => self.linked,
            // GB11.
            (ZWJ, PICTOGRAPH) => self.pictograph,
            // GB12 and GB13.
            (REGIONAL, REGIONAL) => self.half_flag,
            _ => false,
        }
    }

    /// Whether the cell has to be two columns wide once it has `ch` too.
    pub(crate) fn widens(&self, ch: char, class: Class) -> bool {
        if ch == VS16 {
            return contains(&TEXT_EMOJI, self.last as u32);
        }
        char_width(ch) == 2 || class == PICTOGRAPH
    }

    /// The cluster with one more character.
    pub(crate) fn with(self, ch: char, class: Class) -> Cluster {
        let start = Cluster::start(ch, class, self.drawn);
        Cluster {
            half_flag: start.half_flag && !(self.class == REGIONAL && self.half_flag),
            pictograph: start.pictograph
                || self.pictograph
                    && self.class != ZWJ
                    && matches!(class, EXTEND | CONJUNCT_EXTEND | LINKER | ZWJ),
            linked: start.linked || self.linked && matches!(class, CONJUNCT_EXTEND | ZWJ),
            ..start
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unicode's own test file, without its comments.
    #[test]
    fn the_test_of_unicode() {
        let mut breaks = 0;
        for line in include_str!("../tests/grapheme_breaks.txt").lines() {
            if line.starts_with('#') {
                continue;
            }
            let mut cluster: Option<Cluster> = None;
            let mut expected = None;
            for word in line.split_whitespace() {
                if word == "÷" || word == "×" {
                    expected = Some(word == "×");
                    continue;
                }
                let ch = char::from_u32(u32::from_str_radix(word, 16).unwrap()).unwrap();
                // The parser takes these, so what is before and after them doesn't meet.
                let class = if ch.is_control() { CONTROL } else { class(ch) };
                let joined = cluster.is_some_and(|cluster| cluster.takes(class));
                if !(ch == '\n' && expected == Some(true)) {
                    assert_eq!(Some(joined), expected, "{line}: {word}");
                }
                breaks += 1;
                cluster = match cluster {
                    Some(cluster) if joined => Some(cluster.with(ch, class)),
                    _ if class == CONTROL => None,
                    _ => Some(Cluster::start(ch, class, true)),
                };
            }
        }
        assert!(breaks > 1500, "{breaks}");
    }

    #[test]
    fn the_tables() {
        for pair in BREAKS.windows(2) {
            assert!(pair[0] >> 5 < pair[1] >> 5);
        }
        for ch in ('\u{3400}'..'\u{a000}').chain('\u{ac00}'..'\u{d7a4}') {
            assert!(
                !BREAKS
                    .iter()
                    .any(|entry| entry >> 5 == ch as u32 && entry & 31 != 0)
            );
        }
        for ch in '\u{a0}'..=char::MAX {
            assert_eq!(is_regional(ch), class(ch) == REGIONAL, "{ch:?}");
            if contains(&TEXT_EMOJI, ch as u32) {
                assert_eq!(char_width(ch), 1, "{ch:?}");
            }
        }
        // No character that is apart joins another one that is.
        for a in 0..=LINKING_LETTER {
            for b in 0..=LINKING_LETTER {
                if is_apart(a) && is_apart(b) {
                    assert!(!Cluster::start('x', a, true).takes(b), "{a} {b}");
                }
            }
        }
    }
}
