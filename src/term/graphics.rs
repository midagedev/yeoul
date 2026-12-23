//! Pictures in the three ways that programs send them: kitty's graphics protocol
//! (<https://sw.kovidgoyal.net/kitty/graphics-protocol/>), sixel, and iTerm2's OSC 1337
//! (<https://iterm2.com/documentation-images.html>).
//!
//! Files on the machine are never read, so of kitty's ways to send a picture there is only the one in the sequence itself.

use super::Screen;
use crate::base64;
use crate::image::{self, Image, ImageFormat, MAX_CELLS, MAX_SIDE, Source};
use crate::image::{MAX_IMAGE, Pictures, Place, Placement};
use crate::inflate;
use crate::parser::Params;
use crate::placeholder::Tile;
use crate::sixel;
use std::ops::Range;

/// The size of a cell in pixels if the host doesn't say.
const CELL: (u16, u16) = (10, 20);

type Failure = &'static str;

/// A command of kitty's protocol. What isn't given is 0.
#[derive(Clone, Debug, Default)]
struct Command {
    action: u8,
    quiet: u32,
    id: u32,
    number: u32,
    placement: u32,
    format: u32,
    medium: u8,
    compression: u8,
    more: bool,
    /// The size of the pixels that are sent.
    size: (u32, u32),
    source: [u32; 4],
    /// Where in the first cell it starts.
    offset: (u32, u32),
    cols: u32,
    rows: u32,
    /// The cursor stays.
    stay: bool,
    is_virtual: bool,
    has_parent: bool,
    in_cells: bool,
    z: i32,
    delete: u8,
    /// It has nothing that a part after the first can't have.
    goes_on: bool,
}

impl Command {
    fn parse(text: &[u8]) -> Command {
        let mut it = Command {
            goes_on: true,
            ..Command::default()
        };
        for pair in text.split(|&byte| byte == b',') {
            let [key, b'=', value @ ..] = pair else {
                continue;
            };
            let letter = value.first().copied().unwrap_or(0);
            let (number, signed) = match value {
                [b'-', digits @ ..] => (0, -i64::from(number(digits))),
                _ => {
                    let number = number(value);
                    (number, i64::from(number))
                }
            };
            let signed = signed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            if !matches!(key, b'm' | b'q' | b'i' | b'I') {
                it.goes_on = false;
            }
            match key {
                b'a' => it.action = letter,
                b'q' => it.quiet = number,
                b'i' => it.id = number,
                b'I' => it.number = number,
                b'p' => it.placement = number,
                b'f' => it.format = number,
                b't' => it.medium = letter,
                b'o' => it.compression = letter,
                b'm' => it.more = number != 0,
                b's' => it.size.0 = number,
                b'v' => it.size.1 = number,
                b'x' => it.source[0] = number,
                b'y' => it.source[1] = number,
                b'w' => it.source[2] = number,
                b'h' => it.source[3] = number,
                b'X' => it.offset.0 = number,
                b'Y' => it.offset.1 = number,
                b'c' => it.cols = number,
                b'r' => it.rows = number,
                b'C' => it.stay = number == 1,
                b'U' => it.is_virtual = number == 1,
                b'P' => it.has_parent = number != 0,
                b'B' => it.in_cells = number == 1,
                b'z' => it.z = signed,
                b'd' => it.delete = letter,
                _ => {}
            }
        }
        it
    }
}

/// The number that the digits at the start of `text` say, or the highest one.
fn number(text: &[u8]) -> u32 {
    let mut number = 0u32;
    for &byte in text {
        if !byte.is_ascii_digit() {
            break;
        }
        number = number
            .saturating_mul(10)
            .saturating_add(u32::from(byte - b'0'));
    }
    number
}

/// A picture of which more is to come.
#[derive(Clone, Debug, Default)]
struct Transfer {
    command: Command,
    data: Vec<u8>,
    /// What is wrong with it. The rest is then only read past.
    failure: Option<Failure>,
}

