//! The rows of a grid.

use crate::cell::{Attrs, Style};
use crate::link::LinkId;
use crate::packed::{self, Packed, Run};
use crate::read::{Cells, Runs, Styles};
use crate::utf8::{self, MAX_MARKS};
use crate::width::char_width;

/// In place of a character: the second half of the wide one before it.
pub(crate) const CONTINUATION: char = '\0';

/// One row of a grid, on the screen or in the scrollback.
///
/// The two halves of a wide character are always next to each other: whatever overwrites, erases or shifts one half
/// away turns the other into a blank.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    place: Place<'a>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Place<'a> {
    /// A row on the screen that is spread out.
    Spread(&'a Line),
    /// Any other, with the number of columns.
    Packed(Packed<'a>, usize),
}

impl<'a> Row<'a> {
    pub(crate) fn on_screen(line: &'a Line) -> Row<'a> {
        let place = match line.packed() {
            Some(packed) => Place::Packed(packed, line.cols),
            None => Place::Spread(line),
        };
        Row { place }
    }

    pub(crate) fn in_scrollback(packed: Packed<'a>, cols: usize) -> Row<'a> {
        let place = Place::Packed(packed, cols);
        Row { place }
    }

    /// The cells, one per column. Reading them allocates nothing.
    #[must_use]
    pub fn cells(self) -> Cells<'a> {
        Cells::new(self.place)
    }

    /// The columns with the same pen: each range with its pen, in order, up to the last column.
    #[must_use]
    pub fn runs(self) -> Runs<'a> {
        let (styles, cols) = match self.place {
            Place::Spread(line) => (Styles::Listed(&line.styles[..line.used]), line.cols()),
            Place::Packed(packed, cols) => (Styles::Runs(packed.runs), cols),
        };
        Runs {
            styles,
            at: 0,
            cols,
        }
    }

    /// Whether the text goes on in the next row because it reached the last column.
    #[must_use]
    pub fn is_wrapped(self) -> bool {
        match self.place {
            Place::Spread(line) => line.wrapped,
            Place::Packed(packed, _) => packed.wrapped,
        }
    }

    /// Whether the last cell is only empty because the wide character that came next did not fit in it.
    #[must_use]
    pub fn is_wide_pushed(self) -> bool {
        match self.place {
            Place::Spread(line) => line.pushed_wide,
            Place::Packed(packed, _) => packed.pushed_wide,
        }
    }

    /// The characters, without trailing spaces.
    #[must_use]
    pub fn text(self) -> String {
        let mut text = String::new();
        self.push_text(&mut text);
        text
    }

    /// Adds what [`Row::text`] gives to the end of `out`.
    pub fn push_text(self, out: &mut String) {
        match self.place {
            Place::Spread(line) => {
                let mut text = Vec::new();
                line.push_bytes(&mut text);
                out.push_str(utf8::checked(&text));
            }
            Place::Packed(packed, _) => packed.push_text(out),
        }
    }
}

/// Cells taken out of a row. Where only half of a wide character was among them, there is a space.
pub(crate) struct Part {
    chars: Vec<char>,
    styles: Vec<Style>,
    /// With the columns counted from the first cell here.
    marks: Vec<(usize, char)>,
    clusters: bool,
}

/// A row that can change.
///
/// Most rows are written from the left to the right and then only move up. For as long as that is so, a row is text and
/// runs as in the scrollback, so that printing and scrolling mostly copy bytes. The first thing that needs more than
/// adding to the end spreads it out into cells, and it stays like that until it is blank again.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    cols: usize,
    /// The characters of the first `used` columns, each with its marks. [`char_width`] tells the columns of each. Checked
    /// UTF-8, and empty if the row is spread out.
    text: Vec<u8>,
    /// Up to column `used`. No two that touch have the same style.
    runs: Vec<Run>,
    /// How many marks the last character of `text` has.
    stacked: usize,
    /// Whether the row is in what follows. What the cells hold is in one list for each kind, which is quicker to fill
    /// and to search than one list of cells. If not, the lists have blanks or, before they are first needed, nothing.
    spread: bool,
    /// The base characters, or [`CONTINUATION`].
    pub(crate) chars: Vec<char>,
    pub(crate) styles: Vec<Style>,
    /// The zero-width characters and the columns of the cells they are stacked on, in the order of the text.
    pub(crate) marks: Vec<(usize, char)>,
    /// Every cell from this one on is as in a new row. Most rows are short, so this saves looking at the rest.
    pub(crate) used: usize,
    pub(crate) wrapped: bool,
    pub(crate) pushed_wide: bool,
    /// A cell of mode 2027 may be here whose columns [`char_width`] of its characters doesn't tell.
    pub(crate) clusters: bool,
}

