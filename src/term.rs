//! What the text, controls and sequences do.

mod graphics;

use crate::base64;
use crate::cell::{Attrs, Style};
use crate::cluster::{self, Class, Cluster};
use crate::color::{self, Colors, Slot};
use crate::event::Event;
use crate::grid::{Charset, Cursor, Grid};
use crate::image::{Pictures, Placement};
use crate::link::{self, Hyperlink, LinkId, Links, Request, Used};
use crate::modes::{CursorShape, CursorStyle, Modes};
use crate::parser::{Actions, Params, Parser};
use crate::row::Row;
use crate::sgr;
use crate::utf8;
use crate::width::char_width;
use graphics::Graphics;
use std::ops::Range;

/// A wide character has to fit in a row.
const MIN_COLS: usize = 2;
/// The most rows and columns. No machine has the memory for that many, and sums of a few of them are still numbers.
const MAX_SIDE: usize = (1 << 31) - 1;
const TAB: usize = 8;
/// Longest title in bytes. The rest is cut off.
const MAX_TITLE: usize = 1024;
/// How many titles CSI 22 t can put aside. The oldest goes when there are more.
const MAX_TITLE_STACK: usize = 64;
/// How many questions of one string are answered. That is enough to ask for the whole palette at once.
const MAX_ANSWERS: usize = 256;
const MAX_HOST_NAME: usize = 256;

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
    /// Its columns are `left..right`. That is all of them without DECLRMM.
    left: usize,
    right: usize,
    /// DECSACE: whether DECCARA and DECRARA change a rectangle, and not the text from one place to another.
    rectangles: bool,
    /// One per column: whether there is a tab stop.
    tabs: Vec<bool>,
    /// The character that REP repeats.
    last_printed: Option<char>,
    /// What the next character may join under mode 2027. Whatever could have moved the cursor ends it.
    cluster: Option<Cluster>,
    cursor_style: Option<CursorStyle>,
    title: String,
    title_stack: Vec<String>,
    links: Links,
    /// The colours that the program has set.
    colors: Colors,
    host: Host,
    graphics: Graphics,
    /// The modes that XTSAVE put aside, each once.
    saved_modes: Vec<(u16, bool)>,
    /// What this call of `feed` has to return.
    events: Vec<Event>,
}

/// What the host said about itself.
#[derive(Clone, Debug, Default)]
struct Host {
    name: String,
    colors: Colors,
    /// Whether its background is dark, if it said so.
    dark: Option<bool>,
}

/// What a program is told of the host's colours, by itself or when it asks.
fn color_scheme(dark: bool) -> &'static str {
    if dark { "\x1b[?997;1n" } else { "\x1b[?997;2n" }
}

impl Term {
    /// A terminal of `cols` by `rows` that keeps up to `scrollback` rows. It has at least 2 columns and 1 row,
    /// and at most 2³¹ - 1 of either.
    #[must_use]
    pub fn new(cols: usize, rows: usize, scrollback: usize) -> Term {
        let (cols, rows) = (cols.clamp(MIN_COLS, MAX_SIDE), rows.clamp(1, MAX_SIDE));
        let mut tabs = Vec::new();
        fit_tabs(&mut tabs, cols);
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
                left: 0,
                right: cols,
                rectangles: false,
                tabs,
                last_printed: None,
                cluster: None,
                cursor_style: None,
                title: String::new(),
                title_stack: Vec::new(),
                links: Links::default(),
                colors: Colors::default(),
                host: Host::default(),
                graphics: Graphics::default(),
                saved_modes: Vec::new(),
                events: Vec::new(),
            },
        }
    }

    /// Applies `bytes`, and returns what they ask of the host. The screen and the events, taken together, are the same
    /// however the input is cut into calls.
    ///
    /// Nothing is kept for a later call. There is at most one event for each byte, and a title is at most 1024 bytes.
    /// What [`Event::Copy`] has is at most 768 KiB.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        self.parser.feed(&mut self.screen, bytes);
        std::mem::take(&mut self.screen.events)
    }

    /// Changes the size. Long lines of the main screen wrap anew, and the scroll region becomes the whole screen.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let (cols, rows) = (cols.clamp(MIN_COLS, MAX_SIDE), rows.clamp(1, MAX_SIDE));
        self.screen.resize(cols, rows);
    }

    /// Changes how many rows of scrollback are kept. If there are more, the oldest go.
    pub fn set_scrollback(&mut self, scrollback: usize) {
        self.screen.main.set_max_history(scrollback);
    }

    /// Sets whether the scrollback stays as it is when the size changes. As it is at the start, a larger screen takes rows
    /// back from it, and there is more to see. A host whose programs run in a console of Windows (`ConPTY`) wants them to
    /// stay: the console knows only the screen, and draws it anew from the first row after each change, over whatever has
    /// come back. A row that the end of the scrollback and the start of the screen share after wrapping counts as scrollback.
    /// Lines wrap as they do in that console, where the cell of the cursor is text too: a cursor right after a line that
    /// fills its row goes to the next one.
    pub fn set_scrollback_stays(&mut self, stays: bool) {
        self.screen.main.set_scrollback_stays(stays);
    }

    /// Sets the name and version that the terminal gives a program that asks for them (XTVERSION), such as
    /// `Example(1.2)`. Without a name there is no answer. Control characters are left out, and at most 256 bytes count.
    pub fn set_host_name(&mut self, name: &str) {
        self.screen.host.name = clean(name, MAX_HOST_NAME);
    }

    /// Sets the colours that the host draws with, for programs that ask for them (OSC 4 and 10 to 12). A question about
    /// a colour that neither the host nor the program has set gets no answer.
    pub fn set_host_colors(&mut self, colors: Colors) {
        self.screen.host.colors = colors;
    }

    /// Sets whether the host's colours are light on dark, for programs that ask (`CSI ? 996 n`); before that there is no
    /// answer. If this is a change and the program wants to hear of it (mode 2031), the text to send to it is returned.
    /// Set the colours first, as programs ask for them then.
    #[must_use = "a program that asked for it has to be told"]
    pub fn set_host_dark(&mut self, dark: bool) -> Option<&'static str> {
        let before = self.screen.host.dark.replace(dark);
        (before != Some(dark) && self.modes().color_scheme_reports).then(|| color_scheme(dark))
    }

    /// Has the terminal keep pictures, at most `bytes` of them on both screens together, and tell programs that it shows
    /// them. The host draws what [`Term::pictures`] has. With 0, as at the start, it knows no pictures, and the strings
    /// that have one are skipped.
    pub fn set_image_limit(&mut self, bytes: usize) {
        self.parser.pictures = bytes > 0;
        self.screen.set_image_limit(bytes);
    }

    /// Sets the size of a cell in pixels, which says how many cells a picture takes. Programs that ask for it get it too.
    /// Those on the screen stay as many cells large as they are. A side of 0 takes back what was set.
    pub fn set_cell_size(&mut self, width: u16, height: u16) {
        self.screen.graphics.cell = (width > 0 && height > 0).then_some((width, height));
    }

    /// The pictures in these lines of the screen that is shown, which count as in [`Term::row`]. Each one is drawn over
    /// those before it. A picture that a program shows with characters (U+10EEEE) is here in pieces of one row, and the
    /// host shouldn't draw those characters.
    ///
    /// The pictures themselves are shared, not copied.
    #[must_use]
    pub fn pictures(&self, lines: Range<isize>) -> Vec<Placement> {
        self.screen.pictures(lines)
    }

    /// How many bytes the pictures of both screens have.
    #[must_use]
    pub fn image_bytes(&self) -> usize {
        self.screen.image_bytes()
    }

    /// The colour to draw `slot` with: the one that the program has set, or else the host's.
    #[must_use]
    pub fn color(&self, slot: Slot) -> Option<(u8, u8, u8)> {
        self.screen.color(slot)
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

    /// The window title that the program set, or an empty string.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.screen.title
    }

    /// How the cursor should look, or `None` if that is up to the host.
    #[must_use]
    pub fn cursor_style(&self) -> Option<CursorStyle> {
        self.screen.cursor_style
    }

    /// The hyperlink of a cell or a cursor's pen, as it is now.
    #[must_use]
    pub fn hyperlink(&self, link: LinkId) -> Option<&Hyperlink> {
        self.screen.links.get(link)
    }

    /// The scroll region: its first row, and the row after its last one.
    #[must_use]
    pub fn scroll_region(&self) -> (usize, usize) {
        (self.screen.top, self.screen.bottom)
    }

    /// The left and right margins: the first column of the scroll region, and the one after its last one.
    #[must_use]
    pub fn side_margins(&self) -> (usize, usize) {
        (self.screen.left, self.screen.right)
    }

    /// Whether there is a tab stop at `col`.
    #[must_use]
    pub fn is_tab_stop(&self, col: usize) -> bool {
        self.screen.tabs.get(col).copied().unwrap_or(false)
    }

    /// The screen that is shown.
    #[must_use]
    pub fn grid(&self) -> &Grid {
        self.screen.grid()
    }

    /// The main screen, shown or not. Only this one has scrollback.
    #[must_use]
    pub fn main_grid(&self) -> &Grid {
        &self.screen.main
    }

    /// The alternate screen, shown or not.
    #[must_use]
    pub fn alt_grid(&self) -> &Grid {
        &self.screen.alt
    }

    /// The cursor of the screen that is shown.
    #[must_use]
    pub fn cursor(&self) -> &Cursor {
        self.grid().cursor()
    }

    /// A row of the screen that is shown: `0..rows` are visible, `-1` is the newest one in the scrollback.
    #[must_use]
    pub fn row(&self, line: isize) -> Option<Row<'_>> {
        self.grid().row(line)
    }

    /// The visible rows as text, each ending in a line feed.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::new();
        for line in 0..self.rows() {
            if let Some(row) = isize::try_from(line).ok().and_then(|line| self.row(line)) {
                row.push_text(&mut text);
            }
            text.push('\n');
        }
        text
    }
}

