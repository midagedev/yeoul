//! What has to hold for the library alone when the size changes, and for the output that comes after.
//!
//! The comparison with the other library ends at a resize where the two place the rows differently. These checks know
//! what a line is but not where its rows have to be, so they go on.

use differential::LARGE;
use differential::program::{self, Kinds, Op, Random};
use differential::snapshot::{CellShot, RowShot, Snapshot};
use rattle_vt::{CellWidth, Cursor, Term};

const PROGRAMS: u64 = 6_000;
const SESSIONS: u64 = 6_000;

/// How many cells of a row belong to its line. What is empty at the end counts too.
fn text_len(row: &RowShot) -> usize {
    row.cells.len() - usize::from(row.pushed_wide)
}

/// The lines, each without what is empty at its end. Empty ones at the end are there too.
fn lines_of(rows: &[RowShot]) -> Vec<Vec<CellShot>> {
    let mut lines = vec![Vec::new()];
    for row in rows {
        let line = lines.last_mut().expect("a line");
        line.extend_from_slice(&row.cells[..text_len(row)]);
        if !row.wrapped {
            lines.push(Vec::new());
        }
    }
    for line in &mut lines {
        while line.last().is_some_and(CellShot::is_unused) {
            line.pop();
        }
    }
    lines
}

fn without_empty_end(mut lines: Vec<Vec<CellShot>>) -> Vec<Vec<CellShot>> {
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// Where a cursor is in the text: its line, and its distance from the line's start.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    line: usize,
    offset: usize,
}

impl Place {
    fn of(rows: &[RowShot], history: usize, cursor: &Cursor) -> Place {
        let at = history + cursor.row;
        let mut place = Place { line: 0, offset: 0 };
        for row in &rows[..at] {
            if row.wrapped {
                place.offset += text_len(row);
            } else {
                place.line += 1;
                place.offset = 0;
            }
        }
        let col = cursor.col + usize::from(cursor.pending_wrap);
        place.offset += if rows[at].wrapped {
            col.min(text_len(&rows[at]))
        } else {
            col
        };
        place
    }

    /// The row that has this place, if there still is one.
    fn row(self, rows: &[RowShot]) -> Option<usize> {
        let (mut line, mut start) = (0, 0);
        for (index, row) in rows.iter().enumerate() {
            if !row.wrapped {
                if line == self.line {
                    return Some(index);
                }
                line += 1;
                start = 0;
            } else {
                start += text_len(row);
                if line == self.line && self.offset < start {
                    return Some(index);
                }
            }
        }
        None
    }
}

/// `was` is the cursor's place among the rows that the resize kept, in a line with `len` cells of text.
fn check_cursor(was: Place, len: usize, now: &Snapshot, cursor: &Cursor) {
    match was.row(&now.rows) {
        // An empty row at the bottom that made room. Only the saved cursor can be below the other one.
        None => return assert!(len == 0 && cursor.row + 1 == now.rows.len() - now.history),
        // Its character has left the screen at the top.
        Some(row) if row < now.history => return assert_eq!(cursor.row, 0),
        Some(_) => {}
    }
    let is = Place::of(&now.rows, now.history, cursor);
    if was.offset <= len {
        assert_eq!(is, was, "{}", now.picture());
    } else if is != was {
        // There is no character to stay on after the end of the text, only the end of the row.
        assert_eq!(is.line, was.line);
        assert!((len..was.offset).contains(&is.offset));
        assert_eq!(cursor.col + 1, now.rows[0].cells.len());
    }
}