/// What a cell shows for `ch`: [`CONTINUATION`] is no character of a text. Nothing prints it, so this is for the proof
/// that it is never in the first column nor behind another one or a blank.
#[inline]
fn shown(ch: char) -> char {
    if ch == CONTINUATION {
        char::REPLACEMENT_CHARACTER
    } else {
        ch
    }
}

/// The same for a byte of ASCII. It is no control either.
#[inline]
fn visible(byte: u8) -> char {
    byte.max(b' ') as char
}

/// Puts `ch` into each of the cells.
fn fill_cells(cells: &mut [char], ch: char) {
    cells.fill(ch);
}

/// Cuts the cells to `cols` or fills them up with blanks.
fn pad_cells(cells: &mut Vec<char>, cols: usize) {
    cells.resize(cols, ' ');
}

/// Adds `more` to the end.
pub(crate) fn add_cells(cells: &mut Vec<char>, more: &[char]) {
    cells.extend_from_slice(more);
}

/// Shifts the cells to the right by `count` and blanks the gap.
fn shift_right(cells: &mut [char], count: usize) {
    let kept = cells.len() - count;
    cells.copy_within(..kept, count);
    fill_cells(&mut cells[..count], ' ');
}

/// Shifts the cells to the left by `count` and blanks the gap.
fn shift_left(cells: &mut [char], count: usize) {
    let kept = cells.len() - count;
    cells.copy_within(count.., 0);
    fill_cells(&mut cells[kept..], ' ');
}

/// Puts text into cells of which each takes one byte.
fn put_ascii(cells: &mut [char], text: &[u8]) {
    let mut cells = cells;
    let mut text = text;
    // Eight at a time, as Rattle makes no more of it than what is here.
    while let [a, b, c, d, e, f, g, h, more @ ..] = text
        && let [at_a, at_b, at_c, at_d, at_e, at_f, at_g, at_h, rest @ ..] = cells
    {
        *at_a = visible(*a);
        *at_b = visible(*b);
        *at_c = visible(*c);
        *at_d = visible(*d);
        *at_e = visible(*e);
        *at_f = visible(*f);
        *at_g = visible(*g);
        *at_h = visible(*h);
        text = more;
        cells = rest;
    }
    while let [byte, more @ ..] = text
        && let [at, rest @ ..] = cells
    {
        *at = visible(*byte);
        text = more;
        cells = rest;
    }
}

/// Puts text into cells that have no second half yet. [`utf8::decode`] never gives the character that stands for one.
fn put_wide(cells: &mut [char], text: &[u8]) {
    let mut at = 0;
    let mut cell = 0;
    while let Some((ch, size)) = utf8::decode(&text[at..]) {
        if let Some(place) = cells.get_mut(cell) {
            *place = ch;
            cell += 1;
        }
        if char_width(ch) == 2
            && let Some(place) = cells.get_mut(cell)
        {
            *place = CONTINUATION;
            cell += 1;
        }
        at += size;
    }
}

/// Like `fill`, which Rattle makes a loop of that takes twice as many instructions.
fn paint(styles: &mut [Style], style: Style) {
    let (fours, rest) = styles.as_chunks_mut::<4>();
    for four in fours {
        *four = [style; 4];
    }
    for one in rest {
        *one = style;
    }
}

/// Gives the links that styles have to `change`, and puts what it returns in their place.
fn change_links_of(styles: &mut [Style], change: &mut impl FnMut(LinkId) -> LinkId) {
    for style in styles {
        if !style.link().is_none() {
            style.set_link(change(style.link()));
        }
    }
}

