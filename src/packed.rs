//! How the scrollback keeps its rows.
//!
//! Nothing changes there any more, and most rows are short text in one style. So a row is its text as UTF-8 and the
//! columns where the style changes, without what is blank at the end. The rows of a block have theirs one after the
//! other, as two allocations for each row took longer than the rest of keeping it.

use crate::cell::Style;
use crate::link::LinkId;
use crate::row::{CONTINUATION, Line};
use crate::utf8;
use crate::width::char_width;
use std::collections::VecDeque;
use std::fmt;

/// How many rows a block has. A block goes when all of its rows have, so up to one less than this are kept for longer
/// than they are needed.
const ROWS: usize = 64;

/// The most full blocks. That is 4 billion rows, which take at least 48 GB.
const MAX_BLOCKS: usize = (1 << 26) - 1;

/// Before a cell whose columns [`char_width`] doesn't tell: it has one or two of them, and [`END`] comes after its
/// characters. The parser never gives these controls to the screen.
pub(crate) const ONE: char = '\u{80}';
pub(crate) const TWO: char = '\u{81}';
pub(crate) const END: char = '\u{82}';

/// A row that is kept like this.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Packed<'a> {
    /// The characters, each with its marks. The columns after them have spaces. How many columns a character has is
    /// not kept, as [`char_width`] knows it, other than for the cells between [`ONE`] or [`TWO`] and [`END`].
    ///
    /// Checked UTF-8.
    pub(crate) text: &'a [u8],
    pub(crate) runs: &'a [Run],
    pub(crate) wrapped: bool,
    pub(crate) pushed_wide: bool,
    /// Whether the text has such cells.
    pub(crate) clusters: bool,
}

/// Cells in the same style. Those after the last run have the default one.
#[derive(Clone, Copy)]
pub(crate) struct Run {
    /// The column after the last one.
    end: u32,
    /// Not as a [`Style`], which would have 4 bytes of every run lie unused.
    style: [u32; 4],
}

impl fmt::Debug for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.end, self.style().pen())
    }
}

impl Run {
    #[inline]
    pub(crate) fn new(end: usize, style: Style) -> Run {
        Run {
            end: end as u32,
            style: style.parts(),
        }
    }

    /// Whether it has the default style.
    #[inline]
    pub(crate) fn is_plain(&self) -> bool {
        let [fg, bg, underline, others] = self.style;
        fg | bg | underline | others == 0
    }

    #[inline]
    pub(crate) fn end(&self) -> usize {
        self.end as usize
    }

    #[inline]
    pub(crate) fn set_end(&mut self, end: usize) {
        self.end = end as u32;
    }

    #[inline]
    pub(crate) fn style(&self) -> Style {
        Style::from_parts(self.style)
    }
}

/// Gives the links that runs have to `change`, and puts what it returns in their place.
pub(crate) fn change_links(runs: &mut [Run], change: &mut impl FnMut(LinkId) -> LinkId) {
    for run in runs {
        Style::change_link_in(&mut run.style, change);
    }
}

/// Where a row ends in its block, and what else there is to know about it. 32 bits are enough for rows of 500,000
/// columns with 30 marks on each. A row that would end further on is kept as a blank one.
#[derive(Clone, Copy, Debug)]
struct Entry {
    text: u32,
    runs: u32,
    wrapped: bool,
    pushed_wide: bool,
    clusters: bool,
}

/// [`ROWS`] rows.
#[derive(Clone)]
struct Block {
    text: Box<[u8]>,
    runs: Box<[Run]>,
    rows: Box<[Entry]>,
}

/// The scrollback.
#[derive(Clone, Default)]
pub(crate) struct History {
    /// Oldest first.
    full: VecDeque<Block>,
    /// The block that isn't full yet. It keeps its memory for the next one.
    text: Vec<u8>,
    runs: Vec<Run>,
    rows: Vec<Entry>,
    /// How many of the oldest rows in the first block are gone.
    gone: usize,
}

impl fmt::Debug for History {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rows = (0..self.len()).filter_map(|index| self.get(index));
        f.debug_list().entries(rows).finish()
    }
}

impl History {
    pub(crate) fn len(&self) -> usize {
        // It fits. Written like this, no check of that is left in a build that has them.
        let full = self.full.len().wrapping_mul(ROWS);
        full.wrapping_add(self.rows.len()).wrapping_sub(self.gone)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.full.is_empty() && self.rows.len() == self.gone
    }

