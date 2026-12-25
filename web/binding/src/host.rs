//! A terminal with what a page needs to draw it: which rows are in view, and which of them changed since the last look.
//!
//! A page draws from a copy of the rows in view, a *frame*. Taking one compares each row with the copy from before, so a
//! row is only drawn again if it looks different. The copy also is what synchronized output (mode 2026) needs: while a
//! program is drawing, the frame stays as it was.

use std::sync::Arc;
use yeoul::{CellWidth, Color, Colors, CursorShape, Event, Image, ImageFormat, Row, Slot, Term};

/// The most bytes that one call of [`Host::feed`] takes.
pub const INPUT: usize = 1 << 16;
/// Whatever a program asks in one call of [`Host::feed`], the answers after this many bytes are dropped.
const MAX_REPLIES: usize = 1 << 16;
/// Where the text of a selection ends at the latest.
const MAX_COPY: usize = 1 << 25;
const MAX_COLS: usize = 2000;
const MAX_ROWS: usize = 1000;
const MAX_SCROLLBACK: usize = 1_000_000;
/// The most bytes of pictures that a page can ask for.
const MAX_PICTURES: usize = 1 << 28;
/// 256 of the palette, then foreground, background and cursor.
pub const COLORS: usize = 259;

/// Set in a cell that has more than one character. The low 21 bits then say where [`Shown::clusters`] has them.
pub const CLUSTER: u32 = 1 << 23;
/// A cell of two columns, and the second one of them.
pub const WIDE: u32 = 1 << 21;
/// See [`WIDE`].
pub const CONTINUATION: u32 = 2 << 21;
/// How many numbers describe a run of columns with the same pen: where it ends, foreground, background, colour of the
/// underline, and the attributes with the link's number above them.
pub const RUN: usize = 5;

/// A row in a form that JavaScript reads without calls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// One number for each column: a character, with [`WIDE`], [`CONTINUATION`] or [`CLUSTER`].
    pub cells: Vec<u32>,
    /// [`RUN`] numbers for each run. A colour is 0 for the default one, 1 << 24 and an index, or 2 << 24 and RGB.
    pub runs: Vec<u32>,
    /// For each cluster its length in bytes and its text.
    pub clusters: Vec<u8>,
    /// Bit 0: the text goes on in the next row. Bit 1: the last cell is only empty because a wide character didn't fit.
    pub flags: u32,
}

fn color(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::Indexed(index) => 1 << 24 | u32::from(index),
        Color::Rgb(red, green, blue) => {
            2 << 24 | u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
        }
    }
}

impl Shown {
    fn read(&mut self, row: Row) {
        self.cells.clear();
        self.runs.clear();
        self.clusters.clear();
        self.flags = u32::from(row.is_wrapped()) | u32::from(row.is_wide_pushed()) << 1;
        for (columns, pen) in row.runs() {
            self.runs.extend([
                columns.end as u32,
                color(pen.fg),
                color(pen.bg),
                color(pen.underline),
                u32::from(pen.attrs.bits()) | u32::from(pen.link.number()) << 16,
            ]);
        }
        for cell in row.cells() {
            let width = match cell.width {
                CellWidth::Single => 0,
                CellWidth::Wide => WIDE,
                CellWidth::Continuation => CONTINUATION,
            };
            let mut value = cell.ch as u32;
            if !cell.marks().is_empty() {
                value = CLUSTER | self.clusters.len() as u32;
                let mut text = String::from(cell.ch);
                text.extend(cell.marks());
                // A cell has at most 31 characters, so at most 124 bytes.
                self.clusters.push(text.len() as u8);
                self.clusters.extend(text.as_bytes());
            }
            self.cells.push(value | width);
        }
    }
}