/// What a resize does to the main screen.
fn check_main(old: &Term, now: &Term, scrollback: usize) {
    let (before, after) = (Snapshot::of_main(old), Snapshot::of_main(now));
    let (old_grid, grid) = (old.main_grid(), now.main_grid());
    // With fewer rows, those at the bottom go, but none down to the cursor.
    let kept = before.history + now.rows().max(old_grid.cursor().row + 1);
    let kept = &before.rows[..kept.min(before.rows.len())];
    let had = lines_of(kept);
    let expected = without_empty_end(had.clone());
    let lines = without_empty_end(lines_of(&after.rows));
    if lines != expected {
        // The oldest rows went, some of them before the lines were wrapped anew. What is left is the end of the text.
        let pictures = || format!("{}became\n{}", before.picture(), after.picture());
        let full = after.history == scrollback || kept.len() > scrollback + now.rows();
        assert!(full, "text went away: {}", pictures());
        if let Some((first, rest)) = lines.split_first() {
            let (gone, left) = expected.split_at(expected.len() - rest.len());
            assert_eq!(left, rest);
            assert!(gone.last().expect("a line").ends_with(first));
        }
    }
    let up = (old_grid.cursor().row + 1).saturating_sub(now.rows());
    for (mut old_cursor, cursor) in [
        (*old_grid.cursor(), grid.cursor()),
        (*old_grid.saved_cursor(), grid.saved_cursor()),
    ] {
        assert!(cursor.row < now.rows() && cursor.col < now.cols());
        assert!(!cursor.pending_wrap || cursor.col + 1 == now.cols());
        // Without lines that went, also empty ones, the lines have the same numbers as before. DECSC may have been long
        // ago: then its row is one of those that went.
        if scrollback == LARGE && before.history + old_cursor.row < kept.len() {
            // What fewer rows push off the screen at the top, they push the saved cursor off too.
            old_cursor.row = old_cursor.row.max(up);
            let was = Place::of(kept, before.history, &old_cursor);
            check_cursor(was, had[was.line].len(), &after, cursor);
        }
    }
    if old.cols() != now.cols() {
        for pair in after.rows.windows(2) {
            let next = pair[1].cells[0].width;
            assert!(!pair[0].pushed_wide || next == CellWidth::Wide);
        }
        // Nothing is in the scrollback while an empty row below the cursor could make room.
        let last = after.rows.last().expect("a row");
        let empty = !last.wrapped && last.cells.iter().all(CellShot::is_unused);
        assert!(after.history == 0 || !empty || grid.cursor().row + 1 == now.rows());
    }
}

/// The rows of the alternate screen are only cut or filled up.
fn check_alt(old: &Term, now: &Term) {
    let up = (old.alt_grid().cursor().row + 1).saturating_sub(now.rows());
    let (old, now) = (Snapshot::of_alt(old), Snapshot::of_alt(now));
    let cols = old.rows[0].cells.len().min(now.rows[0].cells.len());
    for (row, shot) in now.rows.iter().enumerate() {
        for (col, cell) in shot.cells.iter().enumerate() {
            let was = old.rows.get(row + up).map(|row| &row.cells);
            let Some(was) = was.filter(|_| col < cols) else {
                assert!(cell.is_unused());
                continue;
            };
            // Half of a wide character doesn't stay.
            let cut = col + 1 == cols && was.len() > cols && was[col].width == CellWidth::Wide;
            assert_eq!(cell.pen, was[col].pen);
            assert!(*cell == was[col] || (cut && cell.ch == ' '));
        }
    }
}

/// Whether the next character replaces one that isn't at an end of its row, and nothing else changes.
fn replaces(term: &Term) -> bool {
    let (cursor, modes) = (term.cursor(), term.modes());
    let row = term.row(cursor.row as isize).expect("a row");
    let cells: Vec<_> = row.cells().collect();
    !modes.alt_screen
        && !modes.insert
        && cursor.col + 1 < cells.len()
        && cells[cursor.col].ch != ' '
}

/// It makes no difference whether a character is replaced before the resize or after it. True if this applies here.
fn check_replacing(old: &Term, now: &Term) -> bool {
    let (before, after) = (Snapshot::of_main(old), Snapshot::of_main(now));
    let place = |shot: &Snapshot, term: &Term| Place::of(&shot.rows, shot.history, term.cursor());
    if !replaces(old) || !replaces(now) || place(&before, old) != place(&after, now) {
        return false;
    }
    let (mut first, mut second) = (old.clone(), now.clone());
    first.feed(b"X");
    first.resize(now.cols(), now.rows());
    second.feed(b"X");
    assert_eq!(
        Snapshot::of_main(&first).lines(),
        Snapshot::of_main(&second).lines()
    );
    true
}

