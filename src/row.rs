//! One row of a grid.

use crate::cell::{Cell, CellWidth, Pen};

/// One row of a grid.
///
/// The two halves of a wide character are always next to each other: whatever overwrites, erases or shifts one half
/// away turns the other into a blank.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub(crate) cells: Vec<Cell>,
    pub(crate) wrapped: bool,
    pub(crate) pushed_wide: bool,
}

impl Row {
    pub(crate) fn blank(cols: usize, pen: Pen) -> Row {
        Row {
            cells: vec![Cell::blank(pen); cols],
            wrapped: false,
            pushed_wide: false,
        }
    }

    /// The cells, one per column.
    #[must_use]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Whether the text goes on in the next row because it reached the last column.
    #[must_use]
    pub fn is_wrapped(&self) -> bool {
        self.wrapped
    }

    /// Whether the last cell is only empty because the wide character that came next did not fit in it.
    #[must_use]
    pub fn is_wide_pushed(&self) -> bool {
        self.pushed_wide
    }

    /// The characters, without trailing spaces.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.cells.len());
        for cell in &self.cells {
            if cell.width != CellWidth::Continuation {
                text.push(cell.ch);
                text.push_str(cell.marks());
            }
        }
        let kept = text.trim_end_matches(' ').len();
        text.truncate(kept);
        text
    }

    /// Whether nothing is in the row, not even spaces that ran on into the next one.
    pub(crate) fn is_unused(&self) -> bool {
        !self.wrapped && self.cells.iter().all(Cell::is_unused)
    }

    /// If the edge before `col` runs through a wide character, blanks both halves.
    fn cut(&mut self, col: usize) {
        if col == 0 || col >= self.cells.len() {
            return;
        }
        if self.cells[col].width == CellWidth::Continuation {
            for cell in &mut self.cells[col - 1..=col] {
                *cell = Cell::blank(cell.pen);
            }
        }
    }

    /// The last cell changes, so the row no longer runs on into the next one.
    fn end_changed(&mut self) {
        self.wrapped = false;
        self.pushed_wide = false;
    }

    /// Makes `start..end` ready to be overwritten.
    fn open(&mut self, start: usize, end: usize) {
        self.cut(start);
        self.cut(end);
        if end >= self.cells.len() {
            self.end_changed();
        }
    }

    /// Blanks `start..end`.
    pub(crate) fn erase(&mut self, start: usize, end: usize, pen: Pen) {
        let end = end.min(self.cells.len());
        if start < end {
            self.open(start, end);
            self.cells[start..end].fill(Cell::blank(pen));
        }
    }

    /// Blanks the row.
    pub(crate) fn clear(&mut self, pen: Pen) {
        self.erase(0, self.cells.len(), pen);
    }

    /// Puts a character of `width` columns at `col`. It has to fit.
    pub(crate) fn put(&mut self, col: usize, ch: char, pen: Pen, width: usize) {
        self.open(col, col + width);
        if width == 2 {
            self.cells[col] = Cell::new(ch, pen, CellWidth::Wide);
            self.cells[col + 1] = Cell::new(' ', pen, CellWidth::Continuation);
        } else {
            self.cells[col] = Cell::new(ch, pen, CellWidth::Single);
        }
    }

    /// Puts one-column characters at `col`. They have to fit.
    pub(crate) fn put_ascii(&mut self, col: usize, text: &[u8], pen: Pen) {
        let end = col + text.len();
        self.open(col, end);
        for (cell, &byte) in self.cells[col..end].iter_mut().zip(text) {
            *cell = Cell::new(char::from(byte), pen, CellWidth::Single);
        }
    }

    /// Shifts the cells from `col` on to the right by `count` and blanks the gap. What passes the end is lost.
    pub(crate) fn insert(&mut self, col: usize, count: usize, pen: Pen) {
        let cols = self.cells.len();
        let count = count.min(cols - col);
        if count == 0 {
            return;
        }
        self.cut(col);
        self.cut(cols - count);
        self.end_changed();
        self.cells[col..].rotate_right(count);
        self.cells[col..col + count].fill(Cell::blank(pen));
    }

    /// Removes `count` cells at `col`; the rest moves left and blanks fill the end.
    pub(crate) fn delete(&mut self, col: usize, count: usize, pen: Pen) {
        let cols = self.cells.len();
        let count = count.min(cols - col);
        if count == 0 {
            return;
        }
        self.cut(col);
        self.cut(col + count);
        self.end_changed();
        self.cells[col..].rotate_left(count);
        self.cells[cols - count..].fill(Cell::blank(pen));
    }

    /// Stacks a zero-width character on the cell at `col`, or on the wide character that `col` is the end of.
    pub(crate) fn mark(&mut self, col: usize, mark: char) {
        let col = if self.cells[col].width == CellWidth::Continuation {
            col - 1
        } else {
            col
        };
        self.cells[col].push_mark(mark);
    }

    /// Cuts the row or fills it up with blanks.
    pub(crate) fn set_width(&mut self, cols: usize) {
        if cols != self.cells.len() {
            self.cut(cols);
            self.end_changed();
            self.cells.resize(cols, Cell::default());
        }
    }
}
