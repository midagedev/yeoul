//! Wrapping lines anew when the width changes.
//!
//! No standard says what this has to do. What holds here:
//!
//! - The text of every line, joined over its wrapped rows, stays the same, and so do its cells.
//! - Unused cells after the end of a line's text are not text. They neither wrap nor push anything away.
//! - A marked position (the cursor) stays before the same character.

use crate::cell::{Cell, CellWidth, Pen};
use crate::row::Row;
use std::collections::VecDeque;

/// A position to follow: `col` may be one past the last column, for a cursor about to wrap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub(crate) row: usize,
    pub(crate) col: usize,
}

/// How many of a row's cells are text.
fn text_len(row: &Row) -> usize {
    if row.wrapped {
        row.cells.len() - usize::from(row.pushed_wide)
    } else {
        row.cells
            .iter()
            .rposition(|cell| !cell.is_unused())
            .map_or(0, |last| last + 1)
    }
}

pub(crate) fn reflow(rows: &VecDeque<Row>, cols: usize, marks: &mut [Mark; 2]) -> VecDeque<Row> {
    let mut out = VecDeque::with_capacity(rows.len());
    let mut moved = *marks;
    let mut line: Vec<Cell> = Vec::new();
    // For each mark on the current line, its distance from the line's start.
    let mut offsets: [Option<usize>; 2] = [None; 2];
    for (index, row) in rows.iter().enumerate() {
        let len = text_len(row);
        for (mark, offset) in marks.iter().zip(&mut offsets) {
            if mark.row == index {
                let col = if row.wrapped {
                    mark.col.min(len)
                } else {
                    mark.col
                };
                *offset = Some(line.len() + col);
            }
        }
        line.extend_from_slice(&row.cells[..len]);
        if row.wrapped && index + 1 < rows.len() {
            continue;
        }
        let first = out.len();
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
                let full = line.len() - starts[row] >= cols;
                *mark = Mark {
                    row: first + row,
                    col: col.min(if full { cols } else { cols - 1 }),
                };
            }
        }
        line.clear();
    }
    *marks = moved;
    out
}

/// Appends the rows for one line to `out`, and returns where in the line each of them starts.
fn wrap(line: &[Cell], cols: usize, out: &mut VecDeque<Row>) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut start = 0;
    loop {
        starts.push(start);
        let mut end = (start + cols).min(line.len());
        let pushed_wide = end < line.len() && line[end].width == CellWidth::Continuation;
        if pushed_wide {
            end -= 1;
        }
        let mut cells = Vec::with_capacity(cols);
        cells.extend_from_slice(&line[start..end]);
        cells.resize(cols, Cell::blank(Pen::default()));
        let wrapped = end < line.len();
        out.push_back(Row {
            cells,
            wrapped,
            pushed_wide,
        });
        start = end;
        if !wrapped {
            return starts;
        }
    }
}