/// Nothing that was on the screen can hide from being erased.
fn check_erasing(now: &Term) {
    let mut term = now.clone();
    term.feed(b"\x1b[m\x1b[2J");
    for row in 0..term.rows() {
        let row = term.row(row as isize).expect("a row");
        assert!(row.cells().all(|cell| cell.is_blank()));
    }
}

#[test]
fn text_and_cursors_stay() {
    let (mut resizes, mut wholes, mut replaced) = (0, 0, 0);
    for seed in 1..=PROGRAMS {
        let program = program::random(seed, Kinds::ALL, 60);
        let mut term = Term::new(program.cols, program.rows, program.scrollback);
        for op in &program.ops {
            let Op::Resize(cols, rows) = *op else {
                term.feed(&op.bytes());
                continue;
            };
            let old = term.clone();
            term.resize(cols, rows);
            check_main(&old, &term, program.scrollback);
            check_alt(&old, &term);
            check_erasing(&term);
            resizes += 1;
            if program.scrollback == LARGE {
                wholes += 1;
                replaced += u32::from(check_replacing(&old, &term));
            }
        }
    }
    println!(
        "{resizes} resizes, {wholes} with room for all text, {replaced} with a character replaced"
    );
    assert!(wholes > resizes / 4 && replaced > resizes / 50);
}

/// What a line has in each column, as a program that never heard of rows would keep it. The second half of a wide
/// character is an empty string.
#[derive(Clone, Debug, Default)]
struct Line {
    cells: Vec<String>,
    /// Where the next character goes.
    at: usize,
}

impl Line {
    fn blank(&mut self, at: usize) {
        if self.cells.get(at).is_some_and(String::is_empty) {
            self.cells[at - 1] = " ".into();
        }
        if self.cells.get(at + 1).is_some_and(String::is_empty) {
            self.cells[at + 1] = " ".into();
        }
    }

    /// Adds to the end, or replaces a character of one column.
    fn print(&mut self, ch: char) {
        if self.at < self.cells.len() {
            self.blank(self.at);
            self.cells[self.at] = ch.into();
            self.at += 1;
            return;
        }
        match rattle_vt::char_width(ch) {
            0 => {
                let base = self.cells.iter().rposition(|cell| !cell.is_empty());
                self.cells[base.expect("a character")].push(ch);
            }
            width => {
                self.cells.push(ch.into());
                self.cells.extend((1..width).map(|_| String::new()));
            }
        }
        self.at = self.cells.len();
    }

    fn text(&self) -> String {
        self.cells.concat().trim_end_matches(' ').to_owned()
    }
}

