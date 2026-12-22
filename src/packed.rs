//! How the scrollback keeps a row.
//!
//! Nothing changes there any more, and most rows are short text in one style. So a row is its text as UTF-8 and the
//! columns where the style changes, without what is blank at the end.

use crate::cell::Style;
use crate::row::{CONTINUATION, Line};
use crate::width::char_width;

#[derive(Clone, Debug)]
pub(crate) struct Packed {
    /// The characters, each with its marks. The columns after them have spaces. How many columns a character has is
    /// not kept, as [`char_width`] knows it.
    text: Box<str>,
    pub(crate) runs: Box<[Run]>,
    pub(crate) wrapped: bool,
    pub(crate) pushed_wide: bool,
}

/// Cells in the same style. Those after the last run have the default one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    /// The column after the last one.
    end: u32,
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
        Packed {
            text: pack_text(&line.chars[..line.text_end()], &line.marks).into_boxed_str(),
            runs: runs.into_boxed_slice(),
            wrapped: line.wrapped,
            pushed_wide: line.pushed_wide,
        }
    }

    /// The row as it was, `cols` wide.
    pub(crate) fn unpack(&self, cols: usize) -> Line {
        let mut line = Line::blank(cols, Style::default());
        let mut col = 0;
        for ch in self.text.chars() {
            match char_width(ch) {
                0 => line.mark(col - 1, ch),
                width => {
                    line.put(col, ch, Style::default(), width);
                    col += width;
                }
            }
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
        line
    }
}

fn pack_text(chars: &[char], marks: &[(usize, char)]) -> String {
    if marks.is_empty() && chars.iter().all(|ch| (' '..='~').contains(ch)) {
        let bytes = chars.iter().map(|&ch| ch as u8).collect();
        return String::from_utf8(bytes).unwrap_or_default();
    }
    let size: usize = chars.iter().map(|ch| ch.len_utf8()).sum();
    let marks_size: usize = marks.iter().map(|(_, mark)| mark.len_utf8()).sum();
    let mut text = String::with_capacity(size + marks_size);
    let mut marks = marks.iter().peekable();
    for (col, &ch) in chars.iter().enumerate() {
        if ch != CONTINUATION {
            text.push(ch);
            while let Some(&(_, mark)) = marks.next_if(|&&(at, _)| at == col) {
                text.push(mark);
            }
        }
    }
    text
}