/// What a terminal needs for pictures besides the pictures.
#[derive(Clone, Debug, Default)]
pub(super) struct Graphics {
    /// The most bytes that all pictures have together. 0 if the host shows none.
    pub(super) limit: usize,
    /// The size of a cell in pixels, if the host has said it.
    pub(super) cell: Option<(u16, u16)>,
    /// Whether a picture may be the content of cells, so that whatever is written has to look.
    pub(super) in_cells: bool,
    /// DECSDM: sixels go to the corner of the screen and don't move the cursor.
    pub(super) sixel_display: bool,
    transfer: Option<Transfer>,
    /// What came with iTerm2's `MultipartFile`, and the parts so far.
    file: Option<(Vec<u8>, Vec<u8>)>,
}

/// Where the cursor goes after a picture.
#[derive(Clone, Copy, PartialEq)]
enum After {
    Stay,
    /// Behind the last cell, which can be in the row below.
    Behind,
    /// The same, but not in another row.
    Beside,
    /// The last row, in the column it was in.
    Below,
}

/// The size of a picture on the screen, in cells.
struct Extent {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Extent {
    /// How many whole cells it takes in one direction. What a rounding error adds doesn't count.
    fn cells(start: f64, length: f64) -> usize {
        ((start + length - 0.001).ceil() as usize).clamp(1, MAX_CELLS)
    }
}

impl Graphics {
    fn cell(&self) -> (f64, f64) {
        let (width, height) = self.cell.unwrap_or(CELL);
        (f64::from(width.max(1)), f64::from(height.max(1)))
    }

    /// How large `source` is if the program wants `cols` and `rows`, of which 0 leaves it open.
    fn extent(&self, source: Source, offset: (u32, u32), cols: u32, rows: u32) -> Extent {
        let (cell_width, cell_height) = self.cell();
        let x = (f64::from(offset.0) / cell_width).min(1.0 - 1.0 / cell_width);
        let y = (f64::from(offset.1) / cell_height).min(1.0 - 1.0 / cell_height);
        let most = MAX_CELLS as u32;
        let (cols, rows) = (f64::from(cols.min(most)), f64::from(rows.min(most)));
        let (width, height) = (
            f64::from(source.width) / cell_width,
            f64::from(source.height) / cell_height,
        );
        let (width, height) = match (cols > 0.0, rows > 0.0) {
            (true, true) => (cols - x, rows - y),
            (true, false) => (cols - x, height * (cols - x) / width),
            (false, true) => (width * (rows - y) / height, rows - y),
            (false, false) => (width, height),
        };
        Extent {
            x,
            y,
            width,
            height,
        }
    }
}

/// The part of `image` that a command asks for.
fn source(image: &Image, part: [u32; 4]) -> Option<Source> {
    let [x, y, width, height] = part;
    let (right, below) = (image.width.checked_sub(x)?, image.height.checked_sub(y)?);
    let width = if width == 0 { right } else { width.min(right) };
    let height = if height == 0 {
        below
    } else {
        height.min(below)
    };
    (width > 0 && height > 0).then_some(Source {
        x,
        y,
        width,
        height,
    })
}

impl Screen {
    pub(super) fn has_graphics(&self) -> bool {
        self.graphics.limit > 0
    }

    /// How many bytes one picture can have.
    fn most(&self) -> usize {
        self.graphics.limit.min(MAX_IMAGE)
    }

    pub(super) fn set_image_limit(&mut self, limit: usize) {
        self.graphics.limit = limit;
        self.limit_images(None);
        if limit == 0 {
            self.graphics.transfer = None;
            self.graphics.file = None;
        }
    }

    pub(super) fn image_bytes(&self) -> usize {
        self.main
            .pictures
            .bytes()
            .saturating_add(self.alt.pictures.bytes())
    }

    /// Drops pictures until the others keep to the limit, those of the screen that isn't shown first.
    fn limit_images(&mut self, kept: Option<u64>) {
        while self.image_bytes() > self.graphics.limit {
            let (shown, hidden) = if self.modes.alt_screen {
                (&mut self.alt, &mut self.main)
            } else {
                (&mut self.main, &mut self.alt)
            };
            if !hidden.pictures.forget_one(None) && !shown.pictures.forget_one(kept) {
                return;
            }
        }
    }

