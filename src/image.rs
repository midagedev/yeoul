//! Pictures: their bytes, and where on a screen they are.
//!
//! A place counts rows from the first one that a screen ever had, so text that scrolls takes its pictures along without
//! any work here. Only what moves a part of the screen has to say so.

use std::fmt;
use std::mem;
use std::ops::Range;
use std::sync::Arc;

/// The longest side of a picture, in pixels.
pub(crate) const MAX_SIDE: usize = 10_000;
/// The most bytes that one picture has. That is enough for the pixels of a 4K display.
pub(crate) const MAX_IMAGE: usize = 32 << 20;
/// How many pictures a screen keeps, and how many places for them.
pub(crate) const MAX_IMAGES: usize = 1024;
pub(crate) const MAX_PLACES: usize = 1024;
/// The most rows and columns that a picture covers.
pub(crate) const MAX_CELLS: usize = 1000;

/// What the bytes of an [`Image`] are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// Three bytes for each pixel, row by row from the top, without gaps.
    Rgb,
    /// Four bytes for each pixel. The last is the opacity, which the others aren't multiplied with.
    Rgba,
    /// A PNG file. Of files only the size was read; the rest can be anything.
    Png,
    /// A JPEG file.
    Jpeg,
    /// A GIF file.
    Gif,
}

/// A picture as the program sent it.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    /// What `data` is.
    pub format: ImageFormat,
    /// In pixels, from 1 to 10,000. For a file it is what its header says.
    pub width: u32,
    /// The same.
    pub height: u32,
    /// The pixels, exactly as many as there have to be, or the file.
    pub data: Vec<u8>,
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Image {
            format,
            width,
            height,
            data,
        } = self;
        write!(f, "{format:?} {width}x{height}, {} bytes", data.len())
    }
}

/// A part of a picture, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// The first column.
    pub x: u32,
    /// The first row.
    pub y: u32,
    /// How many columns, at least 1.
    pub width: u32,
    /// How many rows, at least 1.
    pub height: u32,
}

/// A picture on the screen, or a piece of one.
///
/// The host draws `source` of `image` into the rectangle at `x`, `y`, as large as `width` and `height` say, and shows of
/// that only what is in the `rows` and `cols` from `line` and `col` on. All of these are in cells, so they hold for any
/// size of the font.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// The picture.
    pub image: Arc<Image>,
    /// The number that the program gave the picture, or 0.
    pub id: u32,
    /// The number that the program gave this place for it, or 0.
    pub placement: u32,
    /// The first row, as [`crate::Term::row`] counts. It can be one that the scrollback no longer has, and the last ones
    /// can be below the screen.
    pub line: isize,
    /// The first column.
    pub col: usize,
    /// How many rows it covers.
    pub rows: usize,
    /// How many columns.
    pub cols: usize,
    /// Where the left edge of `source` is, from the left of `col`. Below 0 if this is a piece without that edge.
    pub x: f64,
    /// Where the top edge is, from the top of `line`.
    pub y: f64,
    /// How wide `source` is.
    pub width: f64,
    /// How high.
    pub height: f64,
    /// The part of the picture that is shown.
    pub source: Source,
    /// Pictures with a higher number are drawn over others. Those below 0 are under the text, and those below
    /// -1,073,741,824 also under the backgrounds that aren't the default one.
    pub z: i32,
    /// The picture is the content of its cells, as sixels are: what is written there takes its place.
    pub in_cells: bool,
    /// It isn't on the screen itself: cells with U+10EEEE show parts of it. [`crate::Term::pictures`] has those parts
    /// instead.
    pub is_virtual: bool,
}

/// A picture that a screen keeps.
#[derive(Clone, Debug)]
pub(crate) struct Stored {
    /// Its own, unlike `id`, which is 0 if the program gave none.
    key: u64,
    pub(crate) id: u32,
    pub(crate) number: u32,
    pub(crate) image: Arc<Image>,
}

/// A place, as in [`Placement`].
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub(crate) key: u64,
    pub(crate) placement: u32,
    pub(crate) row: u64,
    pub(crate) col: usize,
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) source: Source,
    pub(crate) z: i32,
    pub(crate) in_cells: bool,
    pub(crate) is_virtual: bool,
}

impl Stored {
    pub(crate) fn key(&self) -> u64 {
        self.key
    }
}

impl Place {
    pub(crate) fn end(&self) -> u64 {
        self.row.saturating_add(self.rows as u64)
    }

