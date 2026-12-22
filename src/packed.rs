//! How the scrollback keeps a row.
//!
//! Nothing changes there any more, and most rows are short text in one style. So a row is its text as UTF-8 and the
//! columns where the style changes, without what is blank at the end.

use crate::cell::Style;
use crate::row::{CONTINUATION, Line};
use crate::width::char_width;

/// Before a cell whose columns [`char_width`] doesn't tell: it has one or two of them, and [`END`] comes after its
/// characters. The parser never gives these controls to the screen.
pub(crate) const ONE: char = '\u{80}';
pub(crate) const TWO: char = '\u{81}';
pub(crate) const END: char = '\u{82}';

#[derive(Clone, Debug)]
pub(crate) struct Packed {
    /// The characters, each with its marks. The columns after them have spaces. How many columns a character has is
    /// not kept, as [`char_width`] knows it, other than for the cells between [`ONE`] or [`TWO`] and [`END`].
    pub(crate) text: Box<str>,
    pub(crate) runs: Box<[Run]>,
    pub(crate) wrapped: bool,
    pub(crate) pushed_wide: bool,
    /// Whether the text has such cells.
    clusters: bool,
}

/// Cells in the same style. Those after the last run have the default one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    /// The column after the last one.
    pub(crate) end: u32,
    pub(crate) style: Style,
}

impl Packed {
    pub(crate) fn new(line: &Line) -> Packed {
        let mut runs = Vec::new();
        let styles = &line.styles[..line.used];
        let mut start = 0;
        while let Some(&style) = styles.get(start) {
            let len = styles[start..].iter().position(|other| *other != style);
            let end = len.map_or(styles.len(), |len| start + len);
            if end < styles.len() || style != Style::default() {
                runs.push(Run {
                    end: end as u32,
                    style,
                });
            }
            start = end;
        }
        let clusters = if line.clusters { clusters(line) } else { None };
        Packed {
            clusters: clusters.is_some(),
            text: clusters.unwrap_or_else(|| line.text()).into_boxed_str(),
            runs: runs.into_boxed_slice(),
            wrapped: line.wrapped,
            pushed_wide: line.pushed_wide,
        }
    }

    /// The row as it was, `cols` wide.
    pub(crate) fn unpack(&self, cols: usize) -> Line {
        let mut line = Line::blank(cols, Style::default());
        let mut col = 0;
        let mut text = &self.text[..];
        while !text.is_empty() {
            let (ch, width, marks, rest) = first_cell(text);
            line.put(col, ch, Style::default(), width);
            for mark in marks.chars() {
                line.mark(col, mark);
            }
            col += width;
            text = rest;
        }
        let mut start = 0;
        for run in &self.runs {
            let end = run.end as usize;
            line.styles[start..end].fill(run.style);
            start = end;
        }
        line.used = col.max(start);
        line.wrapped = self.wrapped;
        line.pushed_wide = self.pushed_wide;
        line.clusters = self.clusters;
        line
    }

    /// Adds the characters to the end of `out`.
    pub(crate) fn push_text(&self, out: &mut String) {
        if !self.clusters {
            out.push_str(&self.text);
            return;
        }
        for ch in self.text.chars() {
            if !matches!(ch, ONE | TWO | END) {
                out.push(ch);
            }
        }
    }
}

/// The text of a row that has such cells, or `None` if there are none after all.
fn clusters(line: &Line) -> Option<String> {
    let mut found = false;
    let mut text = String::new();
    let mut marks = &line.marks[..];
    for (col, &ch) in line.chars[..line.text_end()].iter().enumerate() {
        if ch == CONTINUATION {
            continue;
        }
        let (here, rest) = marks.split_at(marks.partition_point(|&(at, _)| at == col));
        marks = rest;
        let width = 1 + usize::from(line.is_continuation(col + 1));
        let marked = width != char_width(ch) || here.iter().any(|&(_, mark)| char_width(mark) > 0);
        if marked {
            text.push(if width == 2 { TWO } else { ONE });
            found = true;
        }
        text.push(ch);
        for &(_, mark) in here {
            text.push(mark);
        }
        if marked {
            text.push(END);
        }
    }
    found.then_some(text)
}

/// The first character of the text of a row with its columns and its marks, and the text after them.
pub(crate) fn first_cell(text: &str) -> (char, usize, &str, &str) {
    let mut chars = text.chars();
    let ch = chars.next().unwrap_or(' ');
    let rest = chars.as_str();
    if ch == ONE || ch == TWO {
        let width = 1 + usize::from(ch == TWO);
        let ch = chars.next().unwrap_or(' ');
        let (marks, rest) = chars.as_str().split_once(END).unwrap_or(("", ""));
        return (ch, width, marks, rest);
    }
    let width = char_width(ch);
    // The controls have no columns, but no mark is that low.
    let next = rest.find(|ch| char_width(ch) > 0 || ch < '\u{a0}');
    let (marks, rest) = rest.split_at(next.unwrap_or(rest.len()));
    (ch, width, marks, rest)
}