    /// Row `index`, from the oldest one.
    pub(crate) fn get(&self, index: usize) -> Option<Packed<'_>> {
        if index >= self.len() {
            return None;
        }
        let index = index + self.gone;
        let (text, runs, rows) = match self.full.get(index / ROWS) {
            Some(block) => (&*block.text, &*block.runs, &*block.rows),
            None => (&self.text[..], &self.runs[..], &self.rows[..]),
        };
        let index = index % ROWS;
        let entry = rows.get(index)?;
        let (first, run) = start(rows, index);
        Some(Packed {
            text: &text[first..entry.text as usize],
            runs: &runs[run..entry.runs as usize],
            wrapped: entry.wrapped,
            pushed_wide: entry.pushed_wide,
            clusters: entry.clusters,
        })
    }

    pub(crate) fn push(&mut self, line: &Line) {
        let mut clusters = false;
        if line.is_spread() {
            clusters = self.push_spread(line);
        } else {
            // Often there is nothing to copy, and that would be a call too.
            let text = line.kept_text();
            if !text.is_empty() {
                utf8::append(&mut self.text, text);
            }
            let runs = line.kept_runs();
            if !runs.is_empty() {
                self.runs.extend_from_slice(runs);
            }
        }
        clusters &= self.keep_short();
        self.end_row(line.wrapped, line.pushed_wide, clusters);
    }

    /// Adds a row of text in the default style.
    pub(crate) fn push_text(&mut self, text: &[u8]) {
        let text = utf8::without_spaces(text);
        if !text.is_empty() {
            utf8::append(&mut self.text, text);
        }
        self.keep_short();
        self.end_row(false, false, false);
    }

    /// Adds the text and the runs of a row that is spread out. Returns whether it has cells that [`ONE`] or [`TWO`] marks.
    fn push_spread(&mut self, line: &Line) -> bool {
        self.push_runs(&line.styles[..line.used]);
        if line.clusters {
            return push_marked(line, &mut self.text);
        }
        line.push_bytes(&mut self.text);
        false
    }

    /// Takes back what was added for the next row if it would end too far on. Returns whether it is still there.
    #[inline]
    fn keep_short(&mut self) -> bool {
        if self.text.len() <= u32::MAX as usize && self.runs.len() <= u32::MAX as usize {
            return true;
        }
        let (text, runs) = start(&self.rows, self.rows.len());
        self.text.truncate(text);
        self.runs.truncate(runs);
        false
    }

    /// What is in the last block without a row is one now.
    #[inline]
    fn end_row(&mut self, wrapped: bool, pushed_wide: bool, clusters: bool) {
        let entry = Entry {
            text: self.text.len() as u32,
            runs: self.runs.len() as u32,
            wrapped,
            pushed_wide,
            clusters,
        };
        if self.rows.len() < ROWS - 1 {
            self.rows.push(entry);
        } else {
            self.close_block(entry);
        }
    }

    /// Adds the row that makes the last block a full one.
    #[inline(never)]
    fn close_block(&mut self, entry: Entry) {
        self.rows.push(entry);
        if self.full.len() == MAX_BLOCKS {
            self.full.pop_front();
            self.gone = 0;
        }
        // Copies, as cutting off what is left over would leave holes that nothing fits in.
        self.full.push_back(Block {
            text: Box::from(&self.text[..]),
            runs: Box::from(&self.runs[..]),
            rows: Box::from(&self.rows[..]),
        });
        self.text.clear();
        self.runs.clear();
        self.rows.clear();
    }

    fn push_runs(&mut self, styles: &[Style]) {
        let mut start = 0;
        while let Some(&style) = styles.get(start) {
            let len = styles[start + 1..].iter().position(|other| *other != style);
            let end = len.map_or(styles.len(), |len| start + 1 + len);
            if end < styles.len() || style != Style::default() {
                self.runs.push(Run::new(end, style));
            }
            start = end;
        }
    }

    /// Empties the last block.
    fn empty_last(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.rows.clear();
    }

    /// Drops the oldest row, if there is one.
    #[inline]
    pub(crate) fn drop_first(&mut self) {
        if self.is_empty() {
            return;
        }
        self.gone += 1;
        if self.gone == ROWS {
            self.full.pop_front();
            self.gone = 0;
        } else if self.is_empty() {
            self.gone = 0;
            self.empty_last();
        }
    }

    /// Takes the oldest row, `cols` wide.
    pub(crate) fn take_first(&mut self, cols: usize) -> Option<Line> {
        let line = self.get(0)?.unpack(cols);
        self.drop_first();
        Some(line)
    }

    /// Takes the newest one.
    pub(crate) fn take_last(&mut self, cols: usize) -> Option<Line> {
        let line = self.get(self.len().checked_sub(1)?)?.unpack(cols);
        if self.rows.is_empty() {
            self.open_block();
        } else {
            self.drop_last();
        }
        if self.is_empty() {
            self.gone = 0;
            self.empty_last();
        }
        Some(line)
    }

    /// Makes the newest full block the one that isn't full, without its last row.
    fn open_block(&mut self) {
        if let Some(block) = self.full.pop_back() {
            let kept = ROWS - 1;
            let (text, runs) = start(&block.rows, kept);
            self.text.clear();
            self.runs.clear();
            self.text.extend_from_slice(&block.text[..text]);
            self.runs.extend_from_slice(&block.runs[..runs]);
            self.rows.extend_from_slice(&block.rows[..kept]);
        }
    }

    /// Drops the last row of the block that isn't full.
    fn drop_last(&mut self) {
        self.rows.pop();
        let (text, runs) = start(&self.rows, self.rows.len());
        self.text.truncate(text);
        self.runs.truncate(runs);
    }

    pub(crate) fn clear(&mut self) {
        *self = History::default();
    }

    /// Gives the links that rows have to `change`, and puts what it returns in their place.
    pub(crate) fn change_links(&mut self, change: &mut impl FnMut(LinkId) -> LinkId) {
        // Not those of rows that are gone.
        let gone = if self.full.is_empty() { self.gone } else { 0 };
        let (_, first) = start(&self.rows, gone);
        let (one, other) = self.full.as_mut_slices();
        change_blocks(one, self.gone, change);
        change_blocks(other, 0, change);
        change_links(&mut self.runs[first..], change);
    }
}