    fn keep_image(&mut self, id: u32, number: u32, image: Image) -> u64 {
        let key = self.grid_mut().pictures.add(id, number, image);
        self.limit_images(Some(key));
        key
    }

    /// These cells of the screen that is shown get something else.
    #[cold]
    #[inline(never)]
    pub(super) fn cover(&mut self, rows: Range<usize>, cols: Range<usize>) {
        self.grid_mut().cover_pictures(rows, cols);
        self.graphics.in_cells =
            self.main.pictures.any_in_cells() || self.alt.pictures.any_in_cells();
    }

    /// The same for columns of the cursor's row.
    #[cold]
    #[inline(never)]
    pub(super) fn cover_in_row(&mut self, first: usize, end: usize) {
        let row = self.cursor().row;
        self.cover(row..row + 1, first..end);
    }

    // Placing.

    /// Shows a picture at the cursor.
    fn show(&mut self, key: u64, source: Source, extent: &Extent, command: &Command, after: After) {
        let rows = Extent::cells(extent.y, extent.height);
        let cols = Extent::cells(extent.x, extent.width);
        self.cluster = None;
        let mut place = Place {
            key,
            placement: command.placement,
            row: 0,
            col: 0,
            rows,
            cols,
            x: extent.x,
            y: extent.y,
            width: extent.width,
            height: extent.height,
            source,
            z: command.z,
            in_cells: command.in_cells,
            is_virtual: command.is_virtual,
        };
        if place.is_virtual {
            self.grid_mut().pictures.place(place);
            return;
        }
        let (row, col) = (self.cursor().row, self.cursor().col);
        let (mut to_row, mut to_col) = (row + rows - 1, col + cols);
        match after {
            After::Stay => (to_row, to_col) = (row, col),
            After::Behind if to_col >= self.cols => (to_row, to_col) = (to_row + 1, 0),
            After::Behind | After::Beside => {}
            After::Below => to_col = col,
        }
        // Room is made first, as a picture that isn't all in the scroll region wouldn't move with it.
        let inside = self.is_inside();
        let end = if row < self.bottom {
            self.bottom
        } else {
            self.rows
        };
        let up = (to_row + 1).saturating_sub(end);
        if up > 0 && inside && !self.is_split() {
            self.make_room(up);
            place.row = self.grid().first_row().saturating_add(row as u64);
            let first = if self.top == 0 && !self.modes.alt_screen {
                // Its first rows are in the scrollback, as far as that goes back.
                self.main.dropped_rows()
            } else {
                self.grid().first_row().saturating_add(self.top as u64)
            };
            let cut = first.saturating_add(up as u64).saturating_sub(place.row) as usize;
            place.row = place
                .row
                .saturating_add(cut as u64)
                .saturating_sub(up as u64);
            place.rows = rows.saturating_sub(cut);
            place.y -= cut as f64;
        } else {
            place.row = self.grid().first_row().saturating_add(row as u64);
        }
        place.col = col;
        if after != After::Stay {
            self.move_to(to_row.min(end - 1), to_col);
        }
        self.keep_place(place);
    }

    /// Scrolls up by `count` rows, which can be more than the scroll region has.
    fn make_room(&mut self, count: usize) {
        let mut left = count;
        while left > 0 {
            let count = left.min(self.bottom - self.top);
            self.scroll_up(self.top, count);
            left -= count;
        }
    }

    fn keep_place(&mut self, place: Place) {
        if place.in_cells {
            // It takes the place of the pictures that were in its cells, and is found by whatever is written next.
            self.graphics.in_cells = true;
            let (rows, cols) = (place.row..place.end(), place.col..place.col + place.cols);
            self.grid_mut().cover_rows(rows, cols, Some(place.key));
        }
        if place.rows > 0 {
            self.grid_mut().pictures.place(place);
        }
    }

