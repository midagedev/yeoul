//! Lines as a program wrote them, from the rows that the terminal made of them: words, and searching.

use yeoul::{CellWidth, Term};

/// A row, as [`Term::row`] counts them, and a column.
pub type Place = (isize, usize);
/// From one cell to another, both included.
pub type Range = (Place, Place);

/// A line that takes more rows is looked at in parts, which overlap by as many.
const MOST_ROWS: isize = 256;

/// A character with the first and the last cell that it is in.
struct Letter {
    character: char,
    from: Place,
    to: Place,
}

/// The syllable that a jamo makes with what is before it. File names on a Mac are written that way.
fn compose(before: char, jamo: char) -> Option<char> {
    let (first, second) = (before as u32, jamo as u32);
    let syllable = match (first, second) {
        (0x1100..=0x1112, 0x1161..=0x1175) => {
            0xac00 + ((first - 0x1100) * 21 + second - 0x1161) * 28
        }
        (0xac00..=0xd7a3, 0x11a8..=0x11c2) if (first - 0xac00).is_multiple_of(28) => {
            first + second - 0x11a7
        }
        _ => return None,
    };
    char::from_u32(syllable)
}

fn push(letters: &mut Vec<Letter>, character: char, from: Place, to: Place) {
    if let Some(last) = letters.last_mut()
        && let Some(syllable) = compose(last.character, character)
    {
        last.character = syllable;
        last.to = to;
        return;
    }
    letters.push(Letter {
        character,
        from,
        to,
    });
}

/// Adds a character, or what it is in lower case.
fn push_folded(letters: &mut Vec<Letter>, character: char, fold: bool, from: Place, to: Place) {
    if !fold {
        push(letters, character, from, to);
    } else if character.is_ascii() {
        push(letters, character.to_ascii_lowercase(), from, to);
    } else {
        for small in character.to_lowercase() {
            push(letters, small, from, to);
        }
    }
}

/// Reads the line that a row belongs to, without the spaces at its end. Its first row and the one after its last are the
/// answer.
fn read(term: &Term, row: isize, fold: bool, letters: &mut Vec<Letter>) -> (isize, isize) {
    letters.clear();
    let mut first = row;
    while first > row - MOST_ROWS && term.row(first - 1).is_some_and(|row| row.is_wrapped()) {
        first -= 1;
    }
    let mut at = first;
    while let Some(row) = term.row(at) {
        let cols = term.cols() - usize::from(row.is_wide_pushed());
        for (col, cell) in row.cells().enumerate().take(cols) {
            if cell.width == CellWidth::Continuation {
                continue;
            }
            let last = col + usize::from(cell.width == CellWidth::Wide);
            push_folded(letters, cell.ch, fold, (at, col), (at, last));
            for mark in cell.marks() {
                push_folded(letters, mark, fold, (at, col), (at, last));
            }
        }
        at += 1;
        if !row.is_wrapped() || at - first >= 2 * MOST_ROWS {
            break;
        }
    }
    while letters.last().is_some_and(|last| last.character == ' ') {
        letters.pop();
    }
    (first, at)
}

/// Of the characters of a word there is one kind, and of all others each is its own.
fn kind(character: char) -> Option<char> {
    let within = character.is_alphanumeric() || "_-./~:@%+#=&?".contains(character);
    if within { None } else { Some(character) }
}

/// What a double click selects: a word as shells and paths have them, or several of the same sign. It can go on in the
/// next row. None if there is no such cell.
#[must_use]
pub fn word(term: &Term, at: Place) -> Option<Range> {
    if at.1 >= term.cols() {
        return None;
    }
    term.row(at.0)?;
    let mut letters = Vec::new();
    read(term, at.0, false, &mut letters);
    // What the marks of a cell are doesn't matter.
    letters.dedup_by_key(|letter| letter.from);
    let Some(here) = letters
        .iter()
        .position(|letter| letter.from <= at && at <= letter.to)
    else {
        return Some((at, at));
    };
    let own = kind(letters[here].character);
    let (mut from, mut to) = (here, here);
    while from > 0 && kind(letters[from - 1].character) == own {
        from -= 1;
    }
    while to + 1 < letters.len() && kind(letters[to + 1].character) == own {
        to += 1;
    }
    Some((letters[from].from, letters[to].to))
}

