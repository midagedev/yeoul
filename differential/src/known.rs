//! The deliberate differences, by the number they have in `docs/differences.md`, and how a random program avoids each
//! so that the rest of it can still be compared.

use crate::program::Op;
use rattle_vt::{CellWidth, Color, Term, char_width};

/// What to do with a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Avoid {
    /// Nothing: both should do the same.
    No,
    /// Leave it out.
    Skip(u32),
    /// Feed this to both first. Then both should do the same.
    After(u32, Vec<u8>),
}

pub struct Known {
    scrollback: usize,
    /// RIS or a change of character set came after the last text.
    stale: bool,
    /// The kitty flags were set without a push.
    kitty_set: bool,
    /// The size changed after the last DECSC on the main and on the alternate screen.
    resized: [bool; 2],
    /// The size has changed.
    any_resize: bool,
    /// The alternate screen was shown.
    alt: bool,
    /// The pen had a background.
    background: bool,
    /// The width of the last character.
    width: usize,
}

impl Known {
    #[must_use]
    pub fn new(scrollback: usize) -> Known {
        Known {
            scrollback,
            stale: false,
            kitty_set: false,
            resized: [false; 2],
            any_resize: false,
            alt: false,
            background: false,
            width: 0,
        }
    }

    /// Whether the size has changed.
    #[must_use]
    pub fn any_resize(&self) -> bool {
        self.any_resize
    }

    /// Whether the alternate screen, which is hidden now, can have coloured cells.
    #[must_use]
    pub fn coloured_alt(&self) -> bool {
        self.alt && self.background
    }

    /// Looks at `op`, which is about to run in the state of `term`.
    pub fn difference(&mut self, term: &Term, op: &Op) -> Avoid {
        let cursor = term.cursor();
        let (cols, rows) = (term.cols(), term.rows());
        let (top, bottom) = term.scroll_region();
        // Cancels a pending wrap and does nothing else.
        let settle = |number: u32| {
            if cursor.pending_wrap {
                Avoid::After(number, b"\x1b[D\x1b[C".to_vec())
            } else {
                Avoid::No
            }
        };
        let row = term.row(cursor.row as isize).expect("a row");
        // 5: origin mode, or which of G0-G3 is in use.
        let restores = term.main_grid().saved_origin() != term.modes().origin
            || term.grid().saved_origin() != term.modes().origin
            || term.main_grid().saved_cursor().active_charset != cursor.active_charset
            || term.grid().saved_cursor().active_charset != cursor.active_charset;
        let outside = |row: usize| row < top || row >= bottom;
        let restores = restores
            || (term.modes().origin
                && (outside(term.grid().saved_cursor().row)
                    || outside(term.main_grid().saved_cursor().row)));
        let shifted_origin = term.modes().origin && top > 0;
        self.background |= cursor.pen.bg != Color::Default;
        let screen = usize::from(term.modes().alt_screen);
        match op {
            Op::Escape("c") => {
                self.kitty_set = false;
                self.resized = [false; 2];
            }
            Op::Escape("7")
            | Op::Csi {
                private: "",
                last: 's',
                ..
            } => self.resized[screen] = false,
            Op::Csi {
                private: "?",
                params,
                last: 'h',
            } if params == "1049" && !self.kitty_set && screen == 0 => {
                self.resized[screen] = false;
                self.stale = true;
                self.alt = true;
            }
            Op::Csi {
                private: "?",
                params,
                last: 'l',
            } if params == "1049" => self.stale = true,
            Op::Resize(..) => {
                self.resized = [true; 2];
                self.any_resize = true;
            }
            Op::Escape("8")
            | Op::Csi {
                private: "",
                last: 'u',
                ..
            } if self.resized[screen] => return Avoid::Skip(26),
            _ => {}
        }
        match op {
            Op::Csi {
                private: "?",
                last: 'u',
                ..
            } if self.kitty_set => Avoid::Skip(42),
            Op::Csi {
                private: "",
                params,
                last: 'n',
            } if params == "6" && shifted_origin => Avoid::Skip(39),
            Op::Csi {
                private: "=",
                last: 'u',
                ..
            } => {
                self.kitty_set = true;
                Avoid::No
            }
            Op::Csi {
                private: "<" | ">",
                last: 'u',
                ..
            } if self.kitty_set => Avoid::Skip(19),
            Op::Csi {
                private: "?",
                params,
                ..
            } if params == "1049" && self.kitty_set => Avoid::Skip(19),
            Op::Text(text) => {
                let width = text.chars().map(char_width).sum();
                let avoid = if self.any_resize && term.modes().insert && width > 0 {
                    Avoid::Skip(14)
                } else {
                    text_difference(term, width)
                };
                if avoid == Avoid::No {
                    self.stale = false;
                    self.width = width;
                }
                avoid
            }
            Op::Control(b'\n' | 0x0b | 0x0c) if term.modes().linefeed_newline => {
                Avoid::After(13, b"\r".to_vec())
            }
            Op::Control(b'\n' | 0x0b | 0x0c) => settle(1),
            Op::Control(0x0e | 0x0f) => {
                self.stale = true;
                Avoid::No
            }
            Op::Control(b'\t') if cursor.pending_wrap => Avoid::Skip(3),
            Op::Escape("D" | "E" | "M") => settle(1),
            Op::Escape("#8") => Avoid::After(4, b"\x1b[r\x1b[H".to_vec()),
            Op::Escape("8") if restores => Avoid::Skip(5),
            Op::Escape("c") if !term.title().is_empty() => {
                self.stale = true;
                Avoid::After(41, b"\x1b]2;\x07".to_vec())
            }
            Op::Escape("c" | "8" | "(0" | "(B" | ")0" | ")B") => {
                self.stale = true;
                Avoid::No
            }
            Op::Csi {
                private: "",
                params,
                last,
            } => {
                let count = op.param(0).max(1);
                let cuts = match last {
                    '@' => cut(term, cursor.col) || cut(term, cols.saturating_sub(count)),
                    'P' | 'X' => cut(term, cursor.col) || cut(term, cursor.col + count),
                    'K' if op.param(0) == 0 && cursor.pending_wrap => false,
                    'J' | 'K' if op.param(0) == 0 => cut(term, cursor.col),
                    'J' | 'K' if op.param(0) == 1 => cut(term, cursor.col + 1),
                    _ => false,
                };
                match last {
                    _ if cuts => Avoid::Skip(22),
                    'A' | 'B' | 'E' | 'F' | 'e' | 'G' | '`' if shifted_origin => Avoid::Skip(15),
                    'A' | 'F' if cursor.row >= top && cursor.row < top + count && top > 0 => {
                        Avoid::Skip(6)
                    }
                    'B' | 'E'
                        if cursor.row < bottom && cursor.row + count >= bottom && bottom < rows =>
                    {
                        Avoid::Skip(6)
                    }
                    'P' if count > cols - cursor.col => Avoid::Skip(7),
                    'P' if row.is_wrapped() => Avoid::Skip(14),
                    'J' if op.param(0) == 2 && self.any_resize => Avoid::Skip(16),
                    'J' if op.param(0) == 2 && term.text().trim().is_empty() => Avoid::Skip(16),
                    'J' if op.param(0) == 1 && cursor.row == 1 => Avoid::Skip(18),
                    'I' if cursor.pending_wrap => Avoid::Skip(3),
                    'Z' if !term.is_tab_stop(0) => Avoid::Skip(17),
                    '@' if self.any_resize => Avoid::Skip(14),
                    '@' | 'P' | 'X' | 'Z' => settle(2),
                    'J' if op.param(0) == 0 => settle(55),
                    'M' if cursor.row == 0 && self.scrollback > 0 => Avoid::Skip(9),
                    'L' | 'M' if cursor.row >= top && cursor.row < bottom => {
                        Avoid::After(8, b"\r".to_vec())
                    }
                    'b' if self.stale => Avoid::Skip(10),
                    'b' if self.any_resize && term.modes().insert => Avoid::Skip(14),
                    'b' => text_difference(term, self.width),
                    'r' if count >= rows && op.param(1) > count => Avoid::Skip(11),
                    'r' if op.param(1) > rows => Avoid::Skip(51),
                    'u' if restores => Avoid::Skip(5),
                    'u' => {
                        self.stale = true;
                        Avoid::No
                    }
                    _ => {
                        let _ = params;
                        Avoid::No
                    }
                }
            }
            Op::Csi {
                private: "?",
                params,
                last: 'l',
            } => match params.as_str() {
                "7" => settle(3),
                "6" if top == 0 => Avoid::After(12, b"\x1b[H".to_vec()),
                "6" => Avoid::Skip(12),
                "1049" if restores => Avoid::Skip(5),
                _ => Avoid::No,
            },
            _ => Avoid::No,
        }
    }
}