/// The frame's cursor, and what else belongs to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The row counts from the top of the view, so it can be outside.
    pub cursor_row: usize,
    /// The column.
    pub cursor_col: usize,
    /// Whether the program shows it.
    pub cursor_visible: bool,
    /// 0 is up to the page, then block, underline and bar.
    pub cursor_shape: u32,
    /// Whether the program wants it to blink. Only counts with a shape.
    pub cursor_blinks: bool,
    /// How many rows of scrollback are below the top of the view.
    pub offset: usize,
    /// The alternate screen is shown.
    pub alternate: bool,
}

/// A terminal and its frame.
pub struct Host {
    term: Term,
    scrollback: usize,
    name: String,
    colors: Colors,
    /// The number of the first row in view, counted as [`yeoul::Grid::dropped_rows`] says. None follows the output.
    top: Option<u64>,
    /// What the page draws.
    pub frame: Frame,
    /// The rows of the frame, and whether each changed since [`Host::drawn`].
    pub rows: Vec<(Shown, bool)>,
    /// The colours of the frame, as 0xRRGGBB.
    pub palette: [u32; COLORS],
    /// They changed since [`Host::drawn`].
    pub palette_changed: bool,
    /// The row that [`Host::read`] read.
    pub probe: Shown,
    scratch: Shown,
    /// What goes to the program.
    pub replies: Vec<u8>,
    /// The last title, if there was a new one.
    pub title: Option<String>,
    /// The last text for the clipboard, if there was one.
    pub copied: Option<String>,
    /// How often the bell rang.
    pub bells: u32,
    /// What the last call for a text gave.
    pub text: String,
    /// The most bytes of pictures, and the size of a cell in pixels. 0 bytes: the terminal knows no pictures.
    pictures: (usize, u16, u16),
    /// The pictures that [`Host::read_pictures`] has listed, each with a number that no other one gets.
    known: Vec<(Arc<Image>, u32)>,
    last_key: u32,
    /// How many places [`Host::read_pictures`] found, and then [`PLACE`] numbers for each.
    pub places: Vec<u32>,
}

/// How many numbers describe a place of a picture: the picture's number, format (0 and 1 are pixels of 3 and 4 bytes, then
/// PNG, JPEG and GIF), width, height, address and length; the row in view and the column, how many rows and columns; where
/// the part shown is and how large, as four `f32` in cells; that part, in pixels; and its place in the order from the back.
pub const PLACE: usize = 19;

impl Host {
    /// A terminal. Sizes out of reason are cut.
    #[must_use]
    pub fn new(cols: usize, rows: usize, scrollback: usize) -> Host {
        let scrollback = scrollback.min(MAX_SCROLLBACK);
        Host {
            term: Term::new(cols.min(MAX_COLS), rows.min(MAX_ROWS), scrollback),
            scrollback,
            name: String::new(),
            colors: Colors::default(),
            top: None,
            frame: Frame::default(),
            rows: Vec::new(),
            palette: [0; COLORS],
            palette_changed: true,
            probe: Shown::default(),
            scratch: Shown::default(),
            replies: Vec::new(),
            title: None,
            copied: None,
            bells: 0,
            text: String::new(),
            pictures: (0, 0, 0),
            known: Vec::new(),
            last_key: 0,
            places: Vec::new(),
        }
    }

    /// The terminal itself.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// Back to a new terminal of the same size, with nothing in the scrollback.
    pub fn reset(&mut self) {
        self.term = Term::new(self.term.cols(), self.term.rows(), self.scrollback);
        self.term.set_host_name(&self.name);
        self.term.set_host_colors(self.colors.clone());
        let (limit, width, height) = self.pictures;
        self.set_pictures(limit, width, height);
        self.top = None;
    }

    /// Has the terminal keep up to `limit` bytes of pictures. How many cells one takes follows from the size of a cell in
    /// pixels, so that has to be the one that the program was told.
    pub fn set_pictures(&mut self, limit: usize, width: u16, height: u16) {
        self.pictures = (limit.min(MAX_PICTURES), width, height);
        self.term.set_image_limit(self.pictures.0);
        self.term.set_cell_size(width, height);
    }