/// The bytes of `one`, again and again.
fn copies(one: &[u8]) -> [u8; 256] {
    let mut out = [0; 256];
    for at in 0..256 {
        out[at] = one[at % one.len()];
    }
    out
}

/// The line that `bytes` start with and what comes after its CR and LF, if it is nothing but printable ASCII in at most
/// `cols` columns.
#[inline]
fn whole_line(bytes: &[u8], cols: usize) -> Option<(&[u8], &[u8])> {
    let len = utf8::ascii_run(&bytes[..bytes.len().min(cols)]);
    let (text, after) = bytes.split_at(len);
    match after {
        [b'\r', b'\n', more @ ..] => Some((text, more)),
        _ => None,
    }
}

/// Gives new columns the tab stops that a terminal starts with.
fn fit_tabs(tabs: &mut Vec<bool>, cols: usize) {
    tabs.truncate(cols);
    for col in tabs.len()..cols {
        tabs.push(col.is_multiple_of(TAB));
    }
}

/// DEC Special Graphics for the codes `_` to `~`.
fn line_drawing(byte: u8) -> char {
    const GLYPHS: [char; 32] = [
        ' ', '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻',
        '─', '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
    ];
    match byte {
        b'_'..=b'~' => GLYPHS[usize::from(byte - b'_')],
        _ => char::from(byte),
    }
}

/// The character that the code of an ASCII character stands for in `set`. Others stay.
fn in_set(set: Charset, ch: char) -> char {
    match set {
        Charset::LineDrawing if ch.is_ascii() => line_drawing(ch as u8),
        Charset::British if ch == '#' => '£',
        _ => ch,
    }
}

/// Rows `top..bottom` and columns `left..right`, of each at least one.
struct Area {
    top: usize,
    left: usize,
    bottom: usize,
    right: usize,
}

impl Screen {
    /// The screen that is shown.
    fn grid(&self) -> &Grid {
        if self.modes.alt_screen {
            &self.alt
        } else {
            &self.main
        }
    }

    fn grid_mut(&mut self) -> &mut Grid {
        if self.modes.alt_screen {
            &mut self.alt
        } else {
            &mut self.main
        }
    }

    fn cursor(&self) -> &Cursor {
        &self.grid().cursor
    }

    fn cursor_mut(&mut self) -> &mut Cursor {
        &mut self.grid_mut().cursor
    }

    /// The style that erased cells get.
    fn eraser(&self) -> Style {
        self.cursor().pen.erased()
    }

    fn resize(&mut self, cols: usize, rows: usize) {
        if cols == self.cols && rows == self.rows {
            return;
        }
        self.main.resize_reflow(cols, rows);
        self.alt.resize_plain(cols, rows);
        fit_tabs(&mut self.tabs, cols);
        self.cols = cols;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows;
        self.left = 0;
        self.right = cols;
        self.cluster = None;
    }

    // Margins.

    /// Whether the scroll region has only some of the columns.
    #[inline]
    fn is_split(&self) -> bool {
        self.left > 0 || self.right < self.cols
    }

    /// The column after the last one that text from the cursor on can reach.
    #[inline]
    fn end(&self) -> usize {
        if !self.is_split() {
            return self.cols;
        }
        let Cursor { row, col, .. } = *self.cursor();
        if col < self.right && row >= self.top && row < self.bottom {
            self.right
        } else {
            self.cols
        }
    }

    /// The column where CR goes.
    #[inline]
    fn start(&self) -> usize {
        if !self.is_split() {
            return 0;
        }
        let Cursor { row, col, .. } = *self.cursor();
        if col >= self.left && row >= self.top && row < self.bottom {
            self.left
        } else {
            0
        }
    }

    /// Ends a pending wrap where a margin no longer is.
    fn check_pending_wrap(&mut self) {
        if self.cursor().pending_wrap && self.cursor().col + 1 != self.end() {
            self.cursor_mut().pending_wrap = false;
        }
    }

    /// Takes the left and right margins back to the edges of the page.
    fn reset_sides(&mut self) {
        self.left = 0;
        self.right = self.cols;
        self.check_pending_wrap();
    }

    /// DECSLRM. Both columns count from 1.
    fn set_sides(&mut self, left: usize, right: usize) {
        if left < right && right <= self.cols {
            self.left = left - 1;
            self.right = right;
            self.address(0, 0);
        }
    }

    // Movement.

    /// Moves the cursor, which also cancels a pending wrap.
    fn move_to(&mut self, row: usize, col: usize) {
        let (last_row, last_col) = (self.rows - 1, self.cols - 1);
        let cursor = self.cursor_mut();
        cursor.row = row.min(last_row);
        cursor.col = col.min(last_col);
        cursor.pending_wrap = false;
    }

    /// The row that is meant by `row`, which counts as origin mode says.
    fn addressed_row(&self, row: usize) -> usize {
        if self.modes.origin {
            (self.top + row).min(self.bottom - 1)
        } else {
            row
        }
    }

    /// The same for a column.
    fn addressed_col(&self, col: usize) -> usize {
        if self.modes.origin {
            (self.left + col).min(self.right - 1)
        } else {
            col
        }
    }

    fn address(&mut self, row: usize, col: usize) {
        self.move_to(self.addressed_row(row), self.addressed_col(col));
    }

    /// CUF: the right margin stops it, unless it is beyond already.
    fn forward(&mut self, count: usize) {
        let Cursor { row, col, .. } = *self.cursor();
        let end = if col < self.right {
            self.right
        } else {
            self.cols
        };
        self.move_to(row, (col + count).min(end - 1));
    }

    /// CUB: the left margin stops it, unless it is beyond already.
    fn back(&mut self, count: usize) {
        let Cursor { row, col, .. } = *self.cursor();
        let stop = if col >= self.left { self.left } else { 0 };
        self.move_to(row, col.saturating_sub(count).max(stop));
    }

