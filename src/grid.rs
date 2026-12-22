//! One screen: its rows, its scrollback, its cursor and what belongs to each screen separately.

use crate::cell::{Cell, CellWidth, Pen};
use crate::reflow;
use crate::row::Row;
use std::collections::VecDeque;

/// A character set that can be designated as G0-G3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    /// ASCII. Sets this library doesn't know count as ASCII too.
    #[default]
    Ascii,
    /// DEC Special Graphics: line drawing in place of the lowercase letters.
    LineDrawing,
}

/// The cursor and the state that DECSC saves with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    /// The row on the visible screen, from 0.
    pub row: usize,
    /// The column, from 0.
    pub col: usize,
    /// The cursor is on the last column and has printed there: the next character goes to the next row first.
    pub pending_wrap: bool,
    /// Colours and rendition for the text printed next.
    pub pen: Pen,
    /// What is designated as G0-G3.
    pub charsets: [Charset; 4],
    /// Which of G0-G3 is in use.
    pub active_charset: usize,
    /// G2 or G3 for the next character only (SS2, SS3).
    pub single_shift: Option<usize>,
}

/// A stack this deep is a program that pushes in a loop. The protocol has the oldest entry go then.
const MAX_KITTY_STACK: usize = 256;

/// A screen, main or alternate.
#[derive(Clone, Debug)]
pub struct Grid {
    cols: usize,
    rows: usize,
    /// Scrollback, oldest first, and then the visible rows.
    lines: VecDeque<Row>,
    max_history: usize,
    pub(crate) cursor: Cursor,
    pub(crate) saved: Cursor,
    /// DECOM as DECSC saved it.
    pub(crate) saved_origin: bool,
    /// The flags in force are the last entry's. Empty means none.
    kitty: Vec<u8>,
}

impl Grid {
    pub(crate) fn new(cols: usize, rows: usize, max_history: usize) -> Grid {
        let mut lines = VecDeque::with_capacity(rows);
        for _ in 0..rows {
            lines.push_back(Row::blank(cols, Pen::default()));
        }
        Grid {
            cols,
            rows,
            lines,
            max_history,
            cursor: Cursor::default(),
            saved: Cursor::default(),
            saved_origin: false,
            kitty: Vec::new(),
        }
    }

    /// How many rows of scrollback there are.
    #[must_use]
    pub fn history_len(&self) -> usize {
        self.lines.len() - self.rows
    }

    /// A row: `0..rows` are visible, `-1` is the newest one in the scrollback.
    #[must_use]
    pub fn row(&self, line: isize) -> Option<&Row> {
        let index = isize::try_from(self.history_len())
            .ok()?
            .checked_add(line)?;
        self.lines.get(usize::try_from(index).ok()?)
    }

    /// The cursor.
    #[must_use]
    pub fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// The cursor as DECSC saved it, or in its initial state.
    #[must_use]
    pub fn saved_cursor(&self) -> &Cursor {
        &self.saved
    }

    /// Origin mode as DECSC saved it, which DECRC brings back.
    #[must_use]
    pub fn saved_origin(&self) -> bool {
        self.saved_origin
    }

    /// The kitty keyboard flags of this screen that a pop brings back, oldest first, and the ones in force last.
    /// Empty if none were set.
    #[must_use]
    pub fn kitty_stack(&self) -> &[u8] {
        &self.kitty
    }

    /// The kitty keyboard flags in force on this screen.
    #[must_use]
    pub fn kitty_keyboard(&self) -> u8 {
        self.kitty.last().copied().unwrap_or(0)
    }

    pub(crate) fn kitty_set(&mut self, flags: u8) {
        match self.kitty.last_mut() {
            Some(top) => *top = flags,
            None => self.kitty.push(flags),
        }
    }

    pub(crate) fn kitty_push(&mut self, flags: u8) {
        if self.kitty.len() == MAX_KITTY_STACK {
            self.kitty.remove(0);
        }
        self.kitty.push(flags);
    }

    pub(crate) fn kitty_pop(&mut self, count: usize) {
        let kept = self.kitty.len().saturating_sub(count);
        self.kitty.truncate(kept);
    }

    /// A visible row.
    pub(crate) fn line(&mut self, row: usize) -> &mut Row {
        let index = self.history_len() + row;
        &mut self.lines[index]
    }

    /// The row the cursor is on.
    pub(crate) fn cursor_line(&mut self) -> &mut Row {
        self.line(self.cursor.row)
    }

    /// Every pen there is: of the cells and of both cursors.
    pub(crate) fn pens(&mut self) -> impl Iterator<Item = &mut Pen> {
        self.lines
            .iter_mut()
            .flat_map(|row| row.cells.iter_mut())
            .map(|cell| &mut cell.pen)
            .chain([&mut self.cursor.pen, &mut self.saved.pen])
    }

    fn trim_history(&mut self) {
        while self.history_len() > self.max_history {
            self.lines.pop_front();
        }
    }

    pub(crate) fn max_history(&self) -> usize {
        self.max_history
    }

    pub(crate) fn clear_history(&mut self) {
        let history = self.history_len();
        self.lines.drain(..history);
    }

    /// Blanks the visible rows `start..end`.
    pub(crate) fn clear_rows(&mut self, start: usize, end: usize, pen: Pen) {
        for row in start..end {
            self.line(row).clear(pen);
        }
    }

