//! Everything both terminals keep, in one form.

use rattle_vt::{Attrs, CellWidth, Color, Grid, Pen, Term};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellShot {
    pub ch: char,
    pub marks: String,
    pub pen: Pen,
    pub width: CellWidth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowShot {
    pub cells: Vec<CellShot>,
    pub wrapped: bool,
    pub pushed_wide: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Scrollback, oldest first, and then the visible rows.
    pub rows: Vec<RowShot>,
    pub history: usize,
    /// Row, column, pending wrap.
    pub cursor: (usize, usize, bool),
    pub pen: Pen,
    pub kitty: u8,
    pub modes: rattle_vt::Modes,
}

fn color(color: Color) -> String {
    match color {
        Color::Default => String::new(),
        Color::Indexed(index) => format!("{index}"),
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
    }
}

fn pen(pen: Pen) -> String {
    format!(
        "fg:{} bg:{} ul:{} {:?}",
        color(pen.fg),
        color(pen.bg),
        color(pen.underline),
        pen.attrs
    )
}

impl CellShot {
    fn is_unused(&self) -> bool {
        let shows = Attrs::INVERSE | Attrs::STRIKETHROUGH | Attrs::ANY_UNDERLINE;
        self.ch == ' '
            && self.marks.is_empty()
            && self.width == CellWidth::Single
            && self.pen.fg == Color::Default
            && self.pen.bg == Color::Default
            && self.pen.attrs.bits() & shows.bits() == 0
    }
}

impl RowShot {
    fn picture(&self) -> String {
        let mut text = String::from("|");
        for cell in &self.cells {
            match cell.width {
                CellWidth::Continuation => text.push('<'),
                _ if cell.ch == ' ' && cell.pen != Pen::default() => text.push('_'),
                _ => text.push(cell.ch),
            }
            text.push_str(&cell.marks);
        }
        text.push('|');
        if self.wrapped {
            text.push_str(" wrapped");
        }
        if self.pushed_wide {
            text.push_str(" pushed");
        }
        text
    }
}

impl Snapshot {
    /// The text: rows joined where one runs on into the next, without what is empty at the end of a line or below
    /// the last one.
    #[must_use]
    pub fn lines(&self) -> Vec<Vec<CellShot>> {
        let mut lines = Vec::new();
        let mut line: Vec<CellShot> = Vec::new();
        for row in &self.rows {
            let kept = row.cells.len() - usize::from(row.pushed_wide);
            line.extend_from_slice(&row.cells[..kept]);
            if !row.wrapped {
                lines.push(std::mem::take(&mut line));
            }
        }
        lines.push(line);
        for line in &mut lines {
            while line.last().is_some_and(CellShot::is_unused) {
                line.pop();
            }
        }
        while lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        lines
    }

    #[must_use]
    pub fn has_coloured_blank(&self) -> bool {
        self.rows
            .iter()
            .flat_map(|row| &row.cells)
            .any(|cell| cell.ch == ' ' && cell.pen.bg != Color::Default)
    }

    #[must_use]
    pub fn of(term: &Term) -> Snapshot {
        Snapshot::of_grid(term, term.grid())
    }

    /// The main screen, shown or not.
    #[must_use]
    pub fn of_main(term: &Term) -> Snapshot {
        Snapshot::of_grid(term, term.main_grid())
    }

    fn of_grid(term: &Term, grid: &Grid) -> Snapshot {
        let history = grid.history_len();
        let mut rows = Vec::new();
        for line in 0..history + term.rows() {
            let row = grid.row(line as isize - history as isize).expect("a row");
            rows.push(RowShot {
                cells: row
                    .cells()
                    .iter()
                    .map(|cell| CellShot {
                        ch: cell.ch,
                        marks: cell.marks().to_owned(),
                        pen: cell.pen,
                        width: cell.width,
                    })
                    .collect(),
                wrapped: row.is_wrapped(),
                pushed_wide: row.is_wide_pushed(),
            });
        }
        let cursor = grid.cursor();
        Snapshot {
            rows,
            history,
            cursor: (cursor.row, cursor.col, cursor.pending_wrap),
            pen: cursor.pen,
            kitty: grid.kitty_keyboard(),
            modes: *term.modes(),
        }
    }

    /// The rows as pictures: `<` is the second half of a wide character, `_` a coloured blank.
    #[must_use]
    pub fn picture(&self) -> String {
        let mut text = String::new();
        for (index, row) in self.rows.iter().enumerate() {
            let line = index as isize - self.history as isize;
            text.push_str(&format!("{line:4} {}\n", row.picture()));
        }
        text.push_str(&format!("     cursor {:?}\n", self.cursor));
        text
    }

    /// The picture, and the first pen, modes and keyboard flags that `other` doesn't share.
    #[must_use]
    pub fn summary(&self, other: &Snapshot) -> String {
        let mut text = self.picture();
        if self.modes.alt_screen != other.modes.alt_screen {
            text.push_str(&format!(
                "     alternate screen: {}\n",
                self.modes.alt_screen
            ));
        }
        if self.kitty != other.kitty {
            text.push_str(&format!("     keyboard flags: {}\n", self.kitty));
        }
        if self.pen != other.pen {
            text.push_str(&format!("     pen: {}\n", pen(self.pen)));
        }
        text
    }

    /// What differs, or `None`. `self` is ours.
    #[must_use]
    pub fn difference(&self, theirs: &Snapshot) -> Option<String> {
        if self == theirs {
            return None;
        }
        let mut what = String::new();
        if self.modes != theirs.modes {
            what.push_str(&format!(
                "modes\n ours   {:?}\n theirs {:?}\n",
                self.modes, theirs.modes
            ));
        }
        if self.kitty != theirs.kitty {
            what.push_str(&format!("kitty {} / {}\n", self.kitty, theirs.kitty));
        }
        if self.pen != theirs.pen {
            what.push_str(&format!("pen {} / {}\n", pen(self.pen), pen(theirs.pen)));
        }
        if self.cursor != theirs.cursor {
            what.push_str(&format!("cursor {:?} / {:?}\n", self.cursor, theirs.cursor));
        }
        if self.history == theirs.history && self.rows.len() == theirs.rows.len() {
            for (index, (a, b)) in self.rows.iter().zip(&theirs.rows).enumerate() {
                for (col, (a, b)) in a.cells.iter().zip(&b.cells).enumerate() {
                    if a != b {
                        what.push_str(&format!(
                            "cell {},{col}: {:?}+{:?} {:?} {} / {:?}+{:?} {:?} {}\n",
                            index as isize - self.history as isize,
                            a.ch,
                            a.marks,
                            a.width,
                            pen(a.pen),
                            b.ch,
                            b.marks,
                            b.width,
                            pen(b.pen)
                        ));
                    }
                }
            }
        }
        what.push_str(&format!(
            "ours\n{}theirs\n{}",
            self.picture(),
            theirs.picture()
        ));
        Some(what)
    }
}
