//! One screen: its rows, its scrollback, its cursor and what belongs to each screen separately.

use crate::cell::{Pen, Style};
use crate::image::{Image, Pictures, Place, Placement};
use crate::link::LinkId;
use crate::packed::History;
use crate::reflow;
use crate::row::{Line, Row};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

/// A character set that can be designated as G0-G3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    /// ASCII. Other sets this library doesn't know count as ASCII too.
    #[default]
    Ascii,
    /// DEC Special Graphics: line drawing in place of the lowercase letters.
    LineDrawing,
    /// The British set: ASCII with the pound sign in place of the number sign.
    British,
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

/// Puts a cursor where the text went that it was on. The scrollback now has `history` rows.
fn follow_mark(cursor: &mut Cursor, mark: reflow::Mark, history: usize, cols: usize) {
    cursor.row = mark.row.saturating_sub(history);
    cursor.pending_wrap = mark.col >= cols;
    cursor.col = mark.col.min(cols - 1);
}

/// Puts pictures where the text went that was at their corners. `dropped` rows are gone.
fn follow_marks(places: &mut [Place], marks: &[reflow::Mark], dropped: u64, cols: usize) {
    for (place, mark) in places.iter_mut().zip(marks) {
        // One with rows that were gone already keeps them.
        let gone = dropped.saturating_sub(place.row);
        place.row = dropped.saturating_add(mark.row as u64).saturating_sub(gone);
        place.col = mark.col.min(cols - 1);
    }
}

/// Puts a cursor on the screen.
fn clamp(cursor: &mut Cursor, cols: usize, rows: usize) {
    cursor.row = cursor.row.min(rows - 1);
    cursor.col = cursor.col.min(cols - 1);
    cursor.pending_wrap = cursor.pending_wrap && cursor.col == cols - 1;
}

/// A stack this deep is a program that pushes in a loop. The protocol has the oldest entry go then.
const MAX_KITTY_STACK: usize = 256;

/// A screen, main or alternate.
#[derive(Debug)]
pub struct Grid {
    cols: usize,
    rows: usize,
    /// The scrollback, oldest first.
    history: History,
    /// The visible rows. The top one is at `first`, and after the last place comes the one before it, so that scrolling
    /// moves none of them.
    screen: VecDeque<Line>,
    first: usize,
    max_history: usize,
    /// Whether a taller or wider screen leaves the scrollback alone.
    scrollback_stays: bool,
    /// How many rows have left the scrollback for good.
    dropped: u64,
    pub(crate) cursor: Cursor,
    pub(crate) saved: Cursor,
    /// DECOM as DECSC saved it.
    pub(crate) saved_origin: bool,
    /// The flags in force are the last entry's. Empty means none.
    kitty: Vec<u8>,
    pub(crate) pictures: Pictures,
}

// As a derived one. Written out, a proof can say what the copy has.
impl Clone for Grid {
    fn clone(&self) -> Grid {
        Grid {
            cols: self.cols,
            rows: self.rows,
            history: self.history.clone(),
            screen: self.screen.clone(),
            first: self.first,
            max_history: self.max_history,
            scrollback_stays: self.scrollback_stays,
            dropped: self.dropped,
            cursor: self.cursor,
            saved: self.saved,
            saved_origin: self.saved_origin,
            kitty: self.kitty.clone(),
            pictures: self.pictures.clone(),
        }
    }
}

impl Grid {
    pub(crate) fn new(cols: usize, rows: usize, max_history: usize) -> Grid {
        let mut screen = VecDeque::with_capacity(rows);
        for _ in 0..rows {
            screen.push_back(Line::blank(cols));
        }
        Grid {
            cols,
            rows,
            history: History::default(),
            screen,
            first: 0,
            max_history,
            scrollback_stays: false,
            dropped: 0,
            cursor: Cursor::default(),
            saved: Cursor::default(),
            saved_origin: false,
            kitty: Vec::new(),
            pictures: Pictures::default(),
        }
    }

    /// How many rows of scrollback there are.
    #[must_use]
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// How many rows the scrollback no longer has: those that were pushed out at its limit or cleared. A row that is
    /// `n` rows from the oldest one kept therefore stays number `dropped_rows() + n` while others come and go, until a
    /// change of the width wraps the text anew.
    #[must_use]
    pub fn dropped_rows(&self) -> u64 {
        self.dropped
    }