/// The same for blocks, the first of which has `gone` rows that are gone.
fn change_blocks(blocks: &mut [Block], gone: usize, change: &mut impl FnMut(LinkId) -> LinkId) {
    let mut gone = gone;
    for block in blocks {
        let (_, first) = start(&block.rows, gone);
        change_links(&mut block.runs[first..], change);
        gone = 0;
    }
}

/// Where the text and the runs of row `index` of a block start.
fn start(rows: &[Entry], index: usize) -> (usize, usize) {
    match index.checked_sub(1) {
        Some(before) => (rows[before].text as usize, rows[before].runs as usize),
        None => (0, 0),
    }
}

impl Packed<'_> {
    /// The row as it was, `cols` wide.
    pub(crate) fn unpack(&self, cols: usize) -> Line {
        if !self.clusters {
            return Line::from_packed(self, cols);
        }
        let mut line = Line::blank(cols);
        line.has_clusters();
        let mut col = 0;
        let mut text = self.text;
        while !text.is_empty() {
            let (ch, width, mut marks, rest) = first_cell(text);
            // Never so, as the text has the columns of the row.
            if !matches!(width, 1 | 2) || width > cols - col {
                break;
            }
            line.put(col, ch, Style::default(), width);
            while let Some((mark, len)) = utf8::decode(marks) {
                line.mark(col, mark);
                marks = &marks[len..];
            }
            col += width;
            text = rest;
        }
        let mut start = 0;
        for run in self.runs {
            let end = run.end().min(cols).max(start);
            line.styles[start..end].fill(run.style());
            start = end;
        }
        line.used = col.max(start);
        line.wrapped = self.wrapped;
        line.pushed_wide = self.pushed_wide;
        line
    }

    /// Adds the characters to the end of `out`.
    #[inline]
    pub(crate) fn push_text(&self, out: &mut String) {
        if self.clusters {
            self.push_unmarked(out);
        } else {
            out.push_str(utf8::checked(self.text));
        }
    }

    /// The same without the controls that mark cells.
    #[cold]
    fn push_unmarked(&self, out: &mut String) {
        for part in utf8::checked(self.text).split([ONE, TWO, END]) {
            out.push_str(part);
        }
    }
}