fn texts(term: &Term) -> Vec<String> {
    let one = |line: &Vec<CellShot>| {
        let whole = line
            .iter()
            .filter(|cell| cell.width != CellWidth::Continuation);
        whole
            .map(|cell| format!("{}{}", cell.ch, cell.marks))
            .collect()
    };
    let mut lines: Vec<String> = lines_of(&Snapshot::of_main(term).rows)
        .iter()
        .map(one)
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Output as a shell has it, with resizes at any point: lines get longer, and the last one is edited. The terminal has
/// to show what a model shows that knows nothing of rows, and its cursor has to be where the model's is.
#[test]
fn output_goes_on_after_a_resize() {
    const TEXT: [&str; 12] = [
        "a",
        "b",
        "c",
        " d",
        "e  f",
        "word ",
        "漢",
        "字",
        "한글",
        "é",
        "e\u{301}",
        "😀\u{fe0f}",
    ];
    let (mut resizes, mut moved) = (0, 0);
    for seed in 1..=SESSIONS {
        let mut random = Random::new(seed);
        let mut term = Term::new(2 + random.below(20), 1 + random.below(8), LARGE);
        let mut lines = vec![Line::default()];
        for _ in 0..random.below(60) {
            let last = lines.len() - 1;
            let line = &mut lines[last];
            match random.below(10) {
                0 | 1 => {
                    let (cols, mut rows) = (2 + random.below(20), 1 + random.below(8));
                    if line.at < line.cells.len() {
                        // Fewer rows would cut off what is below the cursor.
                        rows = rows.max(term.rows());
                    }
                    term.resize(cols, rows);
                    resizes += 1;
                    let shot = Snapshot::of_main(&term);
                    let was = Place {
                        line: last,
                        offset: line.at,
                    };
                    let at = Place::of(&shot.rows, shot.history, term.cursor()).offset;
                    let row = was.row(&shot.rows).expect("the cursor's line");
                    let mut after = line.cells[at.min(line.at)..].iter();
                    if at != line.at && row < shot.history {
                        // Its character has left the screen at the top, and the cursor can't follow.
                        assert_eq!(term.cursor().row, 0);
                        line.cells.resize(line.cells.len().max(at), " ".into());
                        line.at = at;
                        moved += 1;
                    } else if at < line.at && after.all(|cell| cell == " ") {
                        // Spaces at the end aren't text, so a cursor after them can come closer to it.
                        line.cells.truncate(at);
                        line.at = at;
                        moved += 1;
                    }
                }
                2 => {
                    // A program goes to the end of its text before it starts a line.
                    let end = Place {
                        line: last,
                        offset: line.cells.len(),
                    };
                    let shot = Snapshot::of_main(&term);
                    let row = end.row(&shot.rows).expect("the end") - shot.history;
                    term.feed(format!("\x1b[{}H\r\n", row + 1).as_bytes());
                    lines.push(Line::default());
                }
                3 if !term.cursor().pending_wrap && term.cursor().col > 0 => {
                    let back = 1 + random.below(term.cursor().col);
                    term.feed(&b"\x08".repeat(back));
                    line.at -= back;
                }
                _ if line.at < line.cells.len() => {
                    // In the last column it would cut the line until one more character is there.
                    if term.cursor().col + 1 < term.cols() {
                        term.feed(b"y");
                        line.print('y');
                    }
                }
                _ => {
                    for _ in 0..random.below(12) {
                        let text = random.pick(&TEXT);
                        term.feed(text.as_bytes());
                        text.chars().for_each(|ch| line.print(ch));
                    }
                }
            }
            let shot = Snapshot::of_main(&term);
            let mut expected: Vec<String> = lines.iter().map(Line::text).collect();
            while expected.last().is_some_and(String::is_empty) {
                expected.pop();
            }
            assert_eq!(texts(&term), expected, "seed {seed}\n{}", shot.picture());
            let place = Place {
                line: lines.len() - 1,
                offset: lines[lines.len() - 1].at,
            };
            let found = Place::of(&shot.rows, shot.history, term.cursor());
            assert_eq!(found, place, "seed {seed}\n{}", shot.picture());
        }
    }
    println!("{resizes} resizes, {moved} moved the cursor");
    assert!(moved < resizes / 10);
}

/// The saved cursor can be in the last column where later a wide character didn't fit. That cell is no text, so the
/// cursor goes to the wide character, not into the middle of it.
#[test]
fn a_saved_cursor_in_the_gap_before_a_wide_character() {
    let mut term = Term::new(4, 3, LARGE);
    term.feed("abcd\x1b7\rabc漢".as_bytes());
    let old = term.clone();
    term.resize(8, 3);
    check_main(&old, &term, LARGE);
    let saved = term.main_grid().saved_cursor();
    assert_eq!((saved.row, saved.col, saved.pending_wrap), (0, 3, false));
}

/// Scrolling can move that cell under a cursor that is about to wrap, and then a mark lands on it. It is no text either.
#[test]
fn a_mark_in_the_gap_before_a_wide_character() {
    let mut term = Term::new(4, 3, LARGE);
    term.feed("abc漢de\x1b[T\u{301}".as_bytes());
    let row = term.row(1).expect("a row");
    assert!(
        row.is_wide_pushed()
            && row
                .cells()
                .nth(3)
                .expect("a cell")
                .marks()
                .eq(["\u{301}"].concat().chars())
    );
    term.resize(8, 3);
    assert_eq!(term.row(1).expect("a row").text(), "abc漢de");
}