    /// Shows a picture without a number of its own as the content of cells.
    fn show_in_cells(&mut self, image: Image, size: (u32, u32), stretch: bool, after: After) {
        let Some(source) = source(&image, [0; 4]) else {
            return;
        };
        let mut extent = self.graphics.extent(source, (0, 0), size.0, size.1);
        if !stretch && size.0 > 0 && size.1 > 0 {
            // As large as fits in there.
            let other = self.graphics.extent(source, (0, 0), size.0, 0);
            extent = if other.height <= extent.height {
                other
            } else {
                self.graphics.extent(source, (0, 0), 0, size.1)
            };
        }
        let command = Command {
            in_cells: true,
            ..Command::default()
        };
        let key = self.keep_image(0, 0, image);
        self.show(key, source, &extent, &command, after);
    }

    // Kitty.

    pub(super) fn kitty_graphics(&mut self, text: &[u8], cut: bool) {
        let end = text.iter().position(|&byte| byte == b';');
        let (control, payload) = text.split_at(end.unwrap_or(text.len()));
        let payload = payload.get(1..).unwrap_or(b"");
        let command = Command::parse(control);
        if command.goes_on
            && let Some(mut transfer) = self.graphics.transfer.take()
            && (command.id == 0 || command.id == transfer.command.id)
        {
            if command.quiet > 0 {
                transfer.command.quiet = command.quiet;
            }
            transfer.command.more = command.more;
            self.transfer(transfer, payload, cut);
            return;
        }
        match command.action {
            0 | b't' | b'T' | b'q' => {
                let failure = if !matches!(command.medium, 0 | b'd') {
                    Some("EINVAL:only direct transmission is supported")
                } else if !matches!(command.compression, 0 | b'z') {
                    Some("EINVAL:unknown compression")
                } else if !matches!(command.format, 0 | 24 | 32 | 100) {
                    Some("EINVAL:unknown format")
                } else {
                    None
                };
                let transfer = Transfer {
                    command,
                    data: Vec::new(),
                    failure,
                };
                self.transfer(transfer, payload, cut);
            }
            b'p' => {
                let stored = self.grid().pictures.find(command.id, command.number);
                let found = stored.map(|it| (it.key(), it.id, source(&it.image, command.source)));
                let (id, result) = match found {
                    Some((key, id, Some(source))) => (id, self.put_picture(key, source, &command)),
                    Some((_, id, None)) => {
                        (id, Err("EINVAL:nothing of the image is in that rectangle"))
                    }
                    None => (command.id, Err("ENOENT:no such image")),
                };
                self.answer(&command, id, result);
            }
            b'd' => self.delete(&command),
            // The parts of an animation can be many. Only the last one gets the answer.
            _ if !command.more => {
                self.answer(&command, command.id, Err("EINVAL:unsupported action"));
            }
            _ => {}
        }
    }

    /// Adds a part, and does what the command says once it was the last one.
    fn transfer(&mut self, mut transfer: Transfer, payload: &[u8], cut: bool) {
        if transfer.failure.is_none() {
            match base64::decode(payload) {
                _ if cut
                    || transfer.data.len().saturating_add(payload.len() / 4 * 3)
                        > self.most().saturating_add(2) =>
                {
                    transfer.failure = Some("EFBIG:too much data");
                }
                Some(part) if transfer.data.is_empty() => transfer.data = part,
                Some(part) => transfer.data.extend_from_slice(&part),
                None => transfer.failure = Some("EINVAL:the data is not base64"),
            }
        }
        if transfer.failure.is_some() {
            transfer.data = Vec::new();
        }
        if transfer.command.more {
            self.graphics.transfer = Some(transfer);
            return;
        }
        let Transfer {
            command,
            data,
            failure,
        } = transfer;
        let image = match failure {
            Some(failure) => Err(failure),
            None => load(&command, data, self.most()),
        };
        let mut id = command.id;
        let result = match image {
            Err(failure) => Err(failure),
            Ok(_) if command.action == b'q' => Ok(()),
            Ok(image) => {
                if id == 0 && command.number != 0 {
                    id = self.grid().pictures.free_id(command.number);
                }
                let part = source(&image, command.source);
                match (command.action, part) {
                    (b'T', None) => Err("EINVAL:nothing of the image is in that rectangle"),
                    (b'T', Some(source)) => {
                        let key = self.keep_image(id, command.number, image);
                        self.put_picture(key, source, &command)
                    }
                    // Nothing could show it.
                    _ if id == 0 => Ok(()),
                    _ => {
                        self.keep_image(id, command.number, image);
                        Ok(())
                    }
                }
            }
        };
        self.answer(&command, id, result);
    }