    /// Whether it shows anything in these rows and columns.
    pub(crate) fn meets(&self, rows: &Range<u64>, cols: &Range<usize>) -> bool {
        !self.is_virtual
            && self.row < rows.end
            && rows.start < self.end()
            && self.col < cols.end
            && cols.start < self.col + self.cols
    }

    /// Only these of its rows and columns. There has to be at least one of each.
    fn part(&self, rows: Range<u64>, cols: Range<usize>) -> Place {
        Place {
            row: rows.start,
            col: cols.start,
            rows: (rows.end - rows.start) as usize,
            cols: cols.end - cols.start,
            x: self.x - (cols.start - self.col) as f64,
            y: self.y - (rows.start - self.row) as f64,
            ..self.clone()
        }
    }

    /// What is left without the cells in `rows` and `cols`, of which it has some: up to four pieces.
    fn without(&self, rows: &Range<u64>, cols: &Range<usize>, out: &mut Vec<Place>) {
        let (left, right) = (self.col, self.col + self.cols);
        let (top, end) = (self.row, self.end());
        let (from, to) = (top.max(rows.start), end.min(rows.end));
        if top < from {
            out.push(self.part(top..from, left..right));
        }
        if left < cols.start {
            out.push(self.part(from..to, left..cols.start));
        }
        if cols.end < right {
            out.push(self.part(from..to, cols.end..right));
        }
        if to < end {
            out.push(self.part(to..end, left..right));
        }
    }
}

/// Whether one of `places` is of the picture with this key.
fn shows(places: &[Place], key: u64) -> bool {
    let mut rest = places;
    while let [place, more @ ..] = rest {
        if place.key == key {
            return true;
        }
        rest = more;
    }
    false
}

/// The pictures of one screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pictures {
    /// Oldest first.
    pub(crate) stored: Vec<Stored>,
    /// The same.
    pub(crate) places: Vec<Place>,
    next: u64,
}

