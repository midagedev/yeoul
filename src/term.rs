//! What the text, controls and sequences do.

use crate::cell::Pen;
use crate::grid::{Charset, Cursor, Grid};
use crate::modes::Modes;
use crate::parser::{Actions, Params, Parser};
use crate::row::Row;
use crate::sgr;
use crate::width::char_width;

/// A wide character has to fit in a row.
const MIN_COLS: usize = 2;
const TAB: usize = 8;

/// A terminal: feed it bytes, read the screen.
#[derive(Clone, Debug)]
pub struct Term {
    parser: Parser,
    screen: Screen,
}

/// Everything but the parser, so that the parser can call into it.
#[derive(Clone, Debug)]
struct Screen {
    cols: usize,
    rows: usize,
    main: Grid,
    alt: Grid,
    modes: Modes,
    /// The scroll region: rows `top..bottom`.
    top: usize,
    bottom: usize,
    /// One per column: whether there is a tab stop.
    tabs: Vec<bool>,
    /// The character that REP repeats.
    last_printed: Option<char>,
}

impl Term {
    /// A terminal of `cols` by `rows` that keeps up to `scrollback` rows. It has at least 2 columns and 1 row.
    #[must_use]
    pub fn new(cols: usize, rows: usize, scrollback: usize) -> Term {
        let cols = cols.max(MIN_COLS);
        let rows = rows.max(1);
        Term {
            parser: Parser::new(),
            screen: Screen {
                cols,
                rows,
                main: Grid::new(cols, rows, scrollback),
                alt: Grid::new(cols, rows, 0),
                modes: Modes::default(),
                top: 0,
                bottom: rows,
                tabs: (0..cols).map(is_default_tab).collect(),
                last_printed: None,
            },
        }
    }

    /// Applies `bytes`. The result is the same however the input is cut into calls.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.feed(&mut self.screen, bytes);
    }

    /// Changes the size. Long lines of the main screen wrap anew, and the scroll region becomes the whole screen.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.screen.resize(cols.max(MIN_COLS), rows.max(1));
    }

    /// The number of columns.
    #[must_use]
    pub fn cols(&self) -> usize {
        self.screen.cols
    }

    /// The number of visible rows.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.screen.rows
    }

    /// The modes.
    #[must_use]
    pub fn modes(&self) -> &Modes {
        &self.screen.modes
    }

    /// The scroll region: its first row, and the row after its last one.
    #[must_use]
    pub fn scroll_region(&self) -> (usize, usize) {
        (self.screen.top, self.screen.bottom)
    }

    /// Whether there is a tab stop at `col`.
    #[must_use]
    pub fn is_tab_stop(&self, col: usize) -> bool {
        self.screen.tabs.get(col).copied().unwrap_or(false)
    }

    /// The screen that is shown.
    #[must_use]
    pub fn grid(&self) -> &Grid {
        if self.screen.modes.alt_screen {
            &self.screen.alt
        } else {
            &self.screen.main
        }
    }

    /// The main screen, shown or not. Only this one has scrollback.
    #[must_use]
    pub fn main_grid(&self) -> &Grid {
        &self.screen.main
    }

    /// The cursor of the screen that is shown.
    #[must_use]
    pub fn cursor(&self) -> &Cursor {
        self.grid().cursor()
    }

    /// A row of the screen that is shown: `0..rows` are visible, `-1` is the newest one in the scrollback.
    #[must_use]
    pub fn row(&self, line: isize) -> Option<&Row> {
        self.grid().row(line)
    }

    /// The visible rows as text, each ending in a line feed.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::new();
        for line in 0..self.rows() {
            if let Some(row) = isize::try_from(line).ok().and_then(|line| self.row(line)) {
                text.push_str(&row.text());
            }
            text.push('\n');
        }
        text
    }
}

fn is_default_tab(col: usize) -> bool {
    col.is_multiple_of(TAB)
}

/// DEC Special Graphics for the codes `_` to `~`.
fn line_drawing(byte: u8) -> char {
    const GLYPHS: [char; 32] = [
        ' ', '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻',
        '─', '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
    ];
    if (b'_'..=b'~').contains(&byte) {
        GLYPHS[usize::from(byte - b'_')]
    } else {
        char::from(byte)
    }
}