    /// Goes on with the count of a grid that this one takes the place of.
    pub(crate) fn follow(&mut self, old: &Grid) {
        self.dropped = old.first_row();
    }

    /// The number of the first visible row, counted from the first row there ever was.
    pub(crate) fn first_row(&self) -> u64 {
        self.dropped.saturating_add(self.history.len() as u64)
    }

    /// `place` with its row as [`Grid::row`] counts, and its picture.
    pub(crate) fn placement(&self, place: &Place) -> Option<Placement> {
        let stored = self.pictures.image(place.key)?;
        let Place {
            col,
            rows,
            cols,
            x,
            y,
            width,
            height,
            source,
            z,
            in_cells,
            is_virtual,
            ..
        } = *place;
        Some(Placement {
            image: Arc::clone(&stored.image),
            id: stored.id,
            placement: place.placement,
            line: (place.row as isize).wrapping_sub(self.first_row() as isize),
            col,
            rows,
            cols,
            x,
            y,
            width,
            height,
            source,
            z,
            in_cells,
            is_virtual,
        })
    }

    /// Where the pictures of this screen and its scrollback are, in the order in which they came. For drawing,
    /// [`crate::Term::pictures`] has less to look at.
    #[must_use]
    pub fn placements(&self) -> Vec<Placement> {
        let places = self.pictures.places.iter();
        places.filter_map(|place| self.placement(place)).collect()
    }

    /// The pictures of this screen that a program can show again: each with the `i` and the `I` that kitty's protocol
    /// knows it by, or 0. Oldest first.
    #[must_use]
    pub fn images(&self) -> Vec<(u32, u32, Arc<Image>)> {
        let stored = self.pictures.stored.iter().filter(|it| it.id != 0);
        stored
            .map(|it| (it.id, it.number, Arc::clone(&it.image)))
            .collect()
    }

    /// Drops pictures that were only in rows that are gone.
    #[inline]
    fn trim_pictures(&mut self) {
        if !self.pictures.is_empty() {
            self.pictures.trim(self.dropped);
        }
    }

    /// The rows `top..bottom` of the screen are about to move.
    #[inline]
    fn scroll_pictures(
        &mut self,
        rows: (usize, usize),
        cols: Range<usize>,
        count: usize,
        up: bool,
    ) {
        if !self.pictures.is_empty() {
            let (top, bottom) = rows;
            let first = self.first_row();
            let rows = first.saturating_add(top as u64)..first.saturating_add(bottom as u64);
            let open = bottom == self.rows;
            self.pictures.scroll(rows, cols, open, count, up);
            self.trim_pictures();
        }
    }

    /// Something else is in these cells of the screen now.
    pub(crate) fn cover_pictures(&mut self, rows: Range<usize>, cols: Range<usize>) {
        let first = self.first_row();
        let rows = first.saturating_add(rows.start as u64)..first.saturating_add(rows.end as u64);
        self.cover_rows(rows, cols, None);
    }

    /// The same with rows as [`Grid::first_row`] counts, so that they can be in the scrollback too. What is in the cells
    /// can be the picture `new`, which has no place yet.
    pub(crate) fn cover_rows(&mut self, rows: Range<u64>, cols: Range<usize>, new: Option<u64>) {
        self.pictures.cover(&rows, &cols, new);
        // Of one that is partly above all rows, a piece there may be left.
        self.trim_pictures();
    }

    /// A row: `0..rows` are visible, `-1` is the newest one in the scrollback.
    #[must_use]
    pub fn row(&self, line: isize) -> Option<Row<'_>> {
        if let Ok(row) = usize::try_from(line) {
            if row >= self.screen.len() {
                return None;
            }
            return self.screen.get(self.place(row)).map(Row::on_screen);
        }
        let index = self.history.len().checked_sub(line.unsigned_abs())?;
        let packed = self.history.get(index)?;
        Some(Row::in_scrollback(packed, self.cols))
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

    /// Where a visible row is in `screen`.
    #[inline]
    fn place(&self, row: usize) -> usize {
        let before_end = self.screen.len().saturating_sub(self.first);
        if row < before_end {
            self.first + row
        } else {
            row - before_end
        }
    }

    /// Has the visible rows in their order in `screen`.
    fn straighten(&mut self) {
        if self.first > 0 {
            let first = self.first.min(self.screen.len());
            self.screen.rotate_left(first);
            self.first = 0;
        }
    }