/// The rows of the line that a row belongs to, or as many of them as are looked at together. None if there is no such row.
#[must_use]
pub fn line(term: &Term, row: isize) -> Option<Range> {
    term.row(row)?;
    let (first, end) = read(term, row, false, &mut Vec::new());
    Some(((first, 0), (end - 1, term.cols() - 1)))
}

/// The first place from `from` on, or the last one before it.
fn search(term: &Term, wanted: &[Letter], fold: bool, from: Place, back: bool) -> Option<Range> {
    let mut letters = Vec::new();
    let mut row = from.0;
    while term.row(row).is_some() {
        let (first, end) = read(term, row, fold, &mut letters);
        let found = |at: &usize| {
            let start = letters[*at].from;
            (start < from) == back
                && letters[*at..]
                    .iter()
                    .zip(wanted)
                    .all(|(letter, wanted)| letter.character == wanted.character)
        };
        let mut places = 0..(letters.len() + 1).saturating_sub(wanted.len());
        let at = if back {
            places.rfind(found)
        } else {
            places.find(found)
        };
        if let Some(at) = at {
            return Some((letters[at].from, letters[at + wanted.len() - 1].to));
        }
        row = if back { first - 1 } else { end };
    }
    None
}

/// Looks for a text: `back` in the direction of older rows, and on from the other end after the last one. `now` is what is
/// selected. If that is one of the places, the next one is wanted, and else the one that is nearest. Without it the search
/// starts at an end. Upper and lower case are the same if `fold`. A place can go over the end of a row, but not of a line.
#[must_use]
pub fn find(term: &Term, text: &str, fold: bool, back: bool, now: Option<Range>) -> Option<Range> {
    let mut wanted = Vec::new();
    for character in text.chars() {
        push_folded(&mut wanted, character, fold, (0, 0), (0, 0));
    }
    if wanted.is_empty() {
        return None;
    }
    let top = (-(term.grid().history_len() as isize), 0);
    let end = (term.rows() as isize - 1, usize::MAX);
    let start = if back { end } else { top };
    let Some(now) = now else {
        return search(term, &wanted, fold, start, back);
    };
    // What isn't there any more counts as the nearest that is.
    let here = now.0.clamp(top, end);
    let next = (here.0, here.1.saturating_add(1));
    let (near, past) = if back { (next, here) } else { (here, next) };
    let mut found = search(term, &wanted, fold, near, back);
    if found == Some(now) {
        found = search(term, &wanted, fold, past, back);
    }
    found.or_else(|| search(term, &wanted, fold, start, back))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(cols: usize, rows: usize, text: &str) -> Term {
        let mut term = Term::new(cols, rows, 1000);
        term.feed(text.as_bytes());
        term
    }

    #[test]
    fn words() {
        let term = term(
            20,
            5,
            "see src/term.rs:12, ok\r\na == b 한글 e\u{301}a! \u{1100}\u{1161}x",
        );
        // It goes on in the next row: `ok` is there.
        assert_eq!(word(&term, (0, 6)), Some(((0, 4), (0, 17))));
        assert_eq!(word(&term, (0, 0)), Some(((0, 0), (0, 2))));
        assert_eq!(word(&term, (0, 18)), Some(((0, 18), (0, 18))));
        assert_eq!(word(&term, (1, 0)), Some(((1, 0), (1, 1))));
        assert_eq!(word(&term, (2, 3)), Some(((2, 2), (2, 3))));
        // Either half of a wide character is all of it, and marks belong to their letter.
        for col in 7..=10 {
            assert_eq!(word(&term, (2, col)), Some(((2, 7), (2, 10))));
        }
        assert_eq!(word(&term, (2, 13)), Some(((2, 12), (2, 13))));
        assert_eq!(word(&term, (2, 14)), Some(((2, 14), (2, 14))));
        // Behind the text, and outside.
        assert_eq!(word(&term, (3, 5)), Some(((3, 5), (3, 5))));
        assert_eq!(word(&term, (0, 20)), None);
        assert_eq!(word(&term, (5, 0)), None);
        assert_eq!(word(&term, (-1, 0)), None);
    }

    #[test]
    fn a_word_over_the_end_of_a_row() {
        let term = term(5, 4, "ab cdefgh ij");
        assert_eq!(word(&term, (0, 4)), Some(((0, 3), (1, 3))));
        assert_eq!(word(&term, (1, 0)), Some(((0, 3), (1, 3))));
        assert_eq!(line(&term, 1), Some(((0, 0), (2, 4))));
        assert_eq!(line(&term, 3), Some(((3, 0), (3, 4))));
        assert_eq!((line(&term, 4), line(&term, -1)), (None, None));
        // The column that a wide character left empty isn't between them.
        let term = self::term(5, 4, "가나다");
        assert_eq!(word(&term, (0, 0)), Some(((0, 0), (1, 1))));
    }

    #[test]
    fn finding() {
        let term = term(10, 2, "one two\r\nTwo\r\nthree\r\ntwo");
        let find = |text, back, now| find(&term, text, true, back, now);
        let places = [((-2, 4), (-2, 6)), ((-1, 0), (-1, 2)), ((1, 0), (1, 2))];
        assert_eq!(find("two", true, None), Some(places[2]));
        assert_eq!(find("TWO", false, None), Some(places[0]));
        for at in 0..3 {
            assert_eq!(
                find("two", false, Some(places[at])),
                Some(places[(at + 1) % 3])
            );
            assert_eq!(
                find("two", true, Some(places[(at + 1) % 3])),
                Some(places[at])
            );
        }
        // More is typed: the place stays if it still is one.
        assert_eq!(find("two", true, Some(((1, 0), (1, 1)))), Some(places[2]));
        assert_eq!(find("two", false, Some(((1, 0), (1, 1)))), Some(places[2]));
        // The only one is found again.
        let three = Some(((0, 0), (0, 4)));
        assert_eq!(find("three", true, three), three);
        assert_eq!(find("three", false, three), three);
        for none in ["", "four", "two\nthree", "onetwo"] {
            assert_eq!(find(none, true, None), None);
        }
        // Selected in rows that are gone, or never were.
        assert_eq!(
            find("two", false, Some(((-99, 0), (-99, 1)))),
            Some(places[0])
        );
        assert_eq!(find("two", true, Some(((99, 0), (99, 1)))), Some(places[2]));
        assert_eq!(self::find(&term, "Two", false, true, None), Some(places[1]));
    }

    #[test]
    fn finding_what_is_written_in_another_way() {
        // 한글 as jamo, as a Mac lists it, over the end of a row.
        let term = term(
            5,
            4,
            "abc \u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}.txt É",
        );
        assert_eq!(
            find(&term, "한글.", true, true, None),
            Some(((1, 0), (1, 4)))
        );
        let jamo = "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}";
        assert_eq!(find(&term, jamo, true, true, None), Some(((1, 0), (1, 3))));
        assert_eq!(find(&term, "하", true, true, None), None);
        assert_eq!(find(&term, "é", true, true, None), Some(((2, 4), (2, 4))));
        assert_eq!(
            find(&term, "글.txt", true, true, None),
            Some(((1, 2), (2, 2)))
        );
    }

    /// What a plain search in the text says, for lines longer than what is looked at together.
    #[test]
    fn a_very_long_line() {
        let mut text = "x".repeat(7 * 1500);
        for at in [5, 1790, 1795, 3580, 5370, 9000] {
            text.replace_range(at..at + 4, "abcd");
        }
        let term = term(7, 3, &text);
        let top = term.grid().history_len();
        assert_eq!(top, 1000);
        let kept: Vec<usize> = text
            .match_indices("abcd")
            .map(|(at, _)| at)
            .filter(|&at| at / 7 >= 497)
            .collect();
        assert_eq!(kept, [3580, 5370, 9000]);
        for back in [false, true] {
            let mut now = None;
            let mut seen = Vec::new();
            for _ in &kept {
                now = find(&term, "abcd", true, back, now);
                let (from, _) = now.unwrap();
                seen.push((from.0 + 1497) as usize * 7 + from.1);
            }
            seen.sort_unstable();
            assert_eq!(seen, kept);
        }
    }
}