impl Line {
    pub(crate) fn blank(cols: usize) -> Line {
        Line {
            cols,
            text: Vec::new(),
            runs: Vec::new(),
            stacked: 0,
            spread: false,
            chars: Vec::new(),
            styles: Vec::new(),
            marks: Vec::new(),
            used: 0,
            wrapped: false,
            pushed_wide: false,
            clusters: false,
        }
    }

    /// A row that is spread out and starts with these cells.
    pub(crate) fn from_cells(
        cols: usize,
        chars: &[char],
        styles: &[Style],
        clusters: bool,
    ) -> Line {
        let mut line = Line::blank(cols);
        line.used = chars.len();
        line.clusters = clusters;
        line.chars.reserve_exact(cols);
        add_cells(&mut line.chars, chars);
        pad_cells(&mut line.chars, cols);
        line.styles.reserve_exact(cols);
        line.styles.extend_from_slice(styles);
        line.styles.resize(cols, Style::default());
        line.spread = true;
        line
    }

    pub(crate) fn cols(&self) -> usize {
        self.cols
    }

    /// The row in the form of the scrollback, unless it is spread out.
    pub(crate) fn packed(&self) -> Option<Packed<'_>> {
        if self.spread {
            return None;
        }
        Some(Packed {
            text: self.kept_text(),
            runs: &self.runs,
            wrapped: self.wrapped,
            pushed_wide: self.pushed_wide,
            clusters: false,
        })
    }

    /// The text of a row that isn't spread out, without the spaces at its end.
    #[inline]
    pub(crate) fn kept_text(&self) -> &[u8] {
        utf8::without_spaces(&self.text)
    }

    /// The runs of such a row, without the last one if it has the default style.
    #[inline]
    pub(crate) fn kept_runs(&self) -> &[Run] {
        match &self.runs[..] {
            [runs @ .., last] if last.is_plain() => runs,
            runs => runs,
        }
    }

    /// Whether the row is in `chars`, `styles` and `marks`.
    #[inline]
    pub(crate) fn is_spread(&self) -> bool {
        self.spread
    }

    /// Makes `chars`, `styles` and `marks` what the row is in.
    #[inline]
    pub(crate) fn spread(&mut self) {
        if !self.spread {
            self.spread_out();
        }
    }

    fn spread_out(&mut self) {
        self.spread = true;
        self.chars.clear();
        pad_cells(&mut self.chars, self.cols);
        self.styles.clear();
        self.styles.resize(self.cols, Style::default());
        let mut col = 0;
        let mut base = 0;
        for ch in utf8::checked(&self.text).chars() {
            let width = char_width(ch);
            if width == 0 {
                self.marks.push((base, ch));
                continue;
            }
            // Never so, as `used` columns are what the text has.
            if width > self.cols - col {
                break;
            }
            base = col;
            self.chars[col] = ch;
            if width == 2 {
                self.chars[col + 1] = CONTINUATION;
            }
            col += width;
        }
        let mut start = 0;
        for run in &self.runs {
            let end = run.end().min(self.cols).max(start);
            self.styles[start..end].fill(run.style());
            start = end;
        }
        self.text.clear();
        self.runs.clear();
        self.stacked = 0;
    }

    /// Whether text at `col` only adds to the end of what isn't spread out.
    #[inline]
    fn takes_text(&self, col: usize) -> bool {
        !self.spread && col >= self.used
    }

    /// Fills up to `col` with blanks, if it is beyond the end.
    #[inline]
    fn pad(&mut self, col: usize) {
        if col > self.used {
            for _ in self.used..col {
                self.text.push(b' ');
            }
            self.used = col;
            self.end_run(Style::default());
        }
    }

    /// Notes the style of what was added to `text`, which now goes up to the column `used`.
    #[inline(always)]
    fn end_run(&mut self, style: Style) {
        let end = self.used;
        self.stacked = 0;
        if end == self.cols {
            self.end_changed();
        }
        if let Some(last) = self.runs.last_mut()
            && last.style() == style
        {
            last.set_end(end);
        } else {
            self.runs.push(Run::new(end, style));
        }
    }

    /// Gives the links that cells have to `change`, and puts what it returns in their place.
    pub(crate) fn change_links(&mut self, change: &mut impl FnMut(LinkId) -> LinkId) {
        packed::change_links(&mut self.runs, change);
        // Runs that differed in their links may not any more.
        self.runs.dedup_by(|next, run| {
            let same = next.style() == run.style();
            if same {
                run.set_end(next.end());
            }
            same
        });
        change_links_of(&mut self.styles, change);
    }

    /// The row as the scrollback had it. Without any cells of mode 2027.
    pub(crate) fn from_packed(packed: &Packed, cols: usize) -> Line {
        let text = utf8::checked(packed.text);
        let mut stacked = 0usize;
        let mut width = 0;
        for ch in text.chars() {
            let more = char_width(ch);
            // Never so, as the text is that of a row with these columns, which starts with no mark.
            if more > cols - width || more == 0 && width == 0 {
                return Line::blank(cols);
            }
            if more == 0 {
                stacked = stacked.saturating_add(1);
            } else {
                width += more;
                stacked = 0;
            }
        }
        let mut line = Line::blank(cols);
        line.text.extend_from_slice(text.as_bytes());
        line.runs.extend_from_slice(packed.runs);
        line.stacked = stacked;
        // The runs leave out the default style at the end, and the text its spaces there.
        let styled = packed.runs.last().map_or(0, Run::end).min(cols);
        line.used = width;
        if width < styled {
            line.stacked = 0;
            for _ in width..styled {
                line.text.push(b' ');
            }
            line.used = styled;
        } else if width > styled {
            line.runs.push(Run::new(width, Style::default()));
        }
        line.wrapped = packed.wrapped;
        line.pushed_wide = packed.pushed_wide;
        line
    }

    /// Whether the second half of a wide character is at `col`. For a row that is spread out.
    pub(crate) fn is_continuation(&self, col: usize) -> bool {
        0 < col && col < self.chars.len() && self.chars[col] == CONTINUATION
    }

    /// Notes that a cell of mode 2027 may be here whose columns [`char_width`] doesn't tell.
    pub(crate) fn has_clusters(&mut self) {
        self.spread();
        self.clusters = true;
    }

    /// Adds the characters of a row that is spread out to `out`, each with its marks, up to the last one that isn't a
    /// space without marks.
    pub(crate) fn push_bytes(&self, out: &mut Vec<u8>) {
        let end = self.text_end();
        let mut chars = &self.chars[..end];
        let mut marks = &self.marks[..];
        let mut col = 0;
        while let [ch, more @ ..] = chars {
            if *ch != CONTINUATION {
                utf8::push(out, *ch);
                while let [(at, mark), rest @ ..] = marks
                    && *at == col
                {
                    utf8::push(out, *mark);
                    marks = rest;
                }
            }
            chars = more;
            col += 1;
        }
    }

    /// The column after the last mark. This and what follows is for a row that is spread out.
    fn marked(&self) -> usize {
        self.marks
            .last()
            .map_or(0, |&(col, _)| col.saturating_add(1))
    }

    /// The column after the last character that isn't a space without marks.
    pub(crate) fn text_end(&self) -> usize {
        let mut end = self.used;
        while end > 0 && self.chars[end - 1] == ' ' {
            end -= 1;
        }
        self.marked().max(end).min(self.cols)
    }

    /// The column after the last cell with something to keep: other than a space whose rendition doesn't show.
    pub(crate) fn content_end(&self) -> usize {
        let mut end = self.used;
        while end > 0 && self.chars[end - 1] == ' ' && !self.styles[end - 1].shows() {
            end -= 1;
        }
        end.max(self.marked()).min(self.cols)
    }

    /// Whether the row is as [`Line::blank`] makes it.
    pub(crate) fn is_new(&self) -> bool {
        self.used == 0 && !self.spread && !self.wrapped && !self.pushed_wide
    }

    /// Whether nothing is in the row, not even spaces that ran on into the next one.
    pub(crate) fn is_unused(&self) -> bool {
        !self.wrapped
            && match self.packed() {
                Some(packed) => {
                    packed.text.is_empty() && !packed.runs.iter().any(|run| run.style().shows())
                }
                None => self.content_end() == 0,
            }
    }

    fn drop_marks(&mut self, start: usize, end: usize) {
        // Text comes from left to right, so there is nearly always nothing to drop.
        match self.marks.last() {
            Some(&(last, _)) if last >= start => {}
            _ => return,
        }
        let mut kept = 0;
        for at in 0..self.marks.len() {
            let (col, mark) = self.marks[at];
            if col < start || col >= end {
                self.marks[kept] = (col, mark);
                kept += 1;
            }
        }
        self.marks.truncate(kept);
    }

    /// If the edge before `col` runs through a wide character, blanks both halves.
    fn cut(&mut self, col: usize) {
        if self.is_continuation(col) {
            self.drop_marks(col - 1, col);
            self.chars[col - 1] = ' ';
            self.chars[col] = ' ';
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
        self.drop_marks(start, end);
        if end >= self.cols {
            self.end_changed();
        }
        self.used = self.used.max(end);
    }

    /// Takes all text out of a row that isn't spread out.
    fn empty(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.stacked = 0;
        self.used = 0;
    }

    /// Blanks `start..end`.
    pub(crate) fn erase(&mut self, start: usize, end: usize, style: Style) {
        let mut end = end.min(self.cols);
        if start >= end {
            return;
        }
        if !self.spread {
            if style == Style::default() && (start >= self.used || start == 0 && end >= self.used) {
                if end == self.cols {
                    self.end_changed();
                }
                if start < self.used {
                    self.empty();
                }
                return;
            }
            self.spread_out();
        }
        let used = self.used;
        self.open(start, end);
        if style == Style::default() && end >= used {
            end = used.max(start);
            // Nothing is there, so neither is half of a character.
            self.cut(end);
            self.used = used.min(start);
        }
        fill_cells(&mut self.chars[start..end], ' ');
        self.styles[start..end].fill(style);
        if self.used == 0 {
            self.marks.clear();
            self.spread = false;
            self.clusters = false;
        }
    }

    /// DECSEL and its like: what isn't protected in `start..end` becomes a space in the same style. A wide character goes
    /// as a whole.
    pub(crate) fn erase_unprotected(&mut self, start: usize, end: usize) {
        self.spread();
        for col in start..end.min(self.used) {
            let first = col - usize::from(self.is_continuation(col));
            if self.styles[first].is_protected() {
                continue;
            }
            self.cut(col);
            self.cut(col + 1);
            self.drop_marks(col, col + 1);
            self.chars[col] = ' ';
            if col + 1 == self.cols {
                self.end_changed();
            }
        }
    }

    /// Blanks the row.
    #[inline]
    pub(crate) fn clear(&mut self, style: Style) {
        if self.spread || !style.is_default() {
            self.erase(0, self.cols, style);
        } else {
            self.empty();
            self.end_changed();
        }
    }

    /// Puts a character of one column into every cell.
    pub(crate) fn fill(&mut self, ch: char) {
        self.spread();
        self.open(0, self.cols);
        fill_cells(&mut self.chars, shown(ch));
        self.styles.fill(Style::default());
    }

    /// Puts a character of `width` columns at `col`. It has to fit. If that isn't its [`char_width`], as with half a flag,
    /// the row has a cell of mode 2027 from then on.
    pub(crate) fn put(&mut self, col: usize, ch: char, style: Style, width: usize) {
        let plain = char_width(ch) == width;
        if plain && self.takes_text(col) {
            self.pad(col);
            utf8::push(&mut self.text, ch);
            self.used = col + width;
            self.end_run(style);
            return;
        }
        self.spread();
        self.open(col, col + width);
        if !plain {
            self.clusters = true;
        }
        self.chars[col] = shown(ch);
        self.styles[col] = style;
        if width == 2 {
            self.chars[col + 1] = CONTINUATION;
            self.styles[col + 1] = style;
        }
    }

    /// Puts the characters that `text` starts with at `col`, for as long as they end before `limit` and take a column.
    /// Returns their length in bytes and the column after them.
    #[inline]
    pub(crate) fn put_text(
        &mut self,
        col: usize,
        limit: usize,
        text: &[u8],
        style: Style,
    ) -> (usize, usize) {
        let was_spread = self.spread;
        let (len, cols, marks) = utf8::fit(text, limit - col, !was_spread);
        if len == 0 {
            return (0, col);
        }
        let end = col + cols;
        if self.takes_text(col) {
            if col > self.used {
                self.pad(col);
            }
            if len <= 16
                && let Some(more) = text.first_chunk::<16>()
            {
                // For a word this takes less time than a call that copies any number of bytes.
                let end = self.text.len() + len;
                self.text.extend_from_slice(more);
                self.text.truncate(end);
            } else {
                utf8::append(&mut self.text, &text[..len]);
            }
            self.used = end;
            self.end_run(style);
            self.stacked = marks;
            return (len, end);
        }
        // Marks have a list of their own there.
        let (len, cols, _) = if len == cols || was_spread {
            (len, cols, 0)
        } else {
            utf8::fit(text, limit - col, false)
        };
        let end = col + cols;
        let text = &text[..len];
        self.spread();
        self.open(col, end);
        let cells = &mut self.chars[col..end];
        if len == cols {
            put_ascii(cells, text);
        } else {
            fill_cells(cells, ' ');
            put_wide(cells, text);
        }
        paint(&mut self.styles[col..end], style);
        (len, end)
    }

    /// Makes `col..end` ready to be shifted.
    fn open_shift(&mut self, col: usize, end: usize) {
        self.spread();
        self.cut(col);
        self.cut(end);
        if end == self.cols {
            self.end_changed();
        }
        self.used = self.used.max(end);
    }

    /// Shifts the cells in `col..end` to the right by `count` and blanks the gap. What passes the end is lost.
    pub(crate) fn insert(&mut self, col: usize, end: usize, count: usize, style: Style) {
        let count = count.min(end - col);
        if count == 0 {
            return;
        }
        self.open_shift(col, end);
        self.cut(end - count);
        self.drop_marks(end - count, end);
        shift_right(&mut self.chars[col..end], count);
        let styles = &mut self.styles[col..end];
        styles.copy_within(..end - col - count, count);
        styles[..count].fill(style);
        for (at, _) in &mut self.marks {
            if *at >= col && *at < end {
                *at = at.saturating_add(count);
            }
        }
    }

    /// Removes `count` cells at `col`; the rest up to `end` moves left and blanks fill the gap.
    pub(crate) fn delete(&mut self, col: usize, end: usize, count: usize, style: Style) {
        let count = count.min(end - col);
        if count == 0 {
            return;
        }
        self.open_shift(col, end);
        self.cut(col + count);
        self.drop_marks(col, col + count);
        shift_left(&mut self.chars[col..end], count);
        let styles = &mut self.styles[col..end];
        styles.copy_within(count.., 0);
        styles[end - col - count..].fill(style);
        for (at, _) in &mut self.marks {
            if *at >= col && *at < end {
                *at = at.saturating_sub(count);
            }
        }
    }

    /// The cells `start..end`, of which there is at least one.
    pub(crate) fn part(&mut self, start: usize, end: usize) -> Part {
        self.spread();
        let mut chars = self.chars[start..end].to_vec();
        if chars[0] == CONTINUATION {
            chars[0] = ' ';
        }
        let mut whole = end;
        if self.is_continuation(end) {
            whole = end - 1;
            chars[whole - start] = ' ';
        }
        let mut marks = Vec::new();
        for &(col, mark) in &self.marks {
            if col >= start && col < whole {
                marks.push((col - start, mark));
            }
        }
        Part {
            chars,
            styles: self.styles[start..end].to_vec(),
            marks,
            clusters: self.clusters,
        }
    }

    /// Puts cells at `col`. They have to fit.
    pub(crate) fn put_part(&mut self, col: usize, part: &Part) {
        self.spread();
        let end = col + part.chars.len();
        self.open(col, end);
        self.clusters |= part.clusters;
        self.chars[col..end].copy_from_slice(&part.chars);
        self.styles[col..end].copy_from_slice(&part.styles);
        if !part.marks.is_empty() {
            let mut after = self.marks.len();
            while after > 0 && self.marks[after - 1].0 >= col {
                after -= 1;
            }
            let mut rest = self.marks.split_off(after);
            for &(at, mark) in &part.marks {
                self.marks.push((col.saturating_add(at), mark));
            }
            self.marks.append(&mut rest);
        }
    }

    /// Puts a character of one column into each of `start..end`.
    pub(crate) fn fill_part(&mut self, start: usize, end: usize, ch: char, style: Style) {
        self.spread();
        self.open(start, end);
        fill_cells(&mut self.chars[start..end], shown(ch));
        self.styles[start..end].fill(style);
    }

    /// Calls `change` for the attributes of the cells `start..end`, and of the other half of a wide character that is
    /// only half in there.
    pub(crate) fn change_attrs(&mut self, start: usize, end: usize, change: impl Fn(&mut Attrs)) {
        self.spread();
        let start = start - usize::from(self.is_continuation(start));
        let end = end + usize::from(self.is_continuation(end));
        for style in &mut self.styles[start..end] {
            let mut attrs = style.attrs();
            change(&mut attrs);
            style.set_attrs(attrs);
        }
        self.used = self.used.max(end);
    }

    /// Stacks a zero-width character on the cell at `col`, or on the wide character that `col` is the end of.
    pub(crate) fn mark(&mut self, col: usize, mark: char) {
        // The last cell of the text, which has at least one then.
        if !self.spread && col + 1 == self.used && char_width(mark) == 0 {
            if self.stacked < MAX_MARKS {
                utf8::push(&mut self.text, mark);
                self.stacked += 1;
            }
            return;
        }
        self.spread();
        let col = col - usize::from(self.is_continuation(col));
        // Text comes from left to right, so it's nearly always the last cell with marks.
        let mut end = self.marks.len();
        while end > 0 && self.marks[end - 1].0 > col {
            end -= 1;
        }
        let mut first = end;
        while first > 0 && self.marks[first - 1].0 == col {
            first -= 1;
        }
        if end - first < MAX_MARKS {
            self.marks.insert(end, (col, mark));
            if char_width(mark) != 0 {
                // [`char_width`] doesn't tell the columns of this cell.
                self.clusters = true;
            }
        }
        self.used = self.used.max(col + 1);
    }

    /// Adds marks to the character at `col`.
    pub(crate) fn mark_all(&mut self, col: usize, marks: &[char]) {
        for &mark in marks {
            self.mark(col, mark);
        }
    }

    pub(crate) fn marks_at(&self, col: usize) -> Vec<char> {
        let mut found = Vec::new();
        for &(at, mark) in &self.marks {
            if at == col {
                found.push(mark);
            }
        }
        found
    }

    /// Makes the cell at `col` two columns wide. The next column has to be there. The end of a wide one stays
    /// as it is.
    pub(crate) fn widen(&mut self, col: usize) {
        self.spread();
        if self.is_continuation(col) {
            return;
        }
        self.open(col + 1, col + 2);
        self.clusters = true;
        self.chars[col + 1] = CONTINUATION;
        self.styles[col + 1] = self.styles[col];
    }

    /// Cuts the row or fills it up with blanks.
    pub(crate) fn set_width(&mut self, cols: usize) {
        if cols == self.cols {
            return;
        }
        if self.used > cols {
            self.spread();
            self.drop_marks(cols, usize::MAX);
            self.used = cols;
        }
        if self.spread {
            self.cut(cols);
        }
        self.end_changed();
        self.cols = cols;
        if self.spread {
            pad_cells(&mut self.chars, cols);
            self.styles.resize(cols, Style::default());
        } else {
            self.chars = Vec::new();
            self.styles = Vec::new();
        }
    }
}