/// Whether the edge before `col` on the cursor's row runs through a wide character.
fn cut(term: &Term, col: usize) -> bool {
    let row = term.row(term.cursor().row as isize).expect("a row");
    row.cells()
        .nth(col)
        .is_some_and(|cell| cell.width == CellWidth::Continuation)
}

/// One character of text, `width` columns wide.
fn text_difference(term: &Term, width: usize) -> Avoid {
    let cursor = term.cursor();
    let (cols, rows) = (term.cols(), term.rows());
    let modes = term.modes();
    if width == 0 {
        return Avoid::No;
    }
    let wide_at_start = |row: usize| {
        term.row(row as isize).is_some_and(|row| {
            row.cells()
                .take(2)
                .any(|cell| cell.width != CellWidth::Single)
        })
    };
    let pushes = width == 2 && cursor.col + 1 == cols && !cursor.pending_wrap && modes.autowrap;
    let next = (cursor.row + 1).min(rows - 1);
    if pushes && wide_at_start(next) {
        return Avoid::Skip(20);
    }
    // The blank that fills the last column.
    let fills_start = pushes && cols == 2 && wide_at_start(cursor.row);
    if fills_start
        && term
            .row(cursor.row as isize - 1)
            .is_some_and(rattle_vt::Row::is_wide_pushed)
    {
        return Avoid::Skip(21);
    }
    let wraps = pushes || (cursor.pending_wrap && modes.autowrap);
    let (row, col) = if wraps {
        (next, 0)
    } else {
        (cursor.row, cursor.col)
    };
    if col <= 1 && wide_at_start(row) {
        let above = term.row(row as isize - 1);
        if above.is_some_and(rattle_vt::Row::is_wide_pushed) {
            return Avoid::Skip(21);
        }
    }
    if modes.insert && pushes {
        return Avoid::Skip(23);
    }
    if modes.insert {
        let row = term.row(row as isize).expect("a row");
        let cells: Vec<_> = row.cells().collect();
        // The cells that leave at the end may not hold a wide character, not even a whole one.
        if cells[col].width == CellWidth::Continuation
            || cells[cols - width..]
                .iter()
                .any(|cell| cell.width != CellWidth::Single)
        {
            return Avoid::Skip(22);
        }
    }
    Avoid::No
}