    /// Moves the rows `top..bottom` up by `count`. Rows that leave at the top of the screen go to the scrollback.
    pub(crate) fn scroll_up(&mut self, top: usize, bottom: usize, count: usize, pen: Pen) {
        if top > 0 || self.max_history == 0 {
            self.delete_rows(top, bottom, count, pen);
            return;
        }
        for _ in 0..count.min(bottom - top) {
            // The first visible row becomes scrollback just by adding a row, and a full scrollback gives one back.
            let recycled = if self.history_len() == self.max_history {
                self.lines.pop_front()
            } else {
                None
            };
            let row = match recycled {
                Some(mut row) => {
                    row.clear(pen);
                    row
                }
                None => Row::blank(self.cols, pen),
            };
            let end = self.lines.len() - (self.rows - bottom);
            self.lines.insert(end, row);
        }
    }

    /// Removes `count` rows at `top`; the rest up to `bottom` moves up and blank rows fill the end.
    pub(crate) fn delete_rows(&mut self, top: usize, bottom: usize, count: usize, pen: Pen) {
        let history = self.history_len();
        for _ in 0..count.min(bottom - top) {
            if let Some(mut row) = self.lines.remove(history + top) {
                row.clear(pen);
                self.lines.insert(history + bottom - 1, row);
            }
        }
    }

    /// Moves the rows `top..bottom` down by `count`. Rows that leave at the bottom are lost.
    pub(crate) fn scroll_down(&mut self, top: usize, bottom: usize, count: usize, pen: Pen) {
        let history = self.history_len();
        for _ in 0..count.min(bottom - top) {
            if let Some(mut row) = self.lines.remove(history + bottom - 1) {
                row.clear(pen);
                self.lines.insert(history + top, row);
            }
        }
    }

    /// Clears the visible rows after moving those up to the last one in use to the scrollback.
    pub(crate) fn clear_to_history(&mut self, pen: Pen) {
        let mut used = self.rows;
        while used > 0 && self.line(used - 1).is_unused() {
            used -= 1;
        }
        self.scroll_up(0, self.rows, used, pen);
        self.clear_rows(0, self.rows, pen);
    }

    /// Changes the size and only cuts or adds cells at the right.
    pub(crate) fn resize_plain(&mut self, cols: usize, rows: usize) {
        self.set_rows(rows);
        self.cols = cols;
        for row in &mut self.lines {
            row.set_width(cols);
        }
        self.clamp_cursors();
    }

    /// Changes the size and wraps long lines anew.
    pub(crate) fn resize_reflow(&mut self, cols: usize, rows: usize) {
        self.set_rows(rows);
        if cols != self.cols {
            let history = self.history_len();
            let mut marks = [self.cursor, self.saved].map(|cursor| reflow::Mark {
                row: history + cursor.row.min(rows - 1),
                col: cursor.col + usize::from(cursor.pending_wrap),
            });
            self.lines = reflow::reflow(&self.lines, cols, &mut marks);
            // Rows that are still empty below the cursor make room before anything goes to the scrollback.
            while self.lines.len() > rows
                && self.lines.len() > marks[0].row + 1
                && self.lines.back().is_some_and(Row::is_unused)
            {
                self.lines.pop_back();
            }
            while self.lines.len() < rows {
                self.lines.push_back(Row::blank(cols, Pen::default()));
            }
            self.cols = cols;
            let history = self.history_len();
            for (cursor, mark) in [&mut self.cursor, &mut self.saved].into_iter().zip(marks) {
                cursor.row = mark.row.saturating_sub(history);
                cursor.pending_wrap = mark.col >= cols;
                cursor.col = mark.col.min(cols - 1);
            }
            self.trim_history();
        }
        self.clamp_cursors();
    }

    /// Changes the number of rows. The cursor stays on its text: rows come back from the scrollback at the top, and
    /// only as many go there as it takes to keep the cursor on the screen.
    fn set_rows(&mut self, rows: usize) {
        if rows > self.rows {
            let from_history = self.history_len().min(rows - self.rows);
            for _ in self.rows + from_history..rows {
                self.lines.push_back(Row::blank(self.cols, Pen::default()));
            }
            self.rows = rows;
            self.cursor.row += from_history;
            self.saved.row += from_history;
        } else {
            let up = (self.cursor.row + 1).saturating_sub(rows);
            let kept = self.history_len() + up + rows;
            self.lines.truncate(kept);
            self.rows = rows;
            self.cursor.row -= up;
            self.saved.row = self.saved.row.saturating_sub(up);
            self.trim_history();
        }
    }

    fn clamp_cursors(&mut self) {
        let (cols, rows) = (self.cols, self.rows);
        for cursor in [&mut self.cursor, &mut self.saved] {
            cursor.row = cursor.row.min(rows - 1);
            cursor.col = cursor.col.min(cols - 1);
            cursor.pending_wrap = cursor.pending_wrap && cursor.col == cols - 1;
        }
    }

    /// Fills the visible rows with `ch`.
    pub(crate) fn fill(&mut self, ch: char) {
        for row in 0..self.rows {
            let line = self.line(row);
            line.clear(Pen::default());
            line.cells
                .fill(Cell::new(ch, Pen::default(), CellWidth::Single));
        }
    }
}