    fn put_picture(&mut self, key: u64, source: Source, command: &Command) -> Result<(), Failure> {
        if command.has_parent {
            return Err("EINVAL:relative placements are not supported");
        }
        let Command {
            offset, cols, rows, ..
        } = *command;
        let extent = self.graphics.extent(source, offset, cols, rows);
        let after = if command.stay {
            After::Stay
        } else {
            After::Behind
        };
        self.show(key, source, &extent, command, after);
        Ok(())
    }

    /// An answer has only numbers from the question, and only goes to a program that gave the picture one.
    fn answer(&mut self, command: &Command, id: u32, result: Result<(), Failure>) {
        if id == 0 && command.number == 0 || command.quiet > u32::from(result.is_err()) {
            return;
        }
        let mut names = format!("i={id}");
        if command.number != 0 {
            names.push_str(&format!(",I={}", command.number));
        }
        if command.placement != 0 {
            names.push_str(&format!(",p={}", command.placement));
        }
        let text = result.err().unwrap_or("OK");
        self.reply(format!("\x1b_G{names};{text}\x1b\\"));
    }

    fn delete(&mut self, command: &Command) {
        let what = match command.delete {
            0 => b'a',
            what => what,
        };
        let free = what.is_ascii_uppercase();
        let (first, cols, rows) = (self.grid().first_row(), self.cols, self.rows);
        let screen = first..first.saturating_add(rows as u64);
        let (cursor_row, cursor_col) = (self.cursor().row, self.cursor().col);
        // The first row and column are 1.
        let [x, y, ..] = command.source;
        let row_at =
            |row: usize| first.saturating_add(row as u64)..first.saturating_add(row as u64 + 1);
        let (row, col) = (
            row_at((y as usize).max(1) - 1),
            (x as usize).max(1) - 1..(x as usize).max(1),
        );
        let pictures = &mut self.grid_mut().pictures;
        let only = |place: &Place| command.placement == 0 || place.placement == command.placement;
        let (low, high) = match what.to_ascii_lowercase() {
            b'a' => {
                pictures.remove(free, |place, _| place.meets(&screen, &(0..cols)));
                if free {
                    pictures.remove_unseen(|_| true);
                }
                return;
            }
            b'c' => {
                let (row, col) = (row_at(cursor_row), cursor_col..cursor_col + 1);
                return pictures.remove(free, |place, _| place.meets(&row, &col));
            }
            b'p' => return pictures.remove(free, |place, _| place.meets(&row, &col)),
            b'q' => {
                return pictures.remove(free, |place, _| {
                    place.z == command.z && place.meets(&row, &col)
                });
            }
            b'x' => return pictures.remove(free, |place, _| place.meets(&screen, &col)),
            b'y' => return pictures.remove(free, |place, _| place.meets(&row, &(0..cols))),
            b'z' => {
                return pictures.remove(free, |place, _| !place.is_virtual && place.z == command.z);
            }
            b'i' => (command.id, command.id),
            b'n' => {
                let id = pictures.find(0, command.number).map_or(0, |it| it.id);
                (id, id)
            }
            b'r' => (x, y),
            _ => return,
        };
        if high == 0 {
            return;
        }
        let ids = low.max(1)..=high;
        pictures.remove(free, |place, id| ids.contains(&id) && only(place));
        if free {
            pictures.remove_unseen(|it| ids.contains(&it.id));
        }
    }

    // Sixel.

    pub(super) fn sixel_picture(&mut self, text: &[u8], cut: bool) {
        if cut {
            return;
        }
        let Some(image) = sixel::decode(text, self.most()) else {
            return;
        };
        if self.graphics.sixel_display {
            let cursor = *self.cursor();
            self.move_to(0, 0);
            self.show_in_cells(image, (0, 0), true, After::Stay);
            *self.cursor_mut() = cursor;
        } else {
            self.show_in_cells(image, (0, 0), true, After::Below);
        }
    }

    // iTerm2.