    /// BS: like CUB, but above and below the scroll region there is no margin.
    fn backspace(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if col == self.left && (row < self.top || row >= self.bottom) {
            self.move_to(row, col.saturating_sub(1));
        } else {
            self.back(1);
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
        let start = self.start();
        let cursor = self.cursor_mut();
        cursor.col = start;
        cursor.pending_wrap = false;
    }

    /// IND: down one row, scrolling at the bottom margin.
    #[inline]
    fn index(&mut self) {
        let (top, bottom, last) = (self.top, self.bottom, self.rows - 1);
        let split = self.is_split();
        // Once, as this runs for each line.
        let grid = self.grid_mut();
        grid.cursor.pending_wrap = false;
        let row = grid.cursor.row;
        if row + 1 != bottom {
            grid.cursor.row = (row + 1).min(last);
        } else if split {
            self.scroll_columns(top, 1, true);
        } else {
            let style = grid.cursor.pen.erased();
            grid.scroll_up(top, bottom, 1, style);
        }
    }

    /// RI: up one row, scrolling at the top margin.
    fn reverse_index(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if row == self.top {
            self.scroll_down(self.top, 1);
            self.cursor_mut().pending_wrap = false;
        } else {
            self.move_to(row.saturating_sub(1), col);
        }
    }

    #[inline]
    fn line_feed(&mut self) {
        if self.modes.linefeed_newline {
            self.carriage_return();
        }
        self.index();
    }

    /// What a prompt (OSC 133) starts with: a new line, unless the cursor is at the start of one.
    fn fresh_line(&mut self) {
        self.cluster = None;
        if self.cursor().col != self.start() {
            self.carriage_return();
            self.index();
        }
    }

    /// The tab stop after `col`, or the last column before `end`.
    fn next_tab(&self, col: usize, end: usize) -> usize {
        for col in col + 1..end {
            if self.tabs[col] {
                return col;
            }
        }
        end - 1
    }

    /// The tab stop before `col`, or the first column.
    fn tab_before(&self, mut col: usize) -> usize {
        while col > 0 {
            col -= 1;
            if self.tabs[col] {
                break;
            }
        }
        col
    }

    fn tab_forward(&mut self, count: usize) {
        let end = self.end();
        let Cursor { row, mut col, .. } = *self.cursor();
        for _ in 0..count.min(end) {
            col = self.next_tab(col, end);
        }
        self.move_to(row, col);
    }

    fn tab_back(&mut self, count: usize) {
        let Cursor { row, mut col, .. } = *self.cursor();
        for _ in 0..count.min(self.cols) {
            col = self.tab_before(col);
        }
        self.move_to(row, col);
    }

    // Scrolling and erasing.

    fn scroll_up(&mut self, top: usize, count: usize) {
        let (bottom, pen) = (self.bottom, self.eraser());
        if self.is_split() {
            self.scroll_columns(top, count, true);
            return;
        }
        self.grid_mut().scroll_up(top, bottom, count, pen);
    }

    fn scroll_down(&mut self, top: usize, count: usize) {
        let (bottom, pen) = (self.bottom, self.eraser());
        if self.is_split() {
            self.scroll_columns(top, count, false);
            return;
        }
        self.grid_mut().scroll_down(top, bottom, count, pen);
    }

    /// Scrolls what is between the left and right margins.
    fn scroll_columns(&mut self, top: usize, count: usize, up: bool) {
        let (rows, cols) = ((top, self.bottom), (self.left, self.right));
        let pen = self.eraser();
        self.grid_mut().scroll_part(rows, cols, count, up, pen);
    }

    /// Whether the cursor is between all four margins.
    fn is_inside(&self) -> bool {
        let Cursor { row, col, .. } = *self.cursor();
        row >= self.top && row < self.bottom && col >= self.left && col < self.right
    }

    /// DECIC and DECDC: inserts or deletes columns at `col` in the scroll region.
    fn change_columns(&mut self, col: usize, count: usize, insert: bool) {
        let (right, pen) = (self.right, self.eraser());
        for row in self.top..self.bottom {
            let line = self.grid_mut().line(row);
            if insert {
                line.insert(col, right, count, pen);
            } else {
                line.delete(col, right, count, pen);
            }
        }
        self.write_over(self.top..self.bottom, col..right);
        self.cursor_mut().pending_wrap = false;
    }

    /// DECFI: one column forward, or everything between the margins one back at the right margin.
    fn forward_index(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if col + 1 == self.right {
            self.change_columns(self.left, 1, false);
        } else {
            self.move_to(row, col + 1);
        }
    }

    /// DECBI, which is the reverse.
    fn back_index(&mut self) {
        let Cursor { row, col, .. } = *self.cursor();
        if col == self.left {
            self.change_columns(self.left, 1, true);
        } else {
            self.move_to(row, col.saturating_sub(1));
        }
    }

    /// IL and DL: only between the margins, and the cursor goes to the left one.
    fn change_lines(&mut self, count: usize, insert: bool) {
        let row = self.cursor().row;
        if !self.is_inside() {
            return;
        }
        if insert {
            self.scroll_down(row, count);
        } else if self.is_split() {
            self.scroll_columns(row, count, true);
        } else {
            // Not `scroll_up`: deleted lines are gone, also from the top of the screen.
            let (bottom, pen) = (self.bottom, self.eraser());
            self.grid_mut().delete_rows(row, bottom, count, pen);
        }
        self.carriage_return();
    }

    /// Where EL and ED start to erase. While a wrap is pending the cursor is after the last character, and they keep both,
    /// as xterm.js does. DEC STD 070 has them end the wrap and erase that character.
    fn erase_from(&self) -> usize {
        let Cursor {
            col, pending_wrap, ..
        } = *self.cursor();
        col + usize::from(pending_wrap)
    }

    fn erase_in_line(&mut self, what: u16) {
        let (cols, pen) = (self.cols, self.eraser());
        let Cursor { row, col, .. } = *self.cursor();
        let (start, end) = match what {
            0 => (self.erase_from(), cols),
            1 => (0, col + 1),
            2 => (0, cols),
            _ => return,
        };
        self.grid_mut().cursor_line().erase(start, end, pen);
        self.write_over(row..row + 1, start..end);
    }

    /// DECSEL and DECSED: only what isn't protected, and its style stays.
    fn selective_erase(&mut self, what: u16, display: bool) {
        let (cols, rows) = (self.cols, self.rows);
        let Cursor { row, col, .. } = *self.cursor();
        let (start, end) = match what {
            0 => (
                (row, self.erase_from()),
                (if display { rows - 1 } else { row }, cols),
            ),
            1 => ((if display { 0 } else { row }, 0), (row, col + 1)),
            2 if display => ((0, 0), (rows - 1, cols)),
            2 => ((row, 0), (row, cols)),
            _ => return,
        };
        for row in start.0..end.0 + 1 {
            let first = if row == start.0 { start.1 } else { 0 };
            let last = if row == end.0 { end.1 } else { cols };
            self.grid_mut().line(row).erase_unprotected(first, last);
            self.write_over(row..row + 1, first..last);
        }
    }

    /// DECSCA.
    fn protect(&mut self, params: &Params) {
        for index in 0..params.len().max(1) {
            let attrs = &mut self.cursor_mut().pen.attrs;
            match params.get(index) {
                0 | 2 => attrs.remove(Attrs::PROTECTED),
                1 => attrs.insert(Attrs::PROTECTED),
                _ => {}
            }
        }
    }

    fn erase_in_display(&mut self, what: u16) {
        let (rows, pen) = (self.rows, self.eraser());
        let row = self.cursor().row;
        match what {
            0 => {
                self.erase_in_line(0);
                self.grid_mut().clear_rows(row + 1, rows, pen);
                self.write_over(row + 1..rows, 0..usize::MAX);
            }
            1 => {
                self.erase_in_line(1);
                self.grid_mut().clear_rows(0, row, pen);
                self.write_over(0..row, 0..usize::MAX);
            }
            2 => self.grid_mut().clear_to_history(pen),
            3 => self.grid_mut().clear_history(),
            _ => {}
        }
    }

    /// ICH, DCH and ECH. The first two do nothing outside the left and right margins.
    fn change_characters(&mut self, last: u8, count: usize) {
        let (left, right, pen) = (self.left, self.right, self.eraser());
        let Cursor { row, col, .. } = *self.cursor();
        self.cursor_mut().pending_wrap = false;
        let end = if last == b'X' { col + count } else { right };
        self.write_over(row..row + 1, col..end);
        let line = self.grid_mut().cursor_line();
        match last {
            b'X' => line.erase(col, col + count, pen),
            _ if col < left || col >= right => {}
            b'@' => line.insert(col, right, count, pen),
            _ => line.delete(col, right, count, pen),
        }
    }

    // Rectangles.

    /// The area that the parameters from `first` on describe: top, left, bottom and right border, which count as origin
    /// mode says. `None` if a border is on the wrong side of the other.
    fn area(&self, params: &Params, first: usize) -> Option<Area> {
        let (row, col) = self.origin();
        let (rows, cols) = (self.rows, self.cols);
        let top = (row + params.at_least_1(first)).min(rows);
        let left = (col + params.at_least_1(first + 1)).min(cols);
        let bottom = match params.get(first + 2) {
            0 => rows,
            bottom => (row + usize::from(bottom)).min(rows),
        };
        let right = match params.get(first + 3) {
            0 => cols,
            right => (col + usize::from(right)).min(cols),
        };
        (top <= bottom && left <= right).then_some(Area {
            top: top - 1,
            left: left - 1,
            bottom,
            right,
        })
    }

    /// The row and column that coordinates count from.
    fn origin(&self) -> (usize, usize) {
        if self.modes.origin {
            (self.top, self.left)
        } else {
            (0, 0)
        }
    }

    /// DECFRA.
    fn fill_area(&mut self, params: &Params) {
        let ch = match params.get(0) {
            0 => ' ',
            code @ (32..=126 | 160..=255) => char::from(code as u8),
            _ => return,
        };
        let cursor = *self.cursor();
        let ch = in_set(cursor.charsets[cursor.active_charset], ch);
        // All of them have one, or there would be no rectangle.
        if char_width(ch) != 1 {
            return;
        }
        if let Some(area) = self.area(params, 1) {
            for row in area.top..area.bottom {
                let line = self.grid_mut().line(row);
                line.fill_part(area.left, area.right, ch, Style::new(cursor.pen));
            }
            self.write_over(area.top..area.bottom, area.left..area.right);
        }
    }

    /// DECERA, and DECSERA if it is `selective`.
    fn erase_area(&mut self, params: &Params, selective: bool) {
        let pen = self.eraser();
        if let Some(area) = self.area(params, 0) {
            for row in area.top..area.bottom {
                let line = self.grid_mut().line(row);
                if selective {
                    line.erase_unprotected(area.left, area.right);
                } else {
                    line.erase(area.left, area.right, pen);
                }
            }
            self.write_over(area.top..area.bottom, area.left..area.right);
        }
    }

    /// DECCRA. There is one page, so the numbers of pages mean nothing.
    fn copy_area(&mut self, params: &Params) {
        let Some(area) = self.area(params, 0) else {
            return;
        };
        let (row, col) = self.origin();
        let to_row = (row + params.at_least_1(5)).min(self.rows) - 1;
        let to_col = (col + params.at_least_1(6)).min(self.cols) - 1;
        // What would leave the page isn't copied.
        let bottom = area.bottom.min(area.top + self.rows - to_row);
        let right = area.right.min(area.left + self.cols - to_col);
        let count = bottom - area.top;
        for done in 0..count {
            // The areas can overlap, so no row is written before it is read.
            let at = if to_row > area.top {
                count - 1 - done
            } else {
                done
            };
            let part = self.grid_mut().line(area.top + at).part(area.left, right);
            self.grid_mut().line(to_row + at).put_part(to_col, &part);
        }
        self.write_over(to_row..to_row + count, to_col..to_col + (right - area.left));
    }

    /// DECCARA, and DECRARA if it is to `reverse`.
    fn change_area(&mut self, params: &Params, reverse: bool) {
        let Some(area) = self.area(params, 0) else {
            return;
        };
        let codes = params.slice(params.len().min(4), params.len());
        let (cols, rectangles) = (self.cols, self.rectangles);
        for row in area.top..area.bottom {
            let first = rectangles || row == area.top;
            let last = rectangles || row + 1 == area.bottom;
            let left = if first { area.left } else { 0 };
            let right = if last { area.right } else { cols };
            let line = self.grid_mut().line(row);
            line.change_attrs(left, right, |attrs| {
                if reverse {
                    sgr::reverse(attrs, codes);
                } else {
                    sgr::change(attrs, codes);
                }
            });
        }
    }

    // Pictures.

    /// Something else is in these cells now, so a picture that was their content isn't any more.
    #[inline]
    fn write_over(&mut self, rows: Range<usize>, cols: Range<usize>) {
        if self.graphics.in_cells {
            self.cover(rows, cols);
        }
    }

    // Printing.

    /// Whether the text goes on in the next row as a long line does, which is from the last column to the first.
    fn runs_on(&self) -> bool {
        self.start() == 0 && self.end() == self.cols
    }

    /// Goes on at the start of the next row, and notes it if the text does.
    fn wrap(&mut self) {
        let start = self.start();
        if self.runs_on() {
            self.grid_mut().cursor_line().wrapped = true;
        }
        self.index();
        let row = self.cursor().row;
        self.move_to(row, start);
    }

    fn charset(&mut self) -> Charset {
        let cursor = self.cursor_mut();
        let index = cursor.single_shift.take().unwrap_or(cursor.active_charset);
        cursor.charsets[index]
    }

    /// Puts `ch` at the cursor and moves on. `width` is not 0. False if there is no room for it.
    fn put(&mut self, ch: char, width: usize) -> bool {
        self.last_printed = Some(ch);
        if self.cursor().pending_wrap && self.modes.autowrap {
            self.wrap();
        }
        let mut end = self.end();
        if self.cursor().col + width > end {
            if !self.modes.autowrap {
                self.cursor_mut().pending_wrap = true;
                return false;
            }
            let style = Style::new(self.cursor().pen);
            let runs_on = self.runs_on();
            let line = self.grid_mut().cursor_line();
            line.put(end - 1, ' ', style, 1);
            line.pushed_wide = runs_on;
            self.wrap();
            end = self.end();
        }
        self.put_here(ch, width, end);
        true
    }

    /// The same where there is room up to `end`, which is what [`Screen::end`] says.
    fn put_here(&mut self, ch: char, width: usize, end: usize) {
        let insert = self.modes.insert;
        let Cursor { col, pen, .. } = *self.cursor();
        let style = Style::new(pen);
        let line = self.grid_mut().cursor_line();
        if insert {
            line.insert(col, end, width, style);
        }
        line.put(col, ch, style, width);
        if self.graphics.in_cells {
            self.cover_in_row(col, col + width);
        }
        self.advance(width, end);
    }

    /// Moves the cursor over what was printed. `end` is what [`Screen::end`] said before.
    fn advance(&mut self, width: usize, end: usize) {
        let cursor = self.cursor_mut();
        let col = cursor.col + width;
        if col < end {
            cursor.col = col;
        } else {
            cursor.col = end - 1;
            cursor.pending_wrap = true;
        }
    }

    /// Whether characters can go straight into the cursor's row, as far as they fit.
    fn is_plain(&self) -> bool {
        let insert = self.modes.insert;
        let cursor = self.cursor();
        !insert
            && !cursor.pending_wrap
            && cursor.single_shift.is_none()
            && matches!(cursor.charsets[cursor.active_charset], Charset::Ascii)
    }

    /// Whether lines of ASCII could go to the scrollback without being on the screen first. After a line feed they can if
    /// the cursor is in the last row and that is blank, all rows scroll, and the text would have the default style.
    fn can_pass(&self) -> bool {
        let grid = self.grid();
        grid.cursor.row + 1 == self.rows
            && self.top == 0
            && self.bottom == self.rows
            && !self.is_split()
            && self.is_plain()
            && Style::new(grid.cursor.pen).is_default()
            && grid.can_pass()
    }

    /// The character that `ch` stands for in the set in use.
    fn translate(&mut self, ch: char) -> char {
        if ch.is_ascii() {
            in_set(self.charset(), ch)
        } else {
            self.cursor_mut().single_shift = None;
            ch
        }
    }

    /// Like [`Screen::put`].
    fn print_one(&mut self, ch: char) -> bool {
        if ('\u{80}'..'\u{a0}').contains(&ch) {
            // C1 controls mean nothing in UTF-8 text.
            return true;
        }
        let ch = self.translate(ch);
        self.put_or_stack(ch)
    }

    /// Like [`Screen::put`].
    fn put_or_stack(&mut self, ch: char) -> bool {
        if self.modes.grapheme_clusters && cluster::is_regional(ch) {
            // Half a flag is an emoji too, and the other half must not move the cursor.
            return self.put(ch, 2);
        }
        match char_width(ch) {
            0 => {
                self.stack(ch);
                true
            }
            width => self.put(ch, width.min(2)),
        }
    }

    /// Puts as much of `text` at the cursor as goes straight into its row, and returns the length of that.
    #[inline]
    fn put_text(&mut self, text: &[u8]) -> usize {
        let limit = self.end();
        // Once, as this runs for each word.
        let grid = self.grid_mut();
        let Cursor { col, pen, .. } = grid.cursor;
        let line = grid.cursor_line();
        let (len, end) = line.put_text(col, limit, text, Style::new(pen));
        if len > 0 {
            // As `advance` does.
            if end < limit {
                grid.cursor.col = end;
            } else {
                grid.cursor.col = limit - 1;
                grid.cursor.pending_wrap = true;
            }
            if self.graphics.in_cells {
                self.cover_in_row(col, end);
            }
        }
        len
    }

    /// Prints the text that `bytes` starts with, without clusters. Returns its length, and false if there was no room for
    /// the last character.
    fn print_text(&mut self, bytes: &[u8]) -> (usize, bool) {
        let mut rest = bytes;
        let mut drawn = true;
        // Most text ends at a control, so that is looked for before anything else.
        while let [0x20..=0xff, ..] = rest {
            if self.is_plain() {
                let len = self.put_text(rest);
                if len > 0 {
                    let (text, more) = rest.split_at(len);
                    self.last_printed = utf8::last(text);
                    drawn = true;
                    rest = more;
                    continue;
                }
            }
            let Some((ch, len)) = utf8::decode(rest) else {
                break;
            };
            drawn = self.print_one(ch);
            rest = &rest[len..];
        }
        (bytes.len() - rest.len(), drawn)
    }

    // Clusters, for mode 2027.

    /// Adds `ch` to the cluster before the cursor if it belongs there.
    fn join_next(&mut self, ch: char, class: Class) -> bool {
        let Some(cluster) = self.cluster else {
            return false;
        };
        let joins = cluster.takes(class);
        if joins {
            let ch = self.translate(ch);
            self.join(cluster, ch, class);
        }
        joins
    }

    /// Like [`Screen::print_text`], with clusters.
    fn print_clusters(&mut self, bytes: &[u8]) -> usize {
        let mut at = 0;
        while let Some((ch, len)) = utf8::decode(&bytes[at..]) {
            let mut class = cluster::class(ch);
            if self.join_next(ch, class) {
                at += len;
                continue;
            }
            // Most text has no clusters of several characters, so it can go the short way.
            let run = &bytes[at..at + cluster::apart(&bytes[at..])];
            let drawn = if let Some(last) = utf8::last(run) {
                at += run.len();
                class = cluster::class(last);
                self.print_text(run).1
            } else {
                at += len;
                if ('\u{80}'..'\u{a0}').contains(&ch) {
                    self.cluster = None;
                    continue;
                }
                self.print_one(ch)
            };
            self.start_cluster(class, drawn);
        }
        at
    }

    /// The last character that was printed, which is of the class `class`, starts a cluster.
    fn start_cluster(&mut self, class: Class, drawn: bool) {
        self.cluster = match self.last_printed {
            Some(ch) => Cluster::new(ch, class, drawn),
            None => None,
        };
    }

    /// Adds `ch` to the cluster before the cursor.
    fn join(&mut self, cluster: Cluster, ch: char, class: Class) {
        self.last_printed = Some(ch);
        self.cluster = Some(cluster.with(ch, class));
        if !cluster.drawn {
            return;
        }
        let Cursor {
            col, pending_wrap, ..
        } = *self.cursor();
        let last = col - usize::from(!pending_wrap && col > 0);
        let line = self.grid_mut().cursor_line();
        line.spread();
        line.mark(last, ch);
        if !line.is_continuation(last) && cluster.widens(ch, class) {
            self.widen(last);
        }
    }

    /// Makes the cell before the cursor two columns wide, in the next row if there is only one left in this one.
    fn widen(&mut self, col: usize) {
        let end = self.end();
        let insert = self.modes.insert;
        if col + 1 < end {
            let line = self.grid_mut().cursor_line();
            if insert {
                line.spread();
                line.insert(col + 1, end, 1, line.styles[col]);
            }
            line.widen(col);
            self.move_to_after(col, 2);
        } else if self.modes.autowrap {
            let runs_on = self.runs_on();
            let line = self.grid_mut().cursor_line();
            line.spread();
            let (ch, style) = (line.chars[col], line.styles[col]);
            let marks = line.marks_at(col);
            line.put(col, ' ', style, 1);
            line.pushed_wide = runs_on;
            self.wrap();
            self.put_wide(ch, style, &marks);
        }
    }

    /// Puts a character that is now two columns wide where a row starts, with the marks that it has.
    fn put_wide(&mut self, ch: char, style: Style, marks: &[char]) {
        let (col, end) = (self.cursor().col, self.end());
        let insert = self.modes.insert;
        let line = self.grid_mut().cursor_line();
        line.has_clusters();
        if insert {
            line.insert(col, end, 2, style);
        }
        line.put(col, ch, style, 2);
        line.mark_all(col, marks);
        self.move_to_after(col, 2);
    }

    /// REP: `ch` comes `count` more times, but isn't translated again.
    fn repeat(&mut self, ch: char, count: usize) {
        self.repeat_once(ch);
        // A few bytes ask for as many as 65,535, so what they come to matters.
        let clusters = self.modes.grapheme_clusters;
        let mut one = [0; 4];
        let one = ch.encode_utf8(&mut one).as_bytes();
        let bytes = one.len();
        let text = copies(one);
        let text = &text[..256 / bytes * bytes];
        if char_width(ch) == 0 || clusters && cluster::apart(text) < text.len() {
            for _ in 1..count {
                self.repeat_once(ch);
            }
            return;
        }
        let mut left = count - 1;
        let mut drawn = true;
        while left > 0 {
            let pending_wrap = self.cursor().pending_wrap;
            if !pending_wrap && !self.modes.insert {
                let len = self.put_text(&text[..text.len().min(left * bytes)]);
                if len > 0 {
                    left -= (len / bytes).max(1).min(left);
                    drawn = true;
                    continue;
                }
            }
            drawn = self.put_or_stack(ch);
            left -= 1;
            if pending_wrap && !self.modes.autowrap {
                // The rest only does the same to the last column again.
                break;
            }
        }
        if clusters && count > 1 {
            self.start_cluster(cluster::class(ch), drawn);
        }
    }

    fn repeat_once(&mut self, ch: char) {
        if !self.modes.grapheme_clusters {
            self.put_or_stack(ch);
            return;
        }
        let class = cluster::class(ch);
        match self.cluster {
            Some(cluster) if cluster.takes(class) => self.join(cluster, ch, class),
            _ => {
                let drawn = self.put_or_stack(ch);
                self.start_cluster(class, drawn);
            }
        }
    }

    /// Puts the cursor after the `width` columns at `col`, as printing there does.
    fn move_to_after(&mut self, col: usize, width: usize) {
        self.cursor_mut().col = col;
        self.cursor_mut().pending_wrap = false;
        let end = self.end();
        self.advance(width, end);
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
        self.grid_mut().cursor_line().mark(col, mark);
    }

    // State.

    fn save_cursor(&mut self) {
        let origin = self.modes.origin;
        let grid = self.grid_mut();
        grid.saved = grid.cursor;
        grid.saved_origin = origin;
    }

    fn restore_cursor(&mut self) {
        let (top, bottom, left, right) = (self.top, self.bottom, self.left, self.right);
        let grid = self.grid_mut();
        grid.cursor = grid.saved;
        let origin = grid.saved_origin;
        if origin {
            grid.cursor.row = grid.cursor.row.clamp(top, bottom - 1);
            grid.cursor.col = grid.cursor.col.clamp(left, right - 1);
        }
        self.modes.origin = origin;
        self.check_pending_wrap();
    }

    /// Shows the other screen. The cursor is one for both, as in xterm.
    fn swap(&mut self) {
        let cursor = *self.cursor();
        self.modes.alt_screen = !self.modes.alt_screen;
        *self.cursor_mut() = cursor;
    }

    fn enter_alt(&mut self) {
        if !self.modes.alt_screen {
            self.save_cursor();
            self.swap();
            let (rows, pen) = (self.rows, self.eraser());
            self.alt.clear_rows(0, rows, pen);
            self.alt.pictures = Pictures::default();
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
            7 => {
                self.modes.autowrap = on;
                if !on {
                    self.cursor_mut().pending_wrap = false;
                }
            }
            25 => self.modes.cursor_visible = on,
            47 if on != self.modes.alt_screen => self.swap(),
            80 if self.has_graphics() => self.graphics.sixel_display = on,
            69 => {
                self.modes.left_right_margins = on;
                if !on {
                    self.reset_sides();
                }
            }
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
            2026 => self.modes.synchronized_output = on,
            2031 => self.modes.color_scheme_reports = on,
            2027 => self.modes.grapheme_clusters = on,
            1047 if on != self.modes.alt_screen => {
                if !on {
                    let (rows, pen) = (self.rows, self.eraser());
                    self.alt.clear_rows(0, rows, pen);
                    self.alt.pictures = Pictures::default();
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
        if top < bottom && bottom <= self.rows {
            self.top = top - 1;
            self.bottom = bottom;
            self.address(0, 0);
        }
    }

    fn kitty(&mut self, private: u8, params: &Params) {
        // Five flags are defined.
        let flags = (params.get(0) & 0x1f) as u8;
        let pops = params.at_least_1(0);
        let grid = self.grid_mut();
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

    /// XTMODKEYS, of which only the resource 4 is here. Without any parameter all go back to how they were, and so does
    /// one without a value.
    fn modify_keys(&mut self, params: &Params) {
        if matches!(params.get(0), 0 | 4) {
            let value = if params.get(0) == 4 { params.get(1) } else { 0 };
            if value <= 2 {
                self.modes.modify_other_keys = value as u8;
            }
        }
    }

    /// RIS.
    fn reset(&mut self) {
        let fresh = Term::new(self.cols, self.rows, self.main.max_history());
        let old = std::mem::replace(self, fresh.screen);
        self.events = old.events;
        self.host = old.host;
        self.graphics.limit = old.graphics.limit;
        self.graphics.cell = old.graphics.cell;
        self.main.follow(&old.main);
        if !old.title.is_empty() {
            self.events.push(Event::Title(String::new()));
        }
    }

    /// DECSTR: what VT510, table 5-9, lists. The cursor stays where it is.
    fn soft_reset(&mut self) {
        self.modes.cursor_visible = true;
        self.modes.insert = false;
        self.modes.origin = false;
        // The table has autowrap off, as a VT510 starts. Here it goes back to how this terminal starts.
        self.modes.autowrap = true;
        self.modes.application_keypad = false;
        self.modes.application_cursor = false;
        self.modes.modify_other_keys = 0;
        // Its specification says so.
        self.modes.grapheme_clusters = false;
        // Or nothing would be shown any more.
        self.modes.synchronized_output = false;
        self.top = 0;
        self.bottom = self.rows;
        self.reset_sides();
        let grid = self.grid_mut();
        grid.cursor = Cursor {
            row: grid.cursor.row,
            col: grid.cursor.col,
            pending_wrap: grid.cursor.pending_wrap,
            ..Cursor::default()
        };
        grid.saved = Cursor::default();
        grid.saved_origin = false;
    }

    /// DECSCUSR.
    fn set_cursor_style(&mut self, style: u16) {
        let shape = match style {
            0 | 7 => {
                self.cursor_style = None;
                return;
            }
            1 | 2 => CursorShape::Block,
            3 | 4 => CursorShape::Underline,
            5 | 6 => CursorShape::Bar,
            _ => return,
        };
        self.cursor_style = Some(CursorStyle {
            shape,
            blinking: style % 2 == 1,
        });
    }

    // The host.

    fn reply(&mut self, text: String) {
        self.events.push(Event::Reply(text));
    }

    /// CPR and DECXCPR. In origin mode they count from the margins, as CUP does.
    fn report_cursor(&mut self, private: &str) {
        let Cursor { row, col, .. } = *self.cursor();
        let (first_row, first_col) = self.origin();
        self.reply(format!(
            "\x1b[{private}{};{}R",
            row.saturating_sub(first_row) + 1,
            col.saturating_sub(first_col) + 1
        ));
    }

    /// Whether a mode is set, or `None` if there is no such mode here.
    fn mode(&self, private: bool, mode: u16) -> Option<bool> {
        let modes = &self.modes;
        match (private, mode) {
            (false, 4) => Some(modes.insert),
            (false, 20) => Some(modes.linefeed_newline),
            (true, 1) => Some(modes.application_cursor),
            (true, 6) => Some(modes.origin),
            (true, 7) => Some(modes.autowrap),
            (true, 25) => Some(modes.cursor_visible),
            (true, 47 | 1047 | 1049) => Some(modes.alt_screen),
            (true, 69) => Some(modes.left_right_margins),
            (true, 80) if self.has_graphics() => Some(self.graphics.sixel_display),
            (true, 1000) => Some(modes.mouse_click),
            (true, 1002) => Some(modes.mouse_drag),
            (true, 1003) => Some(modes.mouse_motion),
            (true, 1004) => Some(modes.focus_reporting),
            (true, 1005) => Some(modes.mouse_utf8),
            (true, 1006) => Some(modes.mouse_sgr),
            (true, 1007) => Some(modes.alternate_scroll),
            (true, 2004) => Some(modes.bracketed_paste),
            (true, 2026) => Some(modes.synchronized_output),
            (true, 2027) => Some(modes.grapheme_clusters),
            (true, 2031) => Some(modes.color_scheme_reports),
            _ => None,
        }
    }

    /// XTSAVE.
    fn save_mode(&mut self, mode: u16) {
        if let Some(set) = self.mode(true, mode) {
            self.saved_modes.retain(|&(saved, _)| saved != mode);
            self.saved_modes.push((mode, set));
        }
    }

    /// XTRESTORE. A mode that is as it was is left alone, as setting some of them again does more.
    fn restore_mode(&mut self, mode: u16) {
        let saved = self.saved_modes.iter().find(|&&(saved, _)| saved == mode);
        if let Some(&(_, set)) = saved
            && self.mode(true, mode) != Some(set)
        {
            self.private_mode(mode, set);
        }
    }

    /// DECRQM.
    fn report_mode(&mut self, private: bool, mode: u16) {
        let value = match self.mode(private, mode) {
            Some(true) => 1,
            Some(false) => 2,
            None => 0,
        };
        let mark = if private { "?" } else { "" };
        self.reply(format!("\x1b[{mark}{mode};{value}$y"));
    }

    fn color(&self, slot: Slot) -> Option<(u8, u8, u8)> {
        self.colors.get(slot).or_else(|| self.host.colors.get(slot))
    }

    /// OSC 4 and 10 to 12: sets colours, and tells those that are asked for with the terminator of the question.
    fn change_colors(&mut self, command: usize, text: &[u8], bell: bool) {
        let end = if bell { "\x07" } else { "\x1b\\" };
        let mut answers = 0;
        for request in color::requests(command, text) {
            match request {
                color::Request::Set(slot, rgb) => self.colors.set(slot, rgb),
                color::Request::Tell(number, slot) => {
                    if let Some(rgb) = self.color(slot)
                        && answers < MAX_ANSWERS
                    {
                        answers += 1;
                        let index = match slot {
                            Slot::Indexed(index) => format!("{index};"),
                            _ => String::new(),
                        };
                        let rgb = color::format(rgb);
                        self.reply(format!("\x1b]{number};{index}{rgb}{end}"));
                    }
                }
            }
        }
    }

    /// DECRQSS. The answer has only what this library writes itself, never what was asked: the program that reads it may
    /// be a shell.
    fn report_setting(&mut self, setting: &[u8]) {
        let value = match setting {
            b"m" => {
                let pen = self.cursor().pen;
                sgr::describe(pen) + "m"
            }
            b"r" => format!("{};{}r", self.top + 1, self.bottom),
            b"s" => format!("{};{}s", self.left + 1, self.right),
            b"*x" => format!("{}*x", if self.rectangles { 2 } else { 0 }),
            b" q" => {
                let style = match self.cursor_style {
                    None => 0,
                    Some(CursorStyle { shape, blinking }) => {
                        let first = match shape {
                            CursorShape::Block => 1,
                            CursorShape::Underline => 3,
                            CursorShape::Bar => 5,
                        };
                        first + usize::from(!blinking)
                    }
                };
                format!("{style} q")
            }
            b"\"q" => {
                let protected = self.cursor().pen.attrs.contains(Attrs::PROTECTED);
                format!("{}\"q", u8::from(protected))
            }
            _ => {
                self.reply(String::from("\x1bP0$r\x1b\\"));
                return;
            }
        };
        self.reply(format!("\x1bP1$r{value}\x1b\\"));
    }

    /// XTGETTCAP: names and values in hexadecimal, and like DECRQSS nothing from the question.
    fn report_capabilities(&mut self, names: &[u8]) {
        // Without a value: 24 bits of colour as tmux names it, and underlines of other kinds as kitty does.
        const KNOWN: [(&str, &str); 5] = [
            ("Co", "256"),
            ("colors", "256"),
            ("RGB", "8/8/8"),
            ("Tc", ""),
            ("Su", ""),
        ];
        for name in names.split(|&byte| byte == b';').take(MAX_ANSWERS) {
            let mut answer = String::from("\x1bP0+r\x1b\\");
            for (known, value) in KNOWN {
                let known = in_hex(known);
                if name.eq_ignore_ascii_case(known.as_bytes()) {
                    let equals = if value.is_empty() { "" } else { "=" };
                    answer = format!("\x1bP1+r{known}{equals}{}\x1b\\", in_hex(value));
                }
            }
            self.reply(answer);
        }
    }

    /// The window operations that need no window.
    fn window(&mut self, params: &Params) {
        // 1 is the icon's title, which isn't kept.
        let title = matches!(params.get(1), 0 | 2);
        match params.get(0) {
            18 => self.reply(format!("\x1b[8;{};{}t", self.rows, self.cols)),
            what @ (14 | 16) => {
                if let Some((width, height)) = self.graphics.cell {
                    let (width, height) = (usize::from(width), usize::from(height));
                    self.reply(match what {
                        14 => format!(
                            "\x1b[4;{};{}t",
                            height.saturating_mul(self.rows),
                            width.saturating_mul(self.cols)
                        ),
                        _ => format!("\x1b[6;{height};{width}t"),
                    });
                }
            }
            22 if title => {
                if self.title_stack.len() == MAX_TITLE_STACK {
                    self.title_stack.remove(0);
                }
                self.title_stack.push(self.title.clone());
            }
            23 if title => {
                if let Some(title) = self.title_stack.pop() {
                    self.set_title(title);
                }
            }
            _ => {}
        }
    }

    /// OSC 52, after its number. The part before the semicolon names selections: `c` is the clipboard, `s` whichever
    /// the terminal uses, and so is none. `p` alone, what was last selected on X11, is no reason to touch the clipboard.
    fn copy(&mut self, request: &[u8]) {
        let Some(end) = request.iter().position(|&byte| byte == b';') else {
            return;
        };
        let selections = &request[..end];
        if !selections.is_empty() && !selections.iter().any(|name| matches!(name, b'c' | b's')) {
            return;
        }
        // Not base64, such as the `?` of a query, or nothing at all: what the clipboard has stays.
        let text =
            base64::decode(&request[end + 1..]).and_then(|text| String::from_utf8(text).ok());
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.events.push(Event::Copy(text));
        }
    }

    fn set_title(&mut self, title: String) {
        if title != self.title {
            self.title.clone_from(&title);
            self.events.push(Event::Title(title));
        }
    }

    fn set_link(&mut self, request: Request) {
        let link = match request {
            Request::Malformed => return,
            Request::Close => LinkId::default(),
            Request::Open(link) => match self.links.find(&link) {
                Some(id) => id,
                None => {
                    if self.links.is_full() {
                        self.sweep_links();
                    }
                    self.links.add(link)
                }
            },
        };
        self.cursor_mut().pen.link = link;
    }

    /// Makes room for new links.
    fn sweep_links(&mut self) {
        let mut used = Used::none(&self.links);
        let mut mark = |link| {
            used.mark(link);
            link
        };
        self.main.change_links(&mut mark);
        self.alt.change_links(&mut mark);
        let moved = self.links.keep(&used);
        let mut change = |link| moved.new_id(link);
        self.main.change_links(&mut change);
        self.alt.change_links(&mut change);
    }

    /// DECALN.
    fn alignment_pattern(&mut self) {
        self.top = 0;
        self.bottom = self.rows;
        self.reset_sides();
        self.move_to(0, 0);
        self.grid_mut().fill('E');
        self.write_over(0..self.rows, 0..usize::MAX);
    }

    fn plain_csi(&mut self, params: &Params, last: u8) {
        let count = params.at_least_1(0);
        let Cursor { row, col, .. } = *self.cursor();
        match last {
            b'@' | b'P' | b'X' => self.change_characters(last, count),
            b'A' => self.up(count),
            b'B' => self.down(count),
            b'C' => self.forward(count),
            b'D' => self.back(count),
            b'E' => {
                self.down(count);
                self.carriage_return();
            }
            b'F' => {
                self.up(count);
                self.carriage_return();
            }
            b'G' | b'`' => self.move_to(row, self.addressed_col(count - 1)),
            b'H' | b'f' => self.address(count - 1, params.at_least_1(1) - 1),
            b'I' => self.tab_forward(count),
            b'J' => self.erase_in_display(params.get(0)),
            b'K' => self.erase_in_line(params.get(0)),
            b'L' => self.change_lines(count, true),
            b'M' => self.change_lines(count, false),
            b'S' => self.scroll_up(self.top, count),
            // SD too, in the first print of ECMA-48.
            b'^' => self.scroll_down(self.top, count),
            // With five parameters this is xterm's highlight tracking.
            b'T' if params.len() < 5 => self.scroll_down(self.top, count),
            b'Z' => self.tab_back(count),
            b'b' => {
                if let Some(ch) = self.last_printed {
                    self.repeat(ch, count);
                }
            }
            b'c' if params.get(0) == 0 => {
                // A VT220 with colour, and with sixel.
                let sixel = if self.has_graphics() { "4;" } else { "" };
                self.reply(format!("\x1b[?62;{sixel}22c"));
            }
            b'a' => {
                // As for VPR below.
                let end = if self.modes.origin {
                    self.right
                } else {
                    self.cols
                };
                self.move_to(row, (col + count).min(end - 1));
            }
            b'd' => self.move_to(self.addressed_row(count - 1), col),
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
            b'n' => match params.get(0) {
                5 => self.reply(String::from("\x1b[0n")),
                6 => self.report_cursor(""),
                _ => {}
            },
            b'r' => {
                let bottom = match params.get(1) {
                    0 => self.rows,
                    bottom => usize::from(bottom),
                };
                self.margins(count, bottom);
            }
            b's' if self.modes.left_right_margins => {
                let right = match params.get(1) {
                    0 => self.cols,
                    right => usize::from(right),
                };
                self.set_sides(count, right);
            }
            b's' => self.save_cursor(),
            b't' => self.window(params),
            b'u' => self.restore_cursor(),
            _ => {}
        }
    }

    /// Every CSI sequence but SGR.
    fn any_csi(&mut self, private: u8, params: &Params, intermediates: &[u8], last: u8) {
        if private == 0 && intermediates.is_empty() {
            // REP goes on with what was printed.
            if last != b'b' {
                self.cluster = None;
            }
            self.plain_csi(params, last);
            return;
        }
        self.cluster = None;
        match (private, intermediates, last) {
            (_, [], _) => {}
            (0, [b'!'], b'p') => return self.soft_reset(),
            (0 | b'?', [b'$'], b'p') => return self.report_mode(private != 0, params.get(0)),
            (0, [b' '], b'q') => return self.set_cursor_style(params.get(0)),
            (0, [b'"'], b'q') => return self.protect(params),
            (0, [b'\''], b'}' | b'~') => {
                if self.is_inside() {
                    let col = self.cursor().col;
                    self.change_columns(col, params.at_least_1(0), last == b'}');
                }
                return;
            }
            (0, [b'$'], b'x') => return self.fill_area(params),
            (0, [b'$'], b'z' | b'{') => return self.erase_area(params, last == b'{'),
            (0, [b'$'], b'v') => return self.copy_area(params),
            (0, [b'$'], b'r' | b't') => return self.change_area(params, last == b't'),
            (0, [b'*'], b'x') => {
                if params.get(0) <= 2 {
                    self.rectangles = params.get(0) == 2;
                }
                return;
            }
            _ => return,
        }
        match (private, last) {
            (b'?', b'h' | b'l') => {
                for index in 0..params.len() {
                    self.private_mode(params.get(index), last == b'h');
                }
            }
            (b'?', b'S') if self.has_graphics() => self.report_graphics(params),
            (b'?', b'J') => self.selective_erase(params.get(0), true),
            (b'?', b'K') => self.selective_erase(params.get(0), false),
            (b'?', b's') => {
                for index in 0..params.len() {
                    self.save_mode(params.get(index));
                }
            }
            (b'?', b'r') => {
                for index in 0..params.len() {
                    self.restore_mode(params.get(index));
                }
            }
            (b'>', b'c') if params.get(0) == 0 => self.reply(String::from("\x1b[>1;0;0c")),
            (b'=', b'c') if params.get(0) == 0 => self.reply(String::from("\x1bP!|00000000\x1b\\")),
            (b'>', b'q') if params.get(0) == 0 && !self.host.name.is_empty() => {
                self.reply(format!("\x1bP>|{}\x1b\\", self.host.name));
            }
            (b'?', b'n') if params.get(0) == 6 => self.report_cursor("?"),
            (b'?', b'n') if params.get(0) == 996 => {
                if let Some(dark) = self.host.dark {
                    self.reply(color_scheme(dark).to_owned());
                }
            }
            (b'?', b'u') => {
                let flags = self.grid().kitty_keyboard();
                self.reply(format!("\x1b[?{flags}u"));
            }
            (b'>', b'm') => self.modify_keys(params),
            (b'>', b'n') if params.get(0) == 4 => self.modes.modify_other_keys = 0,
            (b'?', b'm') if params.get(0) == 4 => {
                let value = self.modes.modify_other_keys;
                self.reply(format!("\x1b[>4;{value}m"));
            }
            (b'?', b'W') if params.get(0) == 5 => {
                self.tabs.clear();
                fit_tabs(&mut self.tabs, self.cols);
            }
            (b'<' | b'=' | b'>', b'u') => self.kitty(private, params),
            _ => {}
        }
    }
}

impl Actions for Screen {
    #[inline]
    fn print(&mut self, bytes: &[u8]) -> usize {
        if self.modes.grapheme_clusters {
            return self.print_clusters(bytes);
        }
        if self.is_plain() {
            // Nearly always so, and then this is all text up to the next control. The loop is for the rest.
            let len = self.put_text(bytes);
            if len > 0 {
                self.last_printed = utf8::last(&bytes[..len]);
                return len;
            }
        }
        self.print_text(bytes).0
    }

    fn new_line(&mut self) {
        self.cluster = None;
        self.carriage_return();
        self.index();
    }

    fn pass_lines(&mut self, bytes: &[u8]) -> (usize, usize) {
        // With this much there are enough lines, however long they are.
        if bytes.len() / (self.cols + 2) < self.rows || !self.can_pass() {
            return (0, 0);
        }
        // This is as many lines ahead as the screen has rows, so there are enough to push out the one at `rest`.
        let mut ahead = bytes;
        for _ in 0..self.rows {
            let Some((_, more)) = whole_line(ahead, self.cols) else {
                return (0, bytes.len() - ahead.len());
            };
            ahead = more;
        }
        self.grid_mut().pass_screen();
        let cols = self.cols;
        let mut rest = bytes;
        while let Some((text, more)) = whole_line(rest, cols) {
            self.grid_mut().pass_line(text);
            if !text.is_empty() {
                self.last_printed = utf8::last(text);
            }
            rest = more;
            let Some((_, more)) = whole_line(ahead, cols) else {
                break;
            };
            ahead = more;
        }
        (bytes.len() - rest.len(), bytes.len() - ahead.len())
    }

    fn control(&mut self, byte: u8) {
        if byte == 0x07 {
            self.events.push(Event::Bell);
            return;
        }
        self.cluster = None;
        // Nearly all of them are one of these two.
        if byte == 0x0a {
            self.line_feed();
            return;
        }
        if byte == 0x0d {
            self.carriage_return();
            return;
        }
        match byte {
            0x08 => self.backspace(),
            0x09 => self.tab_forward(1),
            0x0b | 0x0c => self.line_feed(),
            0x0e => self.cursor_mut().active_charset = 1,
            0x0f => self.cursor_mut().active_charset = 0,
            _ => {}
        }
    }

    fn escape(&mut self, intermediates: &[u8], last: u8) {
        // Not after ST, which only ends a string.
        if last != b'\\' {
            self.cluster = None;
        }
        match (intermediates, last) {
            ([], b'6') => self.back_index(),
            ([], b'7') => self.save_cursor(),
            ([], b'8') => self.restore_cursor(),
            ([], b'9') => self.forward_index(),
            ([], b'=') => self.modes.application_keypad = true,
            ([], b'>') => self.modes.application_keypad = false,
            ([], b'D') => self.index(),
            ([], b'E') => {
                self.carriage_return();
                self.index();
            }
            ([], b'H') => {
                let col = self.cursor().col;
                self.tabs[col] = true;
            }
            ([], b'M') => self.reverse_index(),
            ([], b'N') => self.cursor_mut().single_shift = Some(2),
            ([], b'O') => self.cursor_mut().single_shift = Some(3),
            ([], b'c') => self.reset(),
            ([], b'n') => self.cursor_mut().active_charset = 2,
            ([], b'o') => self.cursor_mut().active_charset = 3,
            ([b'#'], b'8') => self.alignment_pattern(),
            ([slot @ b'('..=b'+', rest @ ..], _) => {
                let set = match (rest, last) {
                    ([], b'0') => Charset::LineDrawing,
                    ([], b'A') => Charset::British,
                    _ => Charset::Ascii,
                };
                self.cursor_mut().charsets[usize::from(slot - b'(')] = set;
            }
            _ => {}
        }
    }

    #[inline]
    fn csi(&mut self, private: u8, params: &Params, intermediates: &[u8], last: u8) {
        // SGR moves nothing, and is more common than the rest together.
        if last == b'm' && private == 0 && intermediates.is_empty() {
            sgr::apply(&mut self.cursor_mut().pen, params);
        } else {
            self.any_csi(private, params, intermediates, last);
        }
    }

    fn plain(&mut self) {
        let pen = &mut self.cursor_mut().pen;
        *pen = pen.plain();
    }

    fn osc(&mut self, text: &[u8], cut: bool, bell: bool) {
        let end = text.iter().position(|&byte| byte == b';');
        let (command, rest) = text.split_at(end.unwrap_or(text.len()));
        // Without the semicolon, if there is one.
        let rest = rest.get(1..);
        match (command, rest) {
            (b"0" | b"2", Some(title)) => {
                self.set_title(clean(&String::from_utf8_lossy(title), MAX_TITLE));
            }
            // Without its end, the target would be another one.
            (b"8", Some(_)) if cut => self.set_link(Request::Close),
            (b"8", Some(rest)) => self.set_link(link::request(rest)),
            // Nor does the last part of a cut one say what it was meant to.
            (b"4", Some(rest)) => self.change_colors(4, whole(rest, cut), bell),
            (&[b'1', digit @ b'0'..=b'2'], Some(rest)) => {
                self.change_colors(10 + usize::from(digit - b'0'), whole(rest, cut), bell);
            }
            (b"104", rest) => {
                color::reset_palette(&mut self.colors, whole(rest.unwrap_or(b""), cut));
            }
            (&[b'1', b'1', digit @ b'0'..=b'2'], _) => {
                color::reset_dynamic(&mut self.colors, 10 + usize::from(digit - b'0'));
            }
            (b"52", Some(rest)) if !cut => self.copy(rest),
            (b"1337", Some(rest)) if self.has_graphics() => self.file(rest, cut),
            (b"133", Some([b'L' | b'A' | b'N'] | [b'L' | b'A' | b'N', b';', ..])) => {
                self.fresh_line();
            }
            _ => {}
        }
    }

    fn dcs(&mut self, text: &[u8]) {
        match text {
            [b'$', _, setting @ ..] => self.report_setting(setting),
            [_, _, names @ ..] => self.report_capabilities(names),
            _ => {}
        }
    }

    fn sixel(&mut self, text: &[u8], cut: bool) {
        self.sixel_picture(text, cut);
    }

    fn graphics(&mut self, text: &[u8], cut: bool) {
        self.kitty_graphics(text, cut);
    }
}

/// `text` without its last part, if it was cut.
fn whole(text: &[u8], cut: bool) -> &[u8] {
    if cut {
        let end = text.iter().rposition(|&byte| byte == b';');
        &text[..end.unwrap_or(0)]
    } else {
        text
    }
}

fn in_hex(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        out.push_str(&format!("{byte:02X}"));
    }
    out
}

/// The first `most` bytes of `text`, without control characters: a host may write a title into a sequence of its own.
fn clean(text: &str, most: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() + ch.len_utf8() > most {
            break;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}