impl Pictures {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.stored.is_empty()
    }

    /// Whether anything that is written could cover a picture.
    pub(crate) fn any_in_cells(&self) -> bool {
        self.places.iter().any(|place| place.in_cells)
    }

    /// The row after the last one with a picture.
    pub(crate) fn end(&self) -> u64 {
        let mut end = 0;
        for place in &self.places {
            if !place.is_virtual {
                end = place.end().max(end);
            }
        }
        end
    }

    pub(crate) fn bytes(&self) -> usize {
        let mut bytes = 0usize;
        for it in &self.stored {
            bytes = bytes.saturating_add(it.image.data.len());
        }
        bytes
    }

    /// Keeps a picture, in place of the one with the same `id`.
    pub(crate) fn add(&mut self, id: u32, number: u32, image: Image) -> u64 {
        if id != 0 {
            let old = self.stored.iter().position(|it| it.id == id);
            if let Some(at) = old {
                self.forget(at);
            }
        }
        if self.stored.len() == MAX_IMAGES {
            self.forget_one(None);
        }
        self.next = self.next.saturating_add(1);
        self.stored.push(Stored {
            key: self.next,
            id,
            number,
            image: Arc::new(image),
        });
        self.next
    }

    fn forget(&mut self, at: usize) {
        let key = self.stored.remove(at).key;
        self.places.retain(|place| place.key != key);
    }

    /// Drops the oldest picture that nothing shows, or else the oldest one, but not `kept`. False if there is none.
    pub(crate) fn forget_one(&mut self, kept: Option<u64>) -> bool {
        let unseen = |it: &Stored| !shows(&self.places, it.key);
        let mut stored = self.stored.iter();
        let at = match stored.position(|it| Some(it.key) != kept && unseen(it)) {
            Some(at) => at,
            // No two have the same key.
            None => match (self.stored.first(), kept) {
                (Some(it), Some(kept)) if it.key == kept => 1,
                _ => 0,
            },
        };
        if at >= self.stored.len() {
            return false;
        }
        self.forget(at);
        true
    }

    /// The newest picture with this number that the program gave, or with this one of its own.
    pub(crate) fn find(&self, id: u32, number: u32) -> Option<&Stored> {
        if id != 0 {
            return self.stored.iter().find(|it| it.id == id);
        }
        let mut newest = self.stored.iter().rev();
        newest.find(|it| number != 0 && it.number == number)
    }

    pub(crate) fn image(&self, key: u64) -> Option<&Stored> {
        self.stored.iter().find(|it| it.key == key)
    }

    /// An `id` for a picture that the program gave only a `number`. It follows from the pictures that are here, so another
    /// terminal with the same ones chooses the same.
    pub(crate) fn free_id(&self, number: u32) -> u32 {
        let first = 0x4000_0000 | (number & 0x3fff_ffff);
        let mut ids = first..=u32::MAX;
        ids.find(|&id| !self.stored.iter().any(|it| it.id == id))
            .unwrap_or(first)
    }

    pub(crate) fn place(&mut self, place: Place) {
        if place.placement != 0 && self.image(place.key).is_some_and(|it| it.id != 0) {
            self.places
                .retain(|it| it.key != place.key || it.placement != place.placement);
        }
        let mut places = mem::take(&mut self.places);
        places.push(place);
        self.set_places(places);
    }

    /// These are the places now, but for the oldest ones if there are too many. A picture that is shown nowhere else goes
    /// with its place.
    fn set_places(&mut self, mut places: Vec<Place>) {
        if places.len() <= MAX_PLACES {
            self.places = places;
            return;
        }
        let left = places.split_off(places.len() - MAX_PLACES);
        let mut at = 0;
        while let Some(it) = self.stored.get(at) {
            if shows(&places, it.key) && !shows(&left, it.key) {
                self.stored.remove(at);
            } else {
                at += 1;
            }
        }
        self.places = left;
    }

    /// Removes the places that `gone` says. A picture that is shown nowhere else goes with its place if the program has no
    /// number for it, or if it is to be `free`.
    pub(crate) fn remove(&mut self, free: bool, mut gone: impl FnMut(&Place, u32) -> bool) {
        let mut keys = Vec::new();
        let stored = &self.stored;
        self.places.retain(|place| {
            let id = stored.iter().find(|it| it.key == place.key);
            let gone = gone(place, id.map_or(0, |it| it.id));
            if gone && !keys.contains(&place.key) {
                keys.push(place.key);
            }
            !gone
        });
        if !keys.is_empty() {
            let places = &self.places;
            self.stored.retain(|it| {
                !keys.contains(&it.key) || !free && it.id != 0 || shows(places, it.key)
            });
        }
    }

    /// Drops the pictures that nothing shows and that `gone` says.
    pub(crate) fn remove_unseen(&mut self, gone: impl Fn(&Stored) -> bool) {
        let places = &self.places;
        self.stored.retain(|it| !gone(it) || shows(places, it.key));
    }

    /// Drops what is only in rows before `first`, which are gone for good.
    pub(crate) fn trim(&mut self, first: u64) {
        if (self.places.iter()).any(|place| !place.is_virtual && place.end() <= first) {
            self.remove(true, |place, _| !place.is_virtual && place.end() <= first);
        }
    }

    /// Something else is in these cells now. It can be the picture `new`, which has no place yet.
    pub(crate) fn cover(&mut self, rows: &Range<u64>, cols: &Range<usize>, new: Option<u64>) {
        let hit = |place: &Place| place.in_cells && place.meets(rows, cols);
        if rows.start >= rows.end || cols.start >= cols.end || !self.places.iter().any(hit) {
            return;
        }
        let mut left = Vec::new();
        for place in &self.places {
            if hit(place) {
                place.without(rows, cols, &mut left);
            } else {
                left.push(place.clone());
            }
        }
        self.set_places(left);
        // Without a number, nothing can show them again.
        self.remove_unseen(|it| it.id == 0 && Some(it.key) != new);
    }

    /// Cuts what is in cells and in rows on both sides of the edge before `row`.
    fn split(&mut self, row: u64) {
        let cut = |place: &Place| {
            place.in_cells && !place.is_virtual && place.row < row && row < place.end()
        };
        if !self.places.iter().any(cut) {
            return;
        }
        let mut parts = Vec::new();
        for place in &self.places {
            if cut(place) {
                let cols = place.col..place.col + place.cols;
                parts.push(place.part(place.row..row, cols.clone()));
                parts.push(place.part(row..place.end(), cols));
            } else {
                parts.push(place.clone());
            }
        }
        self.set_places(parts);
    }

    /// Rows are now `count` further from the first one, from `row` on.
    pub(crate) fn push_down(&mut self, row: u64, count: usize) {
        self.split(row);
        for place in &mut self.places {
            if place.row >= row {
                place.row = place.row.saturating_add(count as u64);
            }
        }
    }

    /// The rows move by `count` within `rows` and `cols`, and so do the pictures that are only there. What leaves is gone.
    /// `open` says that nothing is below, so that pictures can go on there. What of them is there moves too.
    pub(crate) fn scroll(
        &mut self,
        rows: Range<u64>,
        cols: Range<usize>,
        open: bool,
        count: usize,
        up: bool,
    ) {
        self.split(rows.start);
        if !open {
            self.split(rows.end);
        }
        let count = count as u64;
        let mut lost = false;
        for place in &mut self.places {
            let inside = !place.is_virtual
                && place.row >= rows.start
                && (open || place.end() <= rows.end)
                && place.col >= cols.start
                && place.col + place.cols <= cols.end;
            if !inside {
                continue;
            }
            let (row, end) = if up {
                // What is above the first row goes, and the rest is where it would be.
                let end = (place.end()).saturating_sub(count).max(rows.start);
                (place.row.saturating_sub(count).max(rows.start), end)
            } else {
                let end = place.end().saturating_add(count);
                (
                    place.row.saturating_add(count),
                    if open { end } else { end.min(rows.end) },
                )
            };
            if row >= end || !up && row >= rows.end {
                place.rows = 0;
                lost = true;
                continue;
            }
            if up {
                let cut = place.rows as u64 - (end - row);
                place.y -= cut as f64;
            }
            place.rows = (end - row) as usize;
            place.row = row;
        }
        if lost {
            self.remove(true, |place, _| place.rows == 0);
        }
    }
}