    /// A visible row.
    #[inline]
    pub(crate) fn line(&mut self, row: usize) -> &mut Line {
        let at = self.place(row);
        &mut self.screen[at]
    }

    /// The row the cursor is on.
    pub(crate) fn cursor_line(&mut self) -> &mut Line {
        self.line(self.cursor.row)
    }

    /// Gives the links that cells and both cursors have to `change`, and puts what it returns in their place.
    pub(crate) fn change_links(&mut self, change: &mut impl FnMut(LinkId) -> LinkId) {
        self.history.change_links(change);
        for row in 0..self.rows {
            self.line(row).change_links(change);
        }
        self.cursor.pen.link = change(self.cursor.pen.link);
        self.saved.pen.link = change(self.saved.pen.link);
    }

    fn trim_history(&mut self) {
        while self.history.len() > self.max_history {
            self.history.drop_first();
            self.dropped = self.dropped.saturating_add(1);
        }
        self.trim_pictures();
    }

    pub(crate) fn max_history(&self) -> usize {
        self.max_history
    }

    pub(crate) fn set_max_history(&mut self, max_history: usize) {
        self.max_history = max_history;
        self.trim_history();
    }

    pub(crate) fn clear_history(&mut self) {
        self.dropped = self.first_row();
        self.history.clear();
        self.trim_pictures();
    }

    /// Blanks the visible rows `start..end`.
    pub(crate) fn clear_rows(&mut self, start: usize, end: usize, style: Style) {
        for row in start..end {
            self.line(row).clear(style);
        }
    }

    /// Moves the rows `top..bottom` up by `count`. Rows that leave at the top of the screen go to the scrollback.
    pub(crate) fn scroll_up(&mut self, top: usize, bottom: usize, count: usize, style: Style) {
        if top > 0 || self.max_history == 0 {
            self.delete_rows(top, bottom, count, style);
            return;
        }
        if bottom < self.rows && !self.pictures.is_empty() {
            let row = self.first_row().saturating_add(bottom as u64);
            self.pictures.push_down(row, count.min(bottom));
        }
        for _ in 0..count.min(bottom) {
            self.scroll_row(bottom, style);
        }
        self.trim_pictures();
    }

    /// Moves the rows up to `bottom` up by one. The top one goes to the scrollback, and its memory to the blank one.
    fn scroll_row(&mut self, bottom: usize, style: Style) {
        self.make_history_room();
        let at = self.place(0);
        let line = &mut self.screen[at];
        self.history.push(line);
        line.clear(style);
        if bottom == self.rows {
            self.next_first();
        } else {
            self.part_to_end(0, bottom);
        }
    }

    /// Whether [`Grid::pass_line`] does as if the line had been in the last row: that is blank, and what leaves the
    /// screen is kept.
    pub(crate) fn can_pass(&self) -> bool {
        self.max_history > 0
            && self.pictures.is_empty()
            && self.screen[self.place(self.rows - 1)].is_new()
    }

    /// Moves all rows but the last one, which is blank, to the scrollback, and the cursor to the first.
    pub(crate) fn pass_screen(&mut self) {
        self.scroll_up(0, self.rows, self.rows - 1, Style::default());
        self.cursor.row = 0;
    }

    /// Adds a row of text in the default style to the scrollback.
    pub(crate) fn pass_line(&mut self, text: &[u8]) {
        self.make_history_room();
        self.history.push_text(text);
    }