    /// Tells programs how many pixels a cell has, and keeps what [`Host::set_pictures`] said about pictures.
    pub fn set_cell_size(&mut self, width: u16, height: u16) {
        self.set_pictures(self.pictures.0, width, height);
    }

    /// Lists the pictures in view and in so many rows above and below it, from the back to the front, in `places`.
    pub fn read_pictures(&mut self, above: usize, below: usize) {
        let offset = self.offset() as isize;
        let (above, below) = (above.min(MAX_ROWS) as isize, below.min(MAX_ROWS) as isize);
        let found = if self.pictures.0 == 0 {
            Vec::new()
        } else {
            self.term
                .pictures(-offset - above..self.term.rows() as isize - offset + below)
        };
        // Those that only this list still has.
        self.known.retain(|(image, _)| Arc::strong_count(image) > 1);
        self.places.clear();
        self.places.push(found.len() as u32);
        for place in &found {
            let image = &place.image;
            let known = self.known.iter().find(|(it, _)| Arc::ptr_eq(it, image));
            let key = if let Some((_, key)) = known {
                *key
            } else {
                self.last_key = self.last_key.saturating_add(1);
                self.known.push((Arc::clone(image), self.last_key));
                self.last_key
            };
            let format = match image.format {
                ImageFormat::Rgb => 0,
                ImageFormat::Rgba => 1,
                ImageFormat::Png => 2,
                ImageFormat::Jpeg => 3,
                ImageFormat::Gif => 4,
            };
            self.places.extend([
                key,
                format,
                image.width,
                image.height,
                image.data.as_ptr() as usize as u32,
                image.data.len() as u32,
                (place.line + offset) as i32 as u32,
                place.col as u32,
                place.rows as u32,
                place.cols as u32,
                (place.x as f32).to_bits(),
                (place.y as f32).to_bits(),
                (place.width as f32).to_bits(),
                (place.height as f32).to_bits(),
                place.source.x,
                place.source.y,
                place.source.width,
                place.source.height,
                place.z as u32,
            ]);
        }
    }

    /// The picture with a number from `places`, while the terminal still has it.
    #[must_use]
    pub fn picture(&self, key: u32) -> Option<&Image> {
        let known = self.known.iter().find(|(_, it)| *it == key);
        known.map(|(image, _)| &**image)
    }

