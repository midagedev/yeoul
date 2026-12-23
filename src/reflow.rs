//! Wrapping lines anew when the width changes.
//!
//! No standard says what this has to do. What holds here:
//!
//! - The text of every line, joined over its wrapped rows, stays the same, and so do its cells.
//! - Unused cells after the end of a line's text are not text. They neither wrap nor push anything away.
//! - A marked position (the cursor) stays before the same character.

use crate::cell::Style;
use crate::row::CONTINUATION;
use crate::row::Line;

/// A position to follow: `col` may be one past the last column, for a cursor about to wrap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub(crate) row: usize,
    pub(crate) col: usize,
}

/// How many of a row's cells are text.
fn text_len(row: &Line) -> usize {
    if row.wrapped {
        row.cols() - usize::from(row.pushed_wide)
    } else {
        row.content_end()
    }
}

/// The cells of a line, joined over its rows.
#[derive(Default)]
struct Joined {
    chars: Vec<char>,
    styles: Vec<Style>,
    marks: Vec<(usize, char)>,
    clusters: bool,
}

/// Wraps the rows to `cols` and gives the new ones to `out`, in order. `marks` count rows from the first one.
pub(crate) fn reflow(
    rows: impl Iterator<Item = Line>,
    cols: usize,
    marks: &mut [Mark],
    mut out: impl FnMut(Line),
) {
    let mut first = 0;
    let mut moved = marks.to_vec();
    let mut line = Joined::default();
    // For each mark on the current line, its distance from the line's start.
    let mut offsets: Vec<Option<usize>> = vec![None; marks.len()];
    let mut rows = rows.enumerate().peekable();
    while let Some((index, mut row)) = rows.next() {
        row.spread();
        let len = text_len(&row);
        for (mark, offset) in marks.iter().zip(&mut offsets) {
            if mark.row == index {
                let col = if row.wrapped {
                    mark.col.min(len)
                } else {
                    mark.col
                };
                *offset = Some(line.chars.len() + col);
            }
        }
        let start = line.chars.len();
        line.clusters |= row.clusters;
        line.chars.extend_from_slice(&row.chars[..len]);
        line.styles.extend_from_slice(&row.styles[..len]);
        // Not a mark on the last cell if a wide character didn't fit in it: that cell is no text.
        let kept = row.marks.iter().filter(|&&(col, _)| col < len);
        line.marks
            .extend(kept.map(|&(col, mark)| (start + col, mark)));
        if row.wrapped && rows.peek().is_some() {
            continue;
        }
        let starts = wrap(&line, cols, &mut out);
        for (offset, mark) in offsets.iter_mut().zip(&mut moved) {
            if let Some(offset) = offset.take() {
                // The last row that starts at or before it.
                let row = starts
                    .iter()
                    .rposition(|&start| start <= offset)
                    .unwrap_or(0);
                let col = offset - starts[row];
                // One past the last column only right after text that ends there.
                let full = line.chars.len() - starts[row] >= cols;
                *mark = Mark {
                    row: first + row,
                    col: col.min(if full { cols } else { cols - 1 }),
                };
            }
        }
        first += starts.len();
        line.chars.clear();
        line.styles.clear();
        line.marks.clear();
        line.clusters = false;
    }
    marks.copy_from_slice(&moved);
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

/// Gives the rows for one line to `out`, and returns where in the line each of them starts.
fn wrap(line: &Joined, cols: usize, out: &mut impl FnMut(Line)) -> Vec<usize> {
    let len = line.chars.len();
    let mut starts = Vec::new();
    let mut start = 0;
    let mut marks = line.marks.iter().peekable();
    loop {
        starts.push(start);
        let (end, pushed_wide) = row_end(&line.chars, start, cols);
        let mut row = Line::blank(cols);
        if end > start {
            row.spread();
            row.chars[..end - start].copy_from_slice(&line.chars[start..end]);
            row.styles[..end - start].copy_from_slice(&line.styles[start..end]);
            row.clusters = line.clusters;
        }
        while let Some(&(col, mark)) = marks.next_if(|&&(col, _)| col < end) {
            row.marks.push((col - start, mark));
        }
        row.used = end - start;
        row.wrapped = end < len;
        row.pushed_wide = pushed_wide;
        out(row);
        if end == len {
            return starts;
        }
        start = end;
    }
}