/// Adds the text of a row that may have such cells to `out`. Returns whether it has.
fn push_marked(line: &Line, out: &mut Vec<u8>) -> bool {
    let mut marks = &line.marks[..];
    let mut found = false;
    for (col, &ch) in line.chars[..line.text_end()].iter().enumerate() {
        if ch == CONTINUATION {
            continue;
        }
        let width = 1 + usize::from(line.is_continuation(col.saturating_add(1)));
        let mut marked = width != char_width(ch);
        let mut count = 0;
        while let Some(&(at, mark)) = marks.get(count)
            && at == col
        {
            marked |= char_width(mark) > 0;
            count += 1;
        }
        if marked {
            utf8::push(out, if width == 2 { TWO } else { ONE });
            found = true;
        }
        utf8::push(out, ch);
        let (here, rest) = marks.split_at(count);
        marks = rest;
        for &(_, mark) in here {
            utf8::push(out, mark);
        }
        if marked {
            utf8::push(out, END);
        }
    }
    found
}

/// The first character of the text of a row with its columns and its marks, and the text after them.
#[inline]
pub(crate) fn first_cell(text: &[u8]) -> (char, usize, &[u8], &[u8]) {
    let (ch, len) = utf8::decode(text).unwrap_or((' ', text.len()));
    if ch == ONE || ch == TWO {
        return marked_cell(1 + usize::from(ch == TWO), &text[len..]);
    }
    let mut end = len;
    while !starts_apart(&text[end..]) {
        match utf8::decode(&text[end..]) {
            Some((mark, len)) if char_width(mark) == 0 => end += len,
            _ => break,
        }
    }
    (ch, char_width(ch), &text[len..end], &text[end..])
}

/// Whether the first byte of `text` is enough to tell that no mark comes first, which it nearly always is.
#[inline]
pub(crate) fn starts_apart(text: &[u8]) -> bool {
    // That of U+0300 is 0xcc.
    match text {
        [0xcc..=0xff, ..] => utf8::is_common(text),
        _ => true,
    }
}

/// The cell whose characters `text` starts with, up to [`END`].
fn marked_cell(width: usize, text: &[u8]) -> (char, usize, &[u8], &[u8]) {
    let (ch, first) = utf8::decode(text).unwrap_or((' ', text.len()));
    let mut end = first;
    while let Some((mark, len)) = utf8::decode(&text[end..]) {
        if mark == END {
            return (ch, width, &text[first..end], &text[end + len..]);
        }
        end += len;
    }
    (ch, width, &text[first..end], &text[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(number: usize) -> Line {
        let mut line = Line::blank(8);
        line.put_text(0, 8, number.to_string().as_bytes(), Style::default());
        line.wrapped = number.is_multiple_of(3);
        line
    }

    /// Against a list, through all ways to add and to take away.
    #[test]
    fn rows_come_and_go() {
        let mut history = History::default();
        let mut expected: VecDeque<usize> = VecDeque::new();
        let mut number = 0;
        for (added, first, last) in [
            (1, 1, 0),
            (1, 0, 1),
            (64, 0, 1),
            (1, 63, 0),
            (0, 1, 0),
            (200, 70, 80),
            (30, 0, 80),
            (300, 299, 0),
            (0, 0, 1),
            (128, 128, 0),
            (128, 0, 128),
            (10, 4, 5),
        ] {
            for _ in 0..added {
                history.push(&line(number));
                expected.push_back(number);
                number += 1;
            }
            for _ in 0..first {
                history.drop_first();
                expected.pop_front();
            }
            for _ in 0..last {
                let line = history.take_last(8).unwrap();
                let number = expected.pop_back().unwrap();
                assert_eq!(line.wrapped, number.is_multiple_of(3));
                assert_eq!(line.packed().unwrap().text, number.to_string().as_bytes());
            }
            assert_eq!(history.len(), expected.len());
            assert!(history.gone < ROWS && history.full.len() <= expected.len() / ROWS + 1);
            for (index, number) in expected.iter().enumerate() {
                assert_eq!(
                    history.get(index).unwrap().text,
                    number.to_string().as_bytes()
                );
            }
            assert!(history.get(expected.len()).is_none());
        }
    }

    #[test]
    fn links_of_rows_that_are_gone_do_not_count() {
        let mut history = History::default();
        let mut style = Style::default();
        style.set_link(LinkId::from_number(1));
        for _ in 0..100 {
            let mut line = Line::blank(8);
            line.put_text(0, 8, b"ab", style);
            history.push(&line);
        }
        let mut count = 0;
        history.change_links(&mut |link| {
            count += 1;
            link
        });
        assert_eq!(count, 100);
        for _ in 0..70 {
            history.drop_first();
        }
        history.change_links(&mut |link| {
            count += 1;
            link
        });
        assert_eq!(count, 130);
    }
}