    /// The name for XTVERSION.
    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
        self.term.set_host_name(name);
    }

    /// The colours that the page draws with: the first 16 of the palette, foreground, background and cursor.
    pub fn set_colors(&mut self, rgb: &[(u8, u8, u8); 19]) {
        let mut ansi = [(0, 0, 0); 16];
        ansi.copy_from_slice(&rgb[..16]);
        let mut colors = Colors::from_ansi(&ansi);
        colors.set(Slot::Foreground, rgb[16]);
        colors.set(Slot::Background, rgb[17]);
        colors.set(Slot::Cursor, rgb[18]);
        self.colors = colors.clone();
        self.term.set_host_colors(colors);
    }

    /// Changes how much scrollback is kept.
    pub fn set_scrollback(&mut self, scrollback: usize) {
        self.scrollback = scrollback.min(MAX_SCROLLBACK);
        self.term.set_scrollback(self.scrollback);
    }

    /// Changes the size. A view into the scrollback stays about where it is.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let offset = self.offset();
        self.term.resize(cols.min(MAX_COLS), rows.min(MAX_ROWS));
        self.scroll_to(offset);
    }

    /// Gives `bytes` to the terminal. What it asks of the page is then in `replies`, `title`,
    /// `copied` and `bells`.
    pub fn feed(&mut self, bytes: &[u8]) {
        // The picture before a program starts on the next one is complete, and it may be the only complete one for a
        // while. One for each call is enough, as the page draws at most one.
        let at = last_start_of_update(bytes);
        self.apply(&bytes[..at]);
        if at > 0 && at < bytes.len() {
            self.look(false);
        }
        self.apply(&bytes[at..]);
    }

    fn apply(&mut self, bytes: &[u8]) {
        for event in self.term.feed(bytes) {
            match event {
                Event::Title(title) => self.title = Some(title),
                Event::Copy(text) => self.copied = Some(text),
                Event::Bell => self.bells = self.bells.saturating_add(1),
                Event::Reply(text) => {
                    if self.replies.len() + text.len() <= MAX_REPLIES {
                        self.replies.extend(text.as_bytes());
                    }
                }
            }
        }
    }

    /// The number of the first row that isn't in the scrollback.
    fn screen_top(&self) -> u64 {
        let grid = self.term.main_grid();
        grid.dropped_rows() + grid.history_len() as u64
    }

    /// How many rows of scrollback are below the top of the view.
    #[must_use]
    pub fn offset(&self) -> usize {
        match self.top {
            Some(top) if !self.term.modes().alt_screen => {
                let offset = self.screen_top().saturating_sub(top);
                usize::try_from(offset)
                    .unwrap_or(usize::MAX)
                    .min(self.term.main_grid().history_len())
            }
            _ => 0,
        }
    }

    /// Moves the view so that `offset` rows of scrollback are below its top, or as many as there are.
    pub fn scroll_to(&mut self, offset: usize) {
        if self.term.modes().alt_screen {
            return;
        }
        let offset = offset.min(self.term.main_grid().history_len());
        self.top = (offset > 0).then(|| self.screen_top() - offset as u64);
    }

    /// Takes a new frame, unless a program is drawing one and the page doesn't `insist`. False if the frame is an old
    /// one.
    pub fn look(&mut self, insist: bool) -> bool {
        if self.term.modes().synchronized_output && !insist {
            return false;
        }
        let offset = self.offset();
        let count = self.term.rows();
        if self.rows.len() != count {
            self.rows.clear();
            for _ in 0..count {
                self.rows.push((Shown::default(), true));
            }
        }
        for at in 0..count {
            if let Some(row) = self.term.row(at as isize - offset as isize) {
                self.scratch.read(row);
                let (shown, changed) = &mut self.rows[at];
                if self.scratch != *shown {
                    std::mem::swap(&mut self.scratch, shown);
                    *changed = true;
                }
            }
        }
        for (at, kept) in self.palette.iter_mut().enumerate() {
            let slot = match at {
                256 => Slot::Foreground,
                257 => Slot::Background,
                258 => Slot::Cursor,
                index => Slot::Indexed(index as u8),
            };
            let (red, green, blue) = self.term.color(slot).unwrap_or_default();
            let rgb = u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue);
            if *kept != rgb {
                *kept = rgb;
                self.palette_changed = true;
            }
        }
        let (cursor, style) = (self.term.cursor(), self.term.cursor_style());
        self.frame = Frame {
            cursor_row: cursor.row + offset,
            cursor_col: cursor.col,
            cursor_visible: self.term.modes().cursor_visible,
            cursor_shape: style.map_or(0, |style| match style.shape {
                CursorShape::Block => 1,
                CursorShape::Underline => 2,
                CursorShape::Bar => 3,
            }),
            cursor_blinks: style.is_some_and(|style| style.blinking),
            offset,
            alternate: self.term.modes().alt_screen,
        };
        true
    }

    /// The page has drawn the frame.
    pub fn drawn(&mut self) {
        for (_, changed) in &mut self.rows {
            *changed = false;
        }
        self.palette_changed = false;
    }

    /// Reads a row into `probe`: `0..rows` are the screen, `-1` is the newest row of the scrollback.
    pub fn read(&mut self, line: isize) -> bool {
        match self.term.row(line) {
            Some(row) => {
                self.probe.read(row);
                true
            }
            None => false,
        }
    }

    /// The text from one cell to another one, both included, in `text`. The rows count as for [`Host::read`]. Rows that
    /// the terminal wrapped are one line. A `block` takes the same columns of each row.
    pub fn copy(&mut self, from: (isize, usize), to: (isize, usize), block: bool) {
        let mut out = String::new();
        let first = from.0.max(-(self.term.grid().history_len() as isize));
        let last = to.0.min(self.term.rows() as isize - 1);
        for line in first..=last {
            let Some(row) = self.term.row(line) else {
                continue;
            };
            let left = if block || line == from.0 { from.1 } else { 0 };
            let right = if block || line == to.0 {
                to.1
            } else {
                usize::MAX
            };
            let start = out.len();
            let pushed = usize::from(row.is_wide_pushed());
            let cols = self.term.cols() - pushed;
            for (col, cell) in row.cells().enumerate().take(cols) {
                if col > right {
                    break;
                }
                // Half a wide character is all of it. At the left end that is the half before.
                let next = cell.width == CellWidth::Wide && col + 1 == left;
                if (col >= left || next) && cell.width != CellWidth::Continuation {
                    out.push(cell.ch);
                    out.extend(cell.marks());
                }
            }
            let goes_on = row.is_wrapped() && !block;
            if !goes_on || line == last {
                let kept = out[start..].trim_end_matches(' ').len();
                out.truncate(start + kept);
            }
            if line < last && !goes_on {
                out.push('\n');
            }
            if out.len() > MAX_COPY {
                break;
            }
        }
        self.text = out;
    }

    /// The target of the hyperlink at a cell in `text`, or nothing.
    pub fn link(&mut self, line: isize, col: usize) {
        self.text.clear();
        if let Some(cell) = self.term.row(line).and_then(|row| row.cells().nth(col))
            && let Some(link) = self.term.hyperlink(cell.pen().link)
        {
            self.text.push_str(&link.uri);
        }
    }

    /// Moves the view so that a row is in it, if it isn't. The rows count as for [`Host::read`].
    pub fn reveal(&mut self, line: isize) {
        let (rows, offset) = (self.term.rows() as isize, self.offset() as isize);
        if line < -offset || line >= rows - offset {
            self.scroll_to((rows / 2 - line).max(0) as usize);
        }
    }

    /// The modes that matter to a page, as bits, in the order of `web/view/src/engine.ts`.
    #[must_use]
    pub fn modes(&self) -> u32 {
        let modes = self.term.modes();
        let list = [
            modes.bracketed_paste,
            modes.synchronized_output,
            modes.alt_screen,
            modes.focus_reporting,
            modes.mouse_click,
            modes.mouse_drag,
            modes.mouse_motion,
            modes.mouse_sgr,
            modes.mouse_utf8,
            modes.alternate_scroll,
            modes.application_cursor,
            modes.application_keypad,
            modes.linefeed_newline,
        ];
        let mut bits = 0;
        for (at, on) in list.into_iter().enumerate() {
            bits |= u32::from(on) << at;
        }
        let kitty = u32::from(self.term.grid().kitty_keyboard());
        bits | u32::from(modes.modify_other_keys) << 16 | kitty << 24
    }
}

