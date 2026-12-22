//! Everything both terminals keep, in one form.

use yeoul::{Attrs, CellWidth, Color, CursorStyle, Event, Grid, LinkId, Pen, Term};

/// The `id`, which may be empty, and the target.
pub type Link = Option<(String, String)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellShot {
    pub ch: char,
    pub marks: String,
    /// Without the link, which each side numbers in its own way.
    pub pen: Pen,
    pub link: Link,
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
    pub link: Link,
    pub title: String,
    pub style: Option<CursorStyle>,
    /// Those that [`Snapshot::with`] added.
    pub events: Vec<Event>,
    pub kitty: u8,
    pub modes: yeoul::Modes,
}

fn color(color: Color) -> String {
    match color {
        Color::Default => String::new(),
        Color::Indexed(index) => format!("{index}"),
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
    }
}

fn unlinked(pen: Pen) -> Pen {
    Pen {
        link: LinkId::default(),
        ..pen
    }
}

fn link(term: &Term, pen: Pen) -> Link {
    let link = term.hyperlink(pen.link)?;
    Some((link.id.clone(), link.uri.clone()))
}

fn events(events: &[Event]) -> String {
    let one = |event: &Event| match event {
        Event::Title(title) => format!("title {title:?}"),
        Event::Bell => String::from("bell"),
        Event::Reply(reply) => format!("reply \"{}\"", reply.escape_debug()),
        Event::Copy(text) => format!("copy {text:?}"),
    };
    events.iter().map(one).collect::<Vec<_>>().join(", ")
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
    /// Whether there is nothing to see in the cell.
    #[must_use]
    pub fn is_unused(&self) -> bool {
        let shows = Attrs::INVERSE | Attrs::STRIKETHROUGH | Attrs::OVERLINE | Attrs::ANY_UNDERLINE;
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

    /// The alternate screen, shown or not.
    #[must_use]
    pub fn of_alt(term: &Term) -> Snapshot {
        Snapshot::of_grid(term, term.alt_grid())
    }

    fn of_grid(term: &Term, grid: &Grid) -> Snapshot {
        let history = grid.history_len();
        let mut rows = Vec::new();
        for line in 0..history + term.rows() {
            let row = grid.row(line as isize - history as isize).expect("a row");
            rows.push(RowShot {
                cells: row
                    .cells()
                    .map(|cell| CellShot {
                        ch: cell.ch,
                        marks: cell.marks().collect(),
                        pen: unlinked(cell.pen()),
                        link: link(term, cell.pen()),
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
            pen: unlinked(cursor.pen),
            link: link(term, cursor.pen),
            title: term.title().to_owned(),
            style: term.cursor_style(),
            events: Vec::new(),
            kitty: grid.kitty_keyboard(),
            modes: *term.modes(),
        }
    }

    /// The same with what happened on the way.
    #[must_use]
    pub fn with(self, events: Vec<Event>) -> Snapshot {
        Snapshot { events, ..self }
    }

    /// The links of the cells, in order, each once in a row.
    fn links(&self) -> Vec<&str> {
        let mut links: Vec<&str> = self
            .rows
            .iter()
            .flat_map(|row| &row.cells)
            .map(|cell| cell.link.as_ref().map_or("-", |(_, uri)| uri))
            .collect();
        links.dedup();
        links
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
        if self.style != other.style {
            text.push_str(&format!("     cursor style: {:?}\n", self.style));
        }
        if self.links() != other.links() {
            text.push_str(&format!("     links: {}\n", self.links().join(" ")));
        }
        if self.events != other.events {
            text.push_str(&format!("     events: {}\n", events(&self.events)));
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
        if self.events != theirs.events {
            what.push_str(&format!(
                "events\n ours   {}\n theirs {}\n",
                events(&self.events),
                events(&theirs.events)
            ));
        }
        if (&self.title, self.style, &self.link) != (&theirs.title, theirs.style, &theirs.link) {
            what.push_str(&format!(
                "title, style, link\n ours   {:?} {:?} {:?}\n theirs {:?} {:?} {:?}\n",
                self.title, self.style, self.link, theirs.title, theirs.style, theirs.link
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
                            "cell {},{col}: {:?}+{:?} {:?} {} {:?} / {:?}+{:?} {:?} {} {:?}\n",
                            index as isize - self.history as isize,
                            a.ch,
                            a.marks,
                            a.width,
                            pen(a.pen),
                            a.link,
                            b.ch,
                            b.marks,
                            b.width,
                            pen(b.pen),
                            b.link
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