impl Screen {
    fn grid(&mut self) -> &mut Grid {
        if self.modes.alt_screen {
            &mut self.alt
        } else {
            &mut self.main
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.grid().cursor
    }

    /// The pen that erased cells get.
    fn eraser(&mut self) -> Pen {
        self.cursor().pen.erased()
    }

    fn resize(&mut self, cols: usize, rows: usize) {
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.main.resize_reflow(cols, rows);
        self.alt.resize_plain(cols, rows);
        self.tabs.truncate(cols);
        for col in self.tabs.len()..cols {
            self.tabs.push(is_default_tab(col));
        }
        self.cols = cols;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows;
    }

    // Movement.

    /// Moves the cursor, which also cancels a pending wrap.
    fn move_to(&mut self, row: usize, col: usize) {
        let (last_row, last_col) = (self.rows - 1, self.cols - 1);
        let cursor = self.cursor();
        cursor.row = row.min(last_row);
        cursor.col = col.min(last_col);
        cursor.pending_wrap = false;
    }

    /// Moves to a row counted as origin mode says.
    fn address(&mut self, row: usize, col: usize) {
        if self.modes.origin {
            self.move_to((self.top + row).min(self.bottom - 1), col);
        } else {
            self.move_to(row, col);
        }
    }

    fn up(&mut self, count: usize) {
        let Cursor { row, col, .. } = *self.cursor();
        let stop = if row >= self.top { self.top } else { 0 };
        self.move_to(row.saturating_sub(count).max(stop), col);
    }

    fn down(&mut self, count: usize) {
        let Cursor { row, col, .. } = *self.cursor();
        let stop = if row < self.bottom {
            self.bottom
        } else {
            self.rows
        };
        self.move_to((row + count).min(stop - 1), col);
    }

    fn carriage_return(&mut self) {
        let row = self.cursor().row;
        self.move_to(row, 0);
    }

    /// IND: down one row, scrolling at the bottom margin.
    fn index(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if row + 1 == self.bottom {
            self.scroll_up(self.top, 1);
            self.cursor().pending_wrap = false;
        } else {
            self.move_to(row + 1, col);
        }
    }

    /// RI: up one row, scrolling at the top margin.
    fn reverse_index(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if row == self.top {
            self.scroll_down(self.top, 1);
            self.cursor().pending_wrap = false;
        } else {
            self.move_to(row.saturating_sub(1), col);
        }
    }

    fn line_feed(&mut self) {
        self.index();
        if self.modes.linefeed_newline {
            self.carriage_return();
        }
    }

    fn tab_forward(&mut self, count: usize) {
        for _ in 0..count.min(self.cols) {
            let col = self.cursor().col;
            if col + 1 == self.cols {
                // Already at the end: a pending wrap stays, as on a VT510 and in xterm.
                return;
            }
            let next = (col + 1..self.cols - 1).find(|&col| self.tabs[col]);
            self.cursor().col = next.unwrap_or(self.cols - 1);
        }
    }

    fn tab_back(&mut self, count: usize) {
        let Cursor { row, mut col, .. } = *self.cursor();
        for _ in 0..count.min(self.cols) {
            col = (0..col).rev().find(|&col| self.tabs[col]).unwrap_or(0);
        }
        self.move_to(row, col);
    }

    // Scrolling and erasing.

    fn scroll_up(&mut self, top: usize, count: usize) {
        let (bottom, pen) = (self.bottom, self.eraser());
        self.grid().scroll_up(top, bottom, count, pen);
    }

    fn scroll_down(&mut self, top: usize, count: usize) {
        let (bottom, pen) = (self.bottom, self.eraser());
        self.grid().scroll_down(top, bottom, count, pen);
    }

    /// IL and DL: only between the margins, and the cursor goes to the first column.
    fn change_lines(&mut self, count: usize, insert: bool) {
        let row = self.cursor().row;
        if row < self.top || row >= self.bottom {
            return;
        }
        if insert {
            self.scroll_down(row, count);
        } else {
            // Not `scroll_up`: deleted lines are gone, also from the top of the screen.
            let (bottom, pen) = (self.bottom, self.eraser());
            self.grid().delete_rows(row, bottom, count, pen);
        }
        self.carriage_return();
    }

    fn erase_in_line(&mut self, what: u16) {
        let (cols, pen) = (self.cols, self.eraser());
        let col = self.cursor().col;
        let (start, end) = match what {
            0 => (col, cols),
            1 => (0, col + 1),
            2 => (0, cols),
            _ => return,
        };
        self.cursor().pending_wrap = false;
        self.grid().cursor_line().erase(start, end, pen);
    }

    fn erase_in_display(&mut self, what: u16) {
        let (rows, pen) = (self.rows, self.eraser());
        let row = self.cursor().row;
        match what {
            0 => {
                self.erase_in_line(0);
                self.grid().clear_rows(row + 1, rows, pen);
            }
            1 => {
                self.erase_in_line(1);
                self.grid().clear_rows(0, row, pen);
            }
            2 => {
                self.cursor().pending_wrap = false;
                self.grid().clear_to_history(pen);
            }
            3 => self.grid().clear_history(),
            _ => {}
        }
    }

    /// ICH, DCH and ECH.
    fn change_characters(&mut self, last: u8, count: usize) {
        let pen = self.eraser();
        let col = self.cursor().col;
        self.cursor().pending_wrap = false;
        let line = self.grid().cursor_line();
        match last {
            b'@' => line.insert(col, count, pen),
            b'P' => line.delete(col, count, pen),
            _ => line.erase(col, col + count, pen),
        }
    }

    // Printing.

    /// Goes on at the start of the next row, and notes that the text does.
    fn wrap(&mut self) {
        self.grid().cursor_line().wrapped = true;
        self.index();
        self.carriage_return();
    }

    fn charset(&mut self) -> Charset {
        let cursor = self.cursor();
        let index = cursor.single_shift.take().unwrap_or(cursor.active_charset);
        cursor.charsets[index]
    }

    /// Puts `ch` at the cursor and moves on. `width` is not 0.
    fn put(&mut self, ch: char, width: usize) {
        self.last_printed = Some(ch);
        if self.cursor().pending_wrap && self.modes.autowrap {
            self.wrap();
        }
        let cols = self.cols;
        if self.cursor().col + width > cols {
            if !self.modes.autowrap {
                self.cursor().pending_wrap = true;
                return;
            }
            let pen = self.cursor().pen;
            let line = self.grid().cursor_line();
            line.put(cols - 1, ' ', pen, 1);
            line.pushed_wide = true;
            self.wrap();
        }
        let insert = self.modes.insert;
        let Cursor { col, pen, .. } = *self.cursor();
        let line = self.grid().cursor_line();
        if insert {
            line.insert(col, width, pen);
        }
        line.put(col, ch, pen, width);
        self.advance(width);
    }

    fn advance(&mut self, width: usize) {
        let cols = self.cols;
        let cursor = self.cursor();
        if cursor.col + width < cols {
            cursor.col += width;
        } else {
            cursor.col = cols - 1;
            cursor.pending_wrap = true;
        }
    }

    fn put_or_stack(&mut self, ch: char) {
        match char_width(ch) {
            0 => self.stack(ch),
            width => self.put(ch, width),
        }
    }

    /// Stacks a zero-width character on the one before the cursor.
    fn stack(&mut self, mark: char) {
        self.last_printed = Some(mark);
        let Cursor {
            col, pending_wrap, ..
        } = *self.cursor();
        let col = if pending_wrap {
            col
        } else {
            col.saturating_sub(1)
        };
        self.grid().cursor_line().mark(col, mark);
    }

    // State.

    fn save_cursor(&mut self) {
        let origin = self.modes.origin;
        let grid = self.grid();
        grid.saved = grid.cursor;
        grid.saved_origin = origin;
    }

    fn restore_cursor(&mut self) {
        let (top, bottom) = (self.top, self.bottom);
        let grid = self.grid();
        grid.cursor = grid.saved;
        let origin = grid.saved_origin;
        if origin {
            grid.cursor.row = grid.cursor.row.clamp(top, bottom - 1);
        }
        self.modes.origin = origin;
    }

    /// Shows the other screen. The cursor is one for both, as in xterm.
    fn swap(&mut self) {
        let cursor = *self.cursor();
        self.modes.alt_screen = !self.modes.alt_screen;
        *self.cursor() = cursor;
    }

    fn enter_alt(&mut self) {
        if !self.modes.alt_screen {
            self.save_cursor();
            self.swap();
            let (rows, pen) = (self.rows, self.eraser());
            self.alt.clear_rows(0, rows, pen);
        }
    }

    fn leave_alt(&mut self) {
        if self.modes.alt_screen {
            self.swap();
            self.restore_cursor();
        }
    }

    fn private_mode(&mut self, mode: u16, on: bool) {
        match mode {
            1 => self.modes.application_cursor = on,
            6 => {
                self.modes.origin = on;
                self.address(0, 0);
            }
            7 => self.modes.autowrap = on,
            25 => self.modes.cursor_visible = on,
            47 if on != self.modes.alt_screen => self.swap(),
            1000 | 1002 | 1003 => {
                if on {
                    self.modes.mouse_click = false;
                    self.modes.mouse_drag = false;
                    self.modes.mouse_motion = false;
                }
                match mode {
                    1000 => self.modes.mouse_click = on,
                    1002 => self.modes.mouse_drag = on,
                    _ => self.modes.mouse_motion = on,
                }
            }
            1004 => self.modes.focus_reporting = on,
            1005 => {
                self.modes.mouse_utf8 = on;
                self.modes.mouse_sgr = self.modes.mouse_sgr && !on;
            }
            1006 => {
                self.modes.mouse_sgr = on;
                self.modes.mouse_utf8 = self.modes.mouse_utf8 && !on;
            }
            1007 => self.modes.alternate_scroll = on,
            1047 if on != self.modes.alt_screen => {
                if !on {
                    let (rows, pen) = (self.rows, self.eraser());
                    self.alt.clear_rows(0, rows, pen);
                }
                self.swap();
            }
            1048 if on => self.save_cursor(),
            1048 => self.restore_cursor(),
            1049 if on => self.enter_alt(),
            1049 => self.leave_alt(),
            2004 => self.modes.bracketed_paste = on,
            _ => {}
        }
    }

    fn margins(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(self.rows);
        if top < bottom {
            self.top = top - 1;
            self.bottom = bottom;
            self.address(0, 0);
        }
    }

    fn kitty(&mut self, private: u8, params: &Params) {
        // Five flags are defined.
        let flags = (params.get(0) & 0x1f) as u8;
        let pops = params.at_least_1(0);
        let grid = self.grid();
        match private {
            b'>' => grid.kitty_push(flags),
            b'<' => grid.kitty_pop(pops),
            b'=' => {
                let now = grid.kitty_keyboard();
                match params.get(1) {
                    0 | 1 => grid.kitty_set(flags),
                    2 => grid.kitty_set(now | flags),
                    3 => grid.kitty_set(now & !flags),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// RIS.
    fn reset(&mut self) {
        let fresh = Term::new(self.cols, self.rows, self.main.max_history());
        *self = fresh.screen;
    }

    /// DECALN.
    fn alignment_pattern(&mut self) {
        self.top = 0;
        self.bottom = self.rows;
        self.move_to(0, 0);
        self.grid().fill('E');
    }

    fn plain_csi(&mut self, params: &Params, last: u8) {
        let count = params.at_least_1(0);
        let Cursor { row, col, .. } = *self.cursor();
        match last {
            b'@' | b'P' | b'X' => self.change_characters(last, count),
            b'A' => self.up(count),
            b'B' => self.down(count),
            b'C' | b'a' => self.move_to(row, col + count),
            b'D' => self.move_to(row, col.saturating_sub(count)),
            b'E' => {
                self.down(count);
                self.carriage_return();
            }
            b'F' => {
                self.up(count);
                self.carriage_return();
            }
            b'G' | b'`' => self.move_to(row, count - 1),
            b'H' | b'f' => self.address(count - 1, params.at_least_1(1) - 1),
            b'I' => self.tab_forward(count),
            b'J' => self.erase_in_display(params.get(0)),
            b'K' => self.erase_in_line(params.get(0)),
            b'L' => self.change_lines(count, true),
            b'M' => self.change_lines(count, false),
            b'S' => self.scroll_up(self.top, count),
            // With five parameters this is xterm's highlight tracking.
            b'T' if params.len() < 5 => self.scroll_down(self.top, count),
            b'Z' => self.tab_back(count),
            b'b' => {
                if let Some(ch) = self.last_printed {
                    for _ in 0..count {
                        self.put_or_stack(ch);
                    }
                }
            }
            b'd' => self.address(count - 1, col),
            b'e' => {
                // Origin mode keeps the cursor between the margins.
                let end = if self.modes.origin {
                    self.bottom
                } else {
                    self.rows
                };
                self.move_to((row + count).min(end - 1), col);
            }
            b'g' => match params.get(0) {
                0 => self.tabs[col] = false,
                3 => self.tabs.fill(false),
                _ => {}
            },
            b'h' | b'l' => {
                for index in 0..params.len() {
                    match params.get(index) {
                        4 => self.modes.insert = last == b'h',
                        20 => self.modes.linefeed_newline = last == b'h',
                        _ => {}
                    }
                }
            }
            b'm' => sgr::apply(&mut self.cursor().pen, params),
            b'r' => {
                let bottom = match params.get(1) {
                    0 => self.rows,
                    bottom => usize::from(bottom),
                };
                self.margins(count, bottom);
            }
            b's' => self.save_cursor(),
            b'u' => self.restore_cursor(),
            _ => {}
        }
    }
}

impl Actions for Screen {
    fn print_ascii(&mut self, text: &[u8]) {
        let mut at = 0;
        while at < text.len() {
            let Cursor {
                col,
                pen,
                pending_wrap,
                single_shift,
                active_charset,
                charsets,
                ..
            } = *self.cursor();
            let plain = !pending_wrap
                && !self.modes.insert
                && single_shift.is_none()
                && charsets[active_charset] == Charset::Ascii;
            if plain {
                let run = (text.len() - at).min(self.cols - col);
                let part = &text[at..at + run];
                self.grid().cursor_line().put_ascii(col, part, pen);
                self.advance(run);
                self.last_printed = Some(char::from(part[run - 1]));
                at += run;
            } else {
                let ch = match self.charset() {
                    Charset::Ascii => char::from(text[at]),
                    Charset::LineDrawing => line_drawing(text[at]),
                };
                self.put(ch, 1);
                at += 1;
            }
        }
    }

    fn print(&mut self, ch: char) {
        // C1 controls mean nothing in UTF-8 text.
        if ch >= '\u{a0}' {
            self.cursor().single_shift = None;
            self.put_or_stack(ch);
        }
    }

    fn control(&mut self, byte: u8) {
        match byte {
            0x08 => {
                let Cursor { row, col, .. } = *self.cursor();
                self.move_to(row, col.saturating_sub(1));
            }
            0x09 => self.tab_forward(1),
            0x0a..=0x0c => self.line_feed(),
            0x0d => self.carriage_return(),
            0x0e => self.cursor().active_charset = 1,
            0x0f => self.cursor().active_charset = 0,
            _ => {}
        }
    }

    fn escape(&mut self, intermediates: &[u8], last: u8) {
        match (intermediates, last) {
            ([], b'7') => self.save_cursor(),
            ([], b'8') => self.restore_cursor(),
            ([], b'=') => self.modes.application_keypad = true,
            ([], b'>') => self.modes.application_keypad = false,
            ([], b'D') => self.index(),
            ([], b'E') => {
                self.index();
                self.carriage_return();
            }
            ([], b'H') => {
                let col = self.cursor().col;
                self.tabs[col] = true;
            }
            ([], b'M') => self.reverse_index(),
            ([], b'N') => self.cursor().single_shift = Some(2),
            ([], b'O') => self.cursor().single_shift = Some(3),
            ([], b'c') => self.reset(),
            ([], b'n') => self.cursor().active_charset = 2,
            ([], b'o') => self.cursor().active_charset = 3,
            ([b'#'], b'8') => self.alignment_pattern(),
            ([slot @ b'('..=b'+', rest @ ..], _) => {
                let set = if rest.is_empty() && last == b'0' {
                    Charset::LineDrawing
                } else {
                    Charset::Ascii
                };
                self.cursor().charsets[usize::from(slot - b'(')] = set;
            }
            _ => {}
        }
    }

    fn csi(&mut self, private: u8, params: &Params, intermediates: &[u8], last: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match (private, last) {
            (0, _) => self.plain_csi(params, last),
            (b'?', b'h' | b'l') => {
                for index in 0..params.len() {
                    self.private_mode(params.get(index), last == b'h');
                }
            }
            (b'?', b'W') if params.get(0) == 5 => {
                for (col, stop) in self.tabs.iter_mut().enumerate() {
                    *stop = is_default_tab(col);
                }
            }
            (b'<' | b'=' | b'>', b'u') => self.kitty(private, params),
            _ => {}
        }
    }
}