    /// OSC 1337, after its number.
    pub(super) fn file(&mut self, text: &[u8], cut: bool) {
        if let Some(rest) = text.strip_prefix(b"File=") {
            let end = rest.iter().position(|&byte| byte == b':');
            if let Some(end) = end.filter(|_| !cut) {
                let data = base64::decode(&rest[end + 1..]);
                self.show_file(&rest[..end], data.unwrap_or_default());
            }
        } else if let Some(arguments) = text.strip_prefix(b"MultipartFile=") {
            let keep = !cut && arguments.len() <= 4096;
            self.graphics.file = keep.then(|| (arguments.to_vec(), Vec::new()));
        } else if let Some(part) = text.strip_prefix(b"FilePart=") {
            let most = self.most();
            if let Some((_, data)) = &mut self.graphics.file {
                match base64::decode(part) {
                    Some(part) if !cut && data.len().saturating_add(part.len()) <= most => {
                        data.extend_from_slice(&part);
                    }
                    _ => self.graphics.file = None,
                }
            }
        } else if text == b"FileEnd"
            && let Some((arguments, data)) = self.graphics.file.take()
        {
            self.show_file(&arguments, data);
        }
    }

    fn show_file(&mut self, arguments: &[u8], data: Vec<u8>) {
        let mut size = [b"auto".as_slice(); 2];
        // A file that isn't to be shown is one to download, which is not for this library to do.
        let (mut inline, mut stretch, mut stay) = (false, false, false);
        for argument in arguments.split(|&byte| byte == b';') {
            let end = argument.iter().position(|&byte| byte == b'=');
            let (name, value) = argument.split_at(end.unwrap_or(argument.len()));
            let value = value.get(1..).unwrap_or(b"");
            match name {
                b"inline" => inline = value == b"1",
                b"width" => size[0] = value,
                b"height" => size[1] = value,
                b"preserveAspectRatio" => stretch = value == b"0",
                b"doNotMoveCursor" => stay = value == b"1",
                _ => {}
            }
        }
        if !inline || data.len() > self.most() {
            return;
        }
        let Some((format, width, height)) = image::identify(&data) else {
            return;
        };
        let image = Image {
            format,
            width,
            height,
            data,
        };
        let (cell_width, cell_height) = self.graphics.cell();
        let mut cols = cells(size[0], cell_width, self.cols);
        let rows = cells(size[1], cell_height, self.rows);
        if cols == 0 && rows == 0 && f64::from(width) > cell_width * self.cols as f64 {
            // By itself it is no wider than the screen.
            cols = self.cols as u32;
        }
        let after = if stay { After::Stay } else { After::Beside };
        self.show_in_cells(image, (cols, rows), stretch, after);
    }

    /// XTSMGRAPHICS: how many colours a sixel picture can have, and how large it can be. Neither can be changed.
    pub(super) fn report_graphics(&mut self, params: &Params) {
        let item = params.get(0);
        let value = match item {
            1 => String::from("1024"),
            2 => format!("{MAX_SIDE};{MAX_SIDE}"),
            _ => return,
        };
        self.reply(match params.get(1) {
            // To read it, or the highest it can be.
            1 | 4 => format!("\x1b[?{item};0;{value}S"),
            _ => format!("\x1b[?{item};3S"),
        });
    }

    // Reading.

    /// The pictures in `lines`, those to draw first at the start.
    pub(super) fn pictures(&self, lines: Range<isize>) -> Vec<Placement> {
        let grid = self.grid();
        let pictures: &Pictures = &grid.pictures;
        let mut out = Vec::new();
        if pictures.places.is_empty() {
            return out;
        }
        let mut any_virtual = false;
        for place in &pictures.places {
            if place.is_virtual {
                any_virtual = true;
            } else if place.col < self.cols
                && let Some(mut place) = grid.placement(place)
                && place.line < lines.end
                && place.line.saturating_add(place.rows as isize) > lines.start
            {
                place.cols = place.cols.min(self.cols.saturating_sub(place.col));
                out.push(place);
            }
        }
        if any_virtual {
            for line in lines {
                let Some(row) = grid.row(line) else {
                    continue;
                };
                let mut left = None;
                for (cell, col) in row.cells().zip(0..self.cols) {
                    let before = left;
                    left = Tile::of(&cell, before);
                    let Some(tile) = left else {
                        continue;
                    };
                    let goes_on = before.is_some_and(|before| {
                        Tile {
                            col: before.col.saturating_add(1),
                            ..before
                        } == tile
                    });
                    if goes_on
                        && let Some(last) = out.last_mut()
                        && last.is_virtual
                        && last.line == line
                        && last.col.saturating_add(last.cols) == col
                    {
                        last.cols = last.cols.saturating_add(1);
                    } else {
                        out.extend(self.tile(pictures, tile, line, col));
                    }
                }
            }
            for place in &mut out {
                place.is_virtual = false;
            }
        }
        out.sort_by_key(|place| place.z);
        out
    }