/// What kind of file `data` is and its size, if it is one of a picture.
pub(crate) fn identify(data: &[u8]) -> Option<(ImageFormat, u32, u32)> {
    let big = |at: usize| -> Option<u32> {
        let bytes = data.get(at..at + 4)?;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let (format, width, height) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        if data.get(12..16)? != b"IHDR" {
            return None;
        }
        (ImageFormat::Png, big(16)?, big(20)?)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        let size = data.get(6..10)?;
        let side = |at: usize| u32::from(size[at]) | u32::from(size[at + 1]) << 8;
        (ImageFormat::Gif, side(0), side(2))
    } else if data.starts_with(b"\xff\xd8\xff") {
        let (width, height) = jpeg_size(data)?;
        (ImageFormat::Jpeg, width, height)
    } else {
        return None;
    };
    const MAX: u32 = MAX_SIDE as u32;
    matches!((width, height), (1..=MAX, 1..=MAX)).then_some((format, width, height))
}

/// The number in the two bytes at `at`, the high one first.
fn two(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// Goes from one segment to the next up to the one with the size.
fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        if *data.get(at)? != 0xff {
            return None;
        }
        let kind = *data.get(at + 1)?;
        match kind {
            // Filling.
            0xff => {
                at += 1;
                continue;
            }
            // These have no length.
            0x01 | 0xd0..=0xd8 => {
                at += 2;
                continue;
            }
            _ => {}
        }
        // 0xc4, 0xc8 and 0xcc are among the frames' numbers but mean something else.
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            return Some((two(data, at + 7)?.into(), two(data, at + 5)?.into()));
        }
        // The pixels start, and there was no size.
        if matches!(kind, 0xd9 | 0xda) {
            return None;
        }
        at += 2 + usize::from(two(data, at + 2)?.max(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_of_files() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x01\0\0\0\0\x07";
        assert_eq!(identify(png), Some((ImageFormat::Png, 256, 7)));
        for len in 0..png.len() {
            assert_eq!(identify(&png[..len]), None);
        }
        let huge = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\xff\xff\xff\xff\0\0\0\x07";
        assert_eq!(identify(huge), None);
        let none = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\0\0\0\0\x07";
        assert_eq!(identify(none), None);
        assert_eq!(
            identify(b"GIF89a\x02\x01\x03\0"),
            Some((ImageFormat::Gif, 258, 3))
        );
        let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xff\xc4\0\x02\xff\xc2\0\x0b\x08\0\x05\0\x09";
        assert_eq!(identify(jpeg), Some((ImageFormat::Jpeg, 9, 5)));
        for len in 0..jpeg.len() {
            assert_eq!(identify(&jpeg[..len]), None);
        }
        assert_eq!(identify(b"\xff\xd8\xff\xda\0\x02\xff\xc0"), None);
        assert_eq!(identify(b"<svg/>"), None);
    }
}