    /// Drops the oldest row of the scrollback if that is full.
    #[inline]
    fn make_history_room(&mut self) {
        if self.history.len() == self.max_history {
            self.history.drop_first();
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    /// Makes the top row the bottom one.
    #[inline]
    fn next_first(&mut self) {
        self.first = if self.first < self.rows - 1 {
            self.first + 1
        } else {
            0
        };
    }

    /// Makes the bottom row the top one.
    fn previous_first(&mut self) {
        self.first = if self.first > 0 {
            self.first - 1
        } else {
            self.rows - 1
        };
    }

    /// Moves row `top` to the end of `top..bottom`, where some of the rows stay.
    fn part_to_end(&mut self, top: usize, bottom: usize) {
        self.straighten();
        if let Some(line) = self.screen.remove(top) {
            self.screen.insert(bottom - 1, line);
        }
    }

    /// Removes `count` rows at `top`; the rest up to `bottom` moves up and blank rows fill the end.
    pub(crate) fn delete_rows(&mut self, top: usize, bottom: usize, count: usize, style: Style) {
        let count = count.min(bottom - top);
        self.scroll_pictures((top, bottom), 0..usize::MAX, count, true);
        for _ in 0..count {
            self.line(top).clear(style);
            if top == 0 && bottom == self.rows {
                self.next_first();
            } else {
                self.part_to_end(top, bottom);
            }
        }
    }

    /// Moves the rows `top..bottom` down by `count`. Rows that leave at the bottom are lost.
    pub(crate) fn scroll_down(&mut self, top: usize, bottom: usize, count: usize, style: Style) {
        let count = count.min(bottom - top);
        self.scroll_pictures((top, bottom), 0..usize::MAX, count, false);
        for _ in 0..count {
            if top == 0 && bottom == self.rows {
                self.previous_first();
            } else {
                self.straighten();
                if let Some(line) = self.screen.remove(bottom - 1) {
                    self.screen.insert(top, line);
                }
            }
            self.line(top).clear(style);
        }
    }

    /// Moves `cols` of `rows`, each from the first to before the last, up or down by `count` and blanks what is left. Rows of
    /// which only a part moves don't go to the scrollback.
    pub(crate) fn scroll_part(
        &mut self,
        rows: (usize, usize),
        cols: (usize, usize),
        count: usize,
        up: bool,
        style: Style,
    ) {
        let ((top, bottom), (left, right)) = (rows, cols);
        self.scroll_pictures(rows, left..right, count.min(bottom - top), up);
        for step in 0..bottom - top {
            // Each row after the one that takes its cells.
            let row = if up { top + step } else { bottom - 1 - step };
            if count < bottom - top - step {
                let from = if up { row + count } else { row - count };
                let part = self.line(from).part(left, right);
                self.line(row).put_part(left, &part);
            } else {
                self.line(row).erase(left, right, style);
            }
        }
    }

    /// Clears the visible rows after moving those up to the last one in use to the scrollback, with their pictures.
    pub(crate) fn clear_to_history(&mut self, style: Style) {
        let mut used = self.rows;
        let end = self.pictures.end().saturating_sub(self.first_row());
        let pictured = usize::try_from(end).unwrap_or(used).min(used);
        while used > pictured && self.screen[self.place(used - 1)].is_unused() {
            used -= 1;
        }
        self.scroll_up(0, self.rows, used, style);
        self.clear_rows(0, self.rows, style);
    }

    /// Whether rows of the scrollback stay there when the size changes. Otherwise they come back to fill a larger screen.
    pub(crate) fn set_scrollback_stays(&mut self, stays: bool) {
        self.scrollback_stays = stays;
    }

    /// Changes the size and only cuts or adds cells at the right.
    pub(crate) fn resize_plain(&mut self, cols: usize, rows: usize) {
        self.set_rows(rows);
        // Rows of another width. The alternate screen, which this is for, keeps none.
        self.clear_history();
        self.cols = cols;
        let mut screen = VecDeque::with_capacity(rows);
        for mut line in std::mem::take(&mut self.screen) {
            line.set_width(cols);
            screen.push_back(line);
        }
        self.screen = screen;
        self.clamp_cursors();
    }

    /// Changes the size and wraps long lines anew.
    pub(crate) fn resize_reflow(&mut self, cols: usize, rows: usize) {
        // The console of Windows counts the cell of the cursor as text: right after a line that fills its last row, the
        // cursor is in a row of its own. Counted otherwise, the screen would be a row off from what the console draws.
        let held = self.scrollback_stays && cols != self.cols && self.hold_cursor();
        // Lines that take fewer rows may leave enough for the cursor, and what goes to the scrollback stays there.
        if self.scrollback_stays && rows < self.rows && cols != self.cols {
            self.straighten();
            self.reflow(cols);
            self.clamp_cursors();
        }
        self.set_rows(rows);
        if cols != self.cols {
            self.reflow(cols);
        }
        self.clamp_cursors();
        if held {
            let col = self.cursor.col;
            self.cursor_line().erase(col, col + 1, Style::default());
        }
    }

    /// Puts something into the cell of the cursor if it is behind the text of its line, so that it wraps as text does.
    /// Returns whether it did. A cursor that is about to wrap has no cell of its own.
    fn hold_cursor(&mut self) -> bool {
        let Cursor {
            col, pending_wrap, ..
        } = self.cursor;
        let line = self.cursor_line();
        line.spread();
        let free = !pending_wrap && !line.wrapped && line.content_end() <= col;
        if free {
            line.put(col, '_', Style::default(), 1);
        }
        free
    }

    fn reflow(&mut self, cols: usize) {
        let old = reflow::Rows {
            cols: self.cols,
            history: std::mem::take(&mut self.history),
            screen: std::mem::take(&mut self.screen),
        };
        let mark = |cursor: &Cursor| reflow::Mark {
            row: old.history.len().saturating_add(cursor.row),
            col: cursor.col + usize::from(cursor.pending_wrap),
        };
        let top = reflow::Mark {
            row: old.history.len(),
            col: 0,
        };
        let mut marks = vec![mark(&self.cursor), mark(&self.saved), top];
        // A picture stays with the text at its corner.
        let dropped = self.dropped;
        let last = (old.history.len().saturating_add(old.screen.len())).saturating_sub(1);
        for place in &self.pictures.places {
            marks.push(reflow::Mark {
                row: (place.row.saturating_sub(dropped) as usize).min(last),
                col: place.col,
            });
        }
        let new = reflow::reflow(old, cols, self.rows, &mut marks);
        self.cols = cols;
        self.history = new.history;
        self.screen = new.screen;
        let mut top = 0;
        if self.scrollback_stays {
            // A row that has the end of the scrollback too stays there: what is on the screen may be written over.
            let shared = usize::from(marks[2].col > 0);
            top = marks[2].row.saturating_add(shared).min(marks[0].row);
        }
        self.put_away(top);
        self.make_room(marks[0].row, top);
        let history = self.history.len();
        follow_mark(&mut self.cursor, marks[0], history, cols);
        follow_mark(&mut self.saved, marks[1], history, cols);
        follow_marks(&mut self.pictures.places, &marks[3..], dropped, cols);
        self.trim_history();
    }

    /// Moves rows from the top of the screen to the scrollback until it has `count`.
    fn put_away(&mut self, count: usize) {
        while self.history.len() < count
            && let Some(line) = self.screen.pop_front()
        {
            self.history.push(&line);
        }
    }

    /// Fills the screen up after its lines were wrapped. Rows that are still empty below the cursor, which is in `row` from
    /// the first one of the scrollback, make room before anything goes to the scrollback. The first `top` rows stay there.
    fn make_room(&mut self, row: usize, top: usize) {
        while self.history.len().saturating_add(self.screen.len()) > row.saturating_add(1)
            && self.history.len() > top
            && self.screen.back().is_some_and(Line::is_unused)
            && let Some(line) = self.history.take_last(self.cols)
        {
            self.screen.pop_back();
            self.screen.push_front(line);
        }
        while self.screen.len() < self.rows {
            self.screen.push_back(Line::blank(self.cols));
        }
    }

    /// Changes the number of rows. The cursor stays on its text: rows come back from the scrollback at the top, and
    /// only as many go there as it takes to keep the cursor on the screen. None comes back if the scrollback stays.
    fn set_rows(&mut self, rows: usize) {
        self.straighten();
        while !self.scrollback_stays
            && self.screen.len() < rows
            && let Some(line) = self.history.take_last(self.cols)
        {
            self.screen.push_front(line);
            self.cursor.row += 1;
            self.saved.row += 1;
        }
        while self.screen.len() < rows {
            self.screen.push_back(Line::blank(self.cols));
        }
        let up = (self.cursor.row + 1).saturating_sub(rows);
        for _ in 0..up {
            if let Some(line) = self.screen.pop_front() {
                self.history.push(&line);
            }
        }
        self.screen.truncate(rows);
        self.rows = rows;
        self.cursor.row -= up;
        self.saved.row = self.saved.row.saturating_sub(up).min(rows - 1);
        self.trim_history();
    }

    fn clamp_cursors(&mut self) {
        clamp(&mut self.cursor, self.cols, self.rows);
        clamp(&mut self.saved, self.cols, self.rows);
    }

    /// Fills the visible rows with `ch`.
    pub(crate) fn fill(&mut self, ch: char) {
        for row in 0..self.rows {
            self.line(row).fill(ch);
        }
    }
}