/// Where the last `CSI ? 2026 h` starts, or the end.
fn last_start_of_update(bytes: &[u8]) -> usize {
    const START: &[u8] = b"\x1b[?2026h";
    // A plain loop, as it can see every byte.
    let mut at = bytes.len();
    while at > 0 {
        at -= 1;
        if bytes[at] == 0x1b && bytes[at..].starts_with(START) {
            return at;
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(shown: &Shown) -> String {
        let chars = shown.cells.iter().filter(|&&cell| cell & CONTINUATION == 0);
        let text: String = chars
            .map(|&cell| char::from_u32(cell & 0x1f_ffff).unwrap())
            .collect();
        text.trim_end().to_owned()
    }

    fn changed(host: &mut Host) -> Vec<usize> {
        host.look(false);
        let changed = host.rows.iter().enumerate();
        let changed = changed
            .filter_map(|(at, row)| row.1.then_some(at))
            .collect();
        host.drawn();
        changed
    }

    fn copied(host: &mut Host, from: (isize, usize), to: (isize, usize)) -> String {
        host.copy(from, to, false);
        host.text.clone()
    }

    #[test]
    fn only_changed_rows() {
        let mut host = Host::new(10, 3, 10);
        assert_eq!(changed(&mut host), [0, 1, 2]);
        assert_eq!(changed(&mut host), []);
        host.feed(b"\x1b[2;1Hab");
        assert_eq!(changed(&mut host), [1]);
        host.feed(b"\x1b[2;1Hab");
        assert_eq!(changed(&mut host), []);
        host.resize(10, 4);
        assert_eq!(changed(&mut host), [0, 1, 2, 3]);
    }

    #[test]
    fn the_view_stays_on_its_text() {
        let mut host = Host::new(10, 2, 5);
        host.feed(b"0\r\n1\r\n2\r\n3\r\n4");
        host.scroll_to(2);
        host.look(false);
        assert_eq!(text(&host.rows[0].0), "1");
        host.feed(b"\r\n5");
        host.look(false);
        assert_eq!((text(&host.rows[0].0), host.frame.offset), ("1".into(), 3));
        // Until its rows are gone.
        host.feed(b"\r\n6\r\n7\r\n8\r\n9");
        host.look(false);
        assert_eq!((text(&host.rows[0].0), host.frame.offset), ("3".into(), 5));
        host.scroll_to(0);
        host.look(false);
        assert_eq!(text(&host.rows[1].0), "9");
        host.scroll_to(99);
        assert_eq!(host.offset(), 5);
        // The alternate screen has no scrollback, and the view is back after it.
        host.feed(b"\x1b[?1049h");
        assert_eq!(host.offset(), 0);
        host.feed(b"\x1b[?1049l");
        assert_eq!(host.offset(), 5);
    }

    #[test]
    fn a_row_comes_into_view() {
        let mut host = Host::new(10, 4, 50);
        host.feed(&b"\r\n".repeat(40));
        let mut after = |line| {
            host.reveal(line);
            host.offset()
        };
        assert_eq!([after(3), after(0), after(-1)], [0, 0, 3]);
        // It is in view: nothing moves.
        assert_eq!([after(-3), after(0), after(-4)], [3, 3, 6]);
        assert_eq!([after(-99), after(3)], [37, 0]);
    }

    #[test]
    fn synchronized_output_keeps_the_frame() {
        let mut host = Host::new(10, 1, 0);
        host.feed(b"one\x1b[?2026h\rtwo");
        assert!(!host.look(false));
        assert_eq!(text(&host.rows[0].0), "one");
        host.feed(b"\x1b[?2026l");
        assert!(host.look(false));
        assert_eq!(text(&host.rows[0].0), "two");
        // A finished picture and the start of the next one in the same call.
        host.feed(b"\x1b[?2026h\rthree\x1b[?2026l\x1b[?2026h\rfour");
        assert!(!host.look(false));
        assert_eq!(text(&host.rows[0].0), "three");
        assert!(host.look(true));
        assert_eq!(text(&host.rows[0].0), "foure");
    }

    #[test]
    fn copies_lines_whole() {
        let mut host = Host::new(4, 4, 5);
        host.feed("abcdef  \r\n가나다\r\nx".as_bytes());
        // The rows are abcd, ef, 가나, 다, x: one is in the scrollback.
        assert_eq!(copied(&mut host, (-1, 0), (3, 3)), "abcdef\n가나다\nx");
        assert_eq!(copied(&mut host, (-1, 2), (0, 0)), "cde");
        // Either half of a wide character takes all of it.
        assert_eq!(copied(&mut host, (1, 1), (1, 2)), "가나");
        host.copy((-1, 1), (1, 2), true);
        assert_eq!(host.text, "bc\nf\n가나");
        // Far out of range.
        assert_eq!(copied(&mut host, (-99, 0), (99, 99)), "abcdef\n가나다\nx");
    }

    #[test]
    fn a_wide_character_that_did_not_fit_leaves_no_space() {
        let mut host = Host::new(5, 3, 5);
        host.feed("가나다".as_bytes());
        assert_eq!(copied(&mut host, (0, 0), (2, 0)), "가나다\n");
    }

    #[test]
    fn answers_have_a_limit() {
        let mut host = Host::new(10, 1, 0);
        for _ in 0..10 {
            host.feed(&b"\x1b[c".repeat(INPUT / 3));
        }
        assert!(host.replies.len() <= MAX_REPLIES);
    }

    #[test]
    fn clusters_and_links() {
        let mut host = Host::new(20, 1, 0);
        host.feed("e\u{301}\x1b]8;;http://a\x07x\x1b]8;;\x07".as_bytes());
        host.look(false);
        let row = &host.rows[0].0;
        assert_eq!(row.cells[0], CLUSTER);
        assert_eq!(
            row.clusters,
            [b"\x03".as_slice(), "e\u{301}".as_bytes()].concat()
        );
        assert_eq!(row.runs[RUN], 2);
        assert_ne!(row.runs[RUN + 4] >> 16, 0);
        host.link(0, 1);
        assert_eq!(host.text, "http://a");
        host.link(0, 5);
        assert_eq!(host.text, "");
    }

    #[test]
    fn pictures_in_view() {
        let mut host = Host::new(10, 4, 10);
        let red = b"\x1b_Ga=T,f=24,s=2,v=2;/wAA/wAA/wAA/wAA\x1b\\";
        host.feed(red);
        host.read_pictures(0, 0);
        assert_eq!(host.places, [0], "nobody asked for them");
        host.set_pictures(1 << 20, 1, 1);
        host.reset();
        host.feed(b"\n");
        host.feed(red);
        host.read_pictures(0, 0);
        assert_eq!((host.places[0], host.places.len()), (1, 1 + PLACE));
        let first = host.places[1..].to_vec();
        assert_eq!(first[..4], [1, 0, 2, 2]);
        assert_eq!(first[5..10], [12, 1, 0, 2, 2]);
        assert_eq!(first[12..], [2f32.to_bits(), 2f32.to_bits(), 0, 0, 2, 2, 0]);
        // The same one, two rows up, and then another one.
        host.feed(b"\r\n\n\n");
        host.feed(red);
        host.scroll_to(1);
        host.read_pictures(0, 0);
        assert_eq!(host.places[0], 2);
        assert_eq!((host.places[1], host.places[1 + PLACE]), (1, 2));
        // The first one is above the view once that is at the end again.
        host.scroll_to(0);
        let row = |host: &Host| host.places.get(7).map(|row| *row as i32);
        host.read_pictures(0, 0);
        assert_eq!((host.places[0], host.places[1]), (1, 2));
        host.read_pictures(3, 0);
        assert_eq!(
            (host.places[0], host.places[1], row(&host)),
            (2, 1, Some(-2))
        );
        host.feed(b"\x1b[2J\x1b[3J\x1b_Ga=d,d=A\x1b\\");
        host.read_pictures(0, 0);
        assert_eq!(host.places[0], 0);
    }

    #[test]
    fn colours_that_a_program_sets() {
        let mut host = Host::new(10, 1, 0);
        host.set_colors(&[(1, 2, 3); 19]);
        host.look(false);
        host.drawn();
        assert_eq!((host.palette[0], host.palette[257]), (0x01_0203, 0x01_0203));
        host.feed(b"\x1b]11;#ff0000\x07");
        host.look(false);
        assert!(host.palette_changed);
        assert_eq!(host.palette[257], 0xff_0000);
    }
}