    /// One cell of a picture that is made of characters. It is as large as fits, in the middle of its cells.
    fn tile(&self, pictures: &Pictures, tile: Tile, line: isize, col: usize) -> Option<Placement> {
        let stored = pictures.find(tile.image, 0)?;
        let place = pictures.places.iter().find(|place| {
            place.is_virtual
                && place.key == stored.key()
                && (tile.placement == 0 || tile.placement == place.placement)
        })?;
        if tile.row >= place.rows || tile.col >= place.cols {
            return None;
        }
        let mut out = self.main.placement(place).or(self.alt.placement(place))?;
        out.image = stored.image.clone();
        out.id = stored.id;
        let (cell_width, cell_height) = self.graphics.cell();
        let (width, height) = (
            f64::from(place.source.width) / cell_width,
            f64::from(place.source.height) / cell_height,
        );
        let scale = (place.cols as f64 / width).min(place.rows as f64 / height);
        out.width = width * scale;
        out.height = height * scale;
        out.x = (place.cols as f64 - out.width) / 2.0 - tile.col as f64;
        out.y = (place.rows as f64 - out.height) / 2.0 - tile.row as f64;
        (out.line, out.col, out.rows, out.cols) = (line, col, 1, 1);
        Some(out)
    }
}

/// The picture that the data of a command is.
fn load(command: &Command, mut data: Vec<u8>, most: usize) -> Result<Image, Failure> {
    let (mut width, mut height) = command.size;
    // A file has no depth of its own here.
    let (mut format, depth) = match command.format {
        24 => (ImageFormat::Rgb, 3),
        100 => (ImageFormat::Png, 0),
        _ => (ImageFormat::Rgba, 4),
    };
    let is_file = depth == 0;
    let mut len = most;
    if !is_file {
        const MAX: u32 = MAX_SIDE as u32;
        if !matches!((width, height), (1..=MAX, 1..=MAX)) {
            return Err("EINVAL:bad width or height");
        }
        len = width as usize * height as usize * depth;
        if len > most {
            return Err("EFBIG:the image is too large");
        }
    }
    if command.compression == b'z' {
        data = inflate::inflate(&data, len).ok_or("EINVAL:the data can not be inflated")?;
    }
    if is_file {
        (format, width, height) = image::identify(&data).ok_or("EBADPNG:not a PNG")?;
        if data.len() > most {
            return Err("EFBIG:the image is too large");
        }
    } else if data.len() < len {
        return Err("ENODATA:too little data for the size");
    }
    data.truncate(if is_file { data.len() } else { len });
    data.shrink_to_fit();
    Ok(Image {
        format,
        width,
        height,
        data,
    })
}

/// A size as iTerm2 has it: `N` cells, `Npx`, `N%` of `all` cells, or `auto`, which is 0.
fn cells(text: &[u8], cell: f64, all: usize) -> u32 {
    let end = text.iter().position(|byte| !byte.is_ascii_digit());
    let (digits, unit) = text.split_at(end.unwrap_or(text.len()));
    let number = f64::from(number(digits).min(100_000));
    match unit {
        _ if number == 0.0 => 0,
        b"" => number as u32,
        b"px" => (number / cell).ceil() as u32,
        b"%" => (number * all as f64 / 100.0).round().max(1.0) as u32,
        _ => 0,
    }
}
