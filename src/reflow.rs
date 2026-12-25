//! Wrapping lines anew when the width changes.
//!
//! No standard says what this has to do. What holds here:
//!
//! - The text of every line, joined over its wrapped rows, stays the same, and so do its cells.
//! - Unused cells after the end of a line's text are not text. They neither wrap nor push anything away.
//! - A marked position (the cursor) stays before the same character.

use crate::cell::Style;
use crate::packed::History;
use crate::row::{self, CONTINUATION, Line};
use std::collections::VecDeque;

/// A position to follow: `col` may be one past the last column, for a cursor about to wrap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub(crate) row: usize,
    pub(crate) col: usize,
}

/// The rows of a screen and its scrollback, all `cols` wide.
pub(crate) struct Rows {
    pub(crate) cols: usize,
    pub(crate) history: History,
    pub(crate) screen: VecDeque<Line>,
}

impl Rows {
    /// Takes the oldest one.
    fn take(&mut self) -> Option<Line> {
        match self.history.take_first(self.cols) {
            Some(line) => Some(line),
            None => self.screen.pop_front(),
        }
    }

    /// Adds one at the end. The screen has at most `rows`, so the first one there may have to go to the scrollback.
    fn add(&mut self, line: Line, rows: usize) {
        if self.screen.len() >= rows
            && let Some(first) = self.screen.pop_front()
        {
            self.history.push(&first);
        }
        self.screen.push_back(line);
    }
}

/// How many of a row's cells are text.
fn text_len(row: &Line) -> usize {
    let len = if row.wrapped {
        row.cols().saturating_sub(usize::from(row.pushed_wide))
    } else {
        row.content_end()
    };
    // Never in the middle of a character: a wide one is text as a whole, and a cell that it didn't fit in has a space.
    len + usize::from(row.is_continuation(len))
}

/// The cells of a line, joined over its rows.
#[derive(Default)]
struct Joined {
    chars: Vec<char>,
    styles: Vec<Style>,
    marks: Vec<(usize, char)>,
    clusters: bool,
}

impl Joined {
    /// Adds the first `len` cells of a row that is spread out.
    fn add(&mut self, row: &Line, len: usize) {
        let start = self.chars.len();
        self.clusters |= row.clusters;
        row::add_cells(&mut self.chars, &row.chars[..len]);
        self.styles.extend_from_slice(&row.styles[..len]);
        for &(col, mark) in &row.marks {
            // Not a mark on the last cell if a wide character didn't fit in it: that cell is no text.
            if col < len {
                self.marks.push((start.saturating_add(col), mark));
            }
        }
    }

    fn clear(&mut self) {
        self.chars.clear();
        self.styles.clear();
        self.marks.clear();
        self.clusters = false;
    }
}

/// Wraps the rows to `cols` for a screen of `rows`. `marks` count rows from the first one.
pub(crate) fn reflow(mut old: Rows, cols: usize, rows: usize, marks: &mut [Mark]) -> Rows {
    let mut new = Rows {
        cols,
        history: History::default(),
        screen: VecDeque::with_capacity(rows),
    };
    let mut first = 0;
    let mut moved = marks.to_vec();
    let mut line = Joined::default();
    // For each mark on the current line, its distance from the line's start.
    let mut offsets: Vec<Option<usize>> = vec![None; marks.len()];
    let mut goes_on = false;
    let mut index = 0usize;
    while let Some(mut row) = old.take() {
        row.spread();
        let len = text_len(&row);
        for (mark, offset) in marks.iter().zip(&mut offsets) {
            if mark.row == index {
                let col = if row.wrapped {
                    mark.col.min(len)
                } else {
                    mark.col
                };
                *offset = Some(line.chars.len().saturating_add(col));
            }
        }
        line.add(&row, len);
        goes_on = row.wrapped;
        if !goes_on {
            let starts = wrap(&line, &mut new, rows);
            move_marks(
                &starts,
                line.chars.len(),
                cols,
                first,
                &mut offsets,
                &mut moved,
            );
            first = starts.len().saturating_add(first);
            line.clear();
        }
        index = index.saturating_add(1);
    }
    if goes_on {
        let starts = wrap(&line, &mut new, rows);
        move_marks(
            &starts,
            line.chars.len(),
            cols,
            first,
            &mut offsets,
            &mut moved,
        );
    }
    marks.copy_from_slice(&moved);
    new
}

/// Moves the marks that have an offset in a line of `len` cells, whose rows now start at `starts`. The first of these is
/// row `first`.
fn move_marks(
    starts: &[usize],
    len: usize,
    cols: usize,
    first: usize,
    offsets: &mut [Option<usize>],
    moved: &mut [Mark],
) {
    for (offset, mark) in offsets.iter_mut().zip(moved) {
        if let Some(offset) = offset.take() {
            let (row, start) = row_with(starts, offset);
            let col = offset.saturating_sub(start);
            // One past the last column only right after text that ends there.
            let full = len.saturating_sub(start) >= cols;
            *mark = Mark {
                row: row.saturating_add(first),
                col: col.min(if full { cols } else { cols - 1 }),
            };
        }
    }
}

/// The last row that starts at or before `offset`, and where it starts.
fn row_with(starts: &[usize], offset: usize) -> (usize, usize) {
    let mut found = (0, 0);
    for (row, &start) in starts.iter().enumerate() {
        if start <= offset {
            found = (row, start);
        }
    }
    found
}

/// Where the row ends that starts at `start` of a line, and whether that is a column early, as a wide character didn't fit.
/// With two columns or more, each row has something of the line.
fn row_end(chars: &[char], start: usize, cols: usize) -> (usize, bool) {
    let end = start.saturating_add(cols).min(chars.len());
    if end < chars.len() && chars[end] == CONTINUATION {
        (end - 1, true)
    } else {
        (end, false)
    }
}

/// Adds the rows for one line to `out`, whose screen has `rows`. Returns where in the line each of them starts.
fn wrap(line: &Joined, out: &mut Rows, rows: usize) -> Vec<usize> {
    let cols = out.cols;
    let len = line.chars.len();
    let mut starts = Vec::new();
    let mut start = 0;
    let mut marks = &line.marks[..];
    loop {
        starts.push(start);
        let (end, pushed_wide) = row_end(&line.chars, start, cols);
        let mut row = if end > start {
            let (chars, styles) = (&line.chars[start..end], &line.styles[start..end]);
            Line::from_cells(cols, chars, styles, line.clusters)
        } else {
            Line::blank(cols)
        };
        while let [(col, mark), rest @ ..] = marks
            && *col < end
            && start < end
        {
            row.marks.push((col.saturating_sub(start), *mark));
            marks = rest;
        }
        row.wrapped = end < len;
        row.pushed_wide = pushed_wide;
        out.add(row, rows);
        if end == len {
            return starts;
        }
        start = end;
    }
}
