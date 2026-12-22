//! What one screen cell holds.

use crate::link::LinkId;
use std::fmt;
use std::ops::BitOr;

/// A colour as a program can set it with SGR.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Color {
    /// The terminal's default foreground, background or underline colour.
    #[default]
    Default,
    /// One of the 256 palette colours. 0-7 are what SGR 30-37 set, 8-15 what SGR 90-97 set.
    Indexed(u8),
    /// 24-bit colour.
    Rgb(u8, u8, u8),
}

/// The rendition flags of a cell: a set of the constants on this type.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Attrs(u16);

impl Attrs {
    /// SGR 1.
    pub const BOLD: Attrs = Attrs(1);
    /// SGR 2.
    pub const DIM: Attrs = Attrs(1 << 1);
    /// SGR 3.
    pub const ITALIC: Attrs = Attrs(1 << 2);
    /// SGR 4 or 4:1.
    pub const UNDERLINE: Attrs = Attrs(1 << 3);
    /// SGR 7.
    pub const INVERSE: Attrs = Attrs(1 << 4);
    /// SGR 9.
    pub const STRIKETHROUGH: Attrs = Attrs(1 << 5);
    /// SGR 8.
    pub const HIDDEN: Attrs = Attrs(1 << 6);
    /// SGR 21 or 4:2.
    pub const DOUBLE_UNDERLINE: Attrs = Attrs(1 << 7);
    /// SGR 4:3.
    pub const CURLY_UNDERLINE: Attrs = Attrs(1 << 8);
    /// SGR 4:4.
    pub const DOTTED_UNDERLINE: Attrs = Attrs(1 << 9);
    /// SGR 4:5.
    pub const DASHED_UNDERLINE: Attrs = Attrs(1 << 10);

    /// Every underline style. A pen has at most one of them.
    pub const ANY_UNDERLINE: Attrs = Attrs(
        Attrs::UNDERLINE.0
            | Attrs::DOUBLE_UNDERLINE.0
            | Attrs::CURLY_UNDERLINE.0
            | Attrs::DOTTED_UNDERLINE.0
            | Attrs::DASHED_UNDERLINE.0,
    );

    /// No flags.
    #[must_use]
    pub const fn empty() -> Attrs {
        Attrs(0)
    }

    /// The flags as bits, in the order of the constants.
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Whether every flag of `other` is set.
    #[must_use]
    pub const fn contains(self, other: Attrs) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether no flag is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Sets the flags of `other`.
    pub const fn insert(&mut self, other: Attrs) {
        self.0 |= other.0;
    }

    /// Clears the flags of `other`.
    pub const fn remove(&mut self, other: Attrs) {
        self.0 &= !other.0;
    }
}

impl BitOr for Attrs {
    type Output = Attrs;

    fn bitor(self, rhs: Attrs) -> Attrs {
        Attrs(self.0 | rhs.0)
    }
}

impl fmt::Debug for Attrs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const NAMES: [(Attrs, &str); 11] = [
            (Attrs::BOLD, "bold"),
            (Attrs::DIM, "dim"),
            (Attrs::ITALIC, "italic"),
            (Attrs::UNDERLINE, "underline"),
            (Attrs::INVERSE, "inverse"),
            (Attrs::STRIKETHROUGH, "strikethrough"),
            (Attrs::HIDDEN, "hidden"),
            (Attrs::DOUBLE_UNDERLINE, "double-underline"),
            (Attrs::CURLY_UNDERLINE, "curly-underline"),
            (Attrs::DOTTED_UNDERLINE, "dotted-underline"),
            (Attrs::DASHED_UNDERLINE, "dashed-underline"),
        ];
        let mut list = f.debug_set();
        for (flag, name) in NAMES {
            if self.contains(flag) {
                list.entry(&name);
            }
        }
        list.finish()
    }
}

/// Colours, rendition and hyperlink of a cell or of the text printed next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pen {
    /// Foreground.
    pub fg: Color,
    /// Background.
    pub bg: Color,
    /// Colour of the underline, if it differs from the foreground (SGR 58).
    pub underline: Color,
    /// Rendition flags.
    pub attrs: Attrs,
    /// The hyperlink, which OSC 8 sets and SGR leaves alone.
    pub link: LinkId,
}

impl Pen {
    /// The pen after SGR 0.
    pub(crate) fn plain(self) -> Pen {
        Pen {
            link: self.link,
            ..Pen::default()
        }
    }

    /// What an erased cell looks like: only the background colour stays.
    pub(crate) fn erased(self) -> Style {
        Style::new(Pen {
            bg: self.bg,
            ..Pen::default()
        })
    }
}

/// How many columns a cell's character takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellWidth {
    /// An ordinary one-column character.
    #[default]
    Single,
    /// The first column of a two-column character. The next cell is always its [`CellWidth::Continuation`].
    Wide,
    /// The second column of a two-column character. The cell before is always its [`CellWidth::Wide`].
    Continuation,
}

/// One cell of the screen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    /// The base character. A blank cell and a [`CellWidth::Continuation`] hold a space.
    pub ch: char,
    /// How it is drawn.
    pub pen: Pen,
    /// How many columns the character takes.
    pub width: CellWidth,
    pub(crate) marks: String,
}

impl Default for Cell {
    fn default() -> Cell {
        Cell {
            ch: ' ',
            pen: Pen::default(),
            width: CellWidth::Single,
            marks: String::new(),
        }
    }
}

impl Cell {
    /// Zero-width characters stacked on the base: combining marks, joiners, variation selectors. At most 30.
    #[must_use]
    pub fn marks(&self) -> &str {
        &self.marks
    }

    /// Whether the cell looks like one that nothing was ever drawn in.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.ch == ' '
            && self.marks.is_empty()
            && self.width == CellWidth::Single
            && self.pen == Pen::default()
    }
}

/// A [`Pen`] in a form that is quick to compare.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    fg: u32,
    bg: u32,
    underline: u32,
    attrs: Attrs,
    pub(crate) link: LinkId,
}

/// A number for each colour: which kind it is, and its parts. 0 is the default colour.
fn number(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::Indexed(index) => u32::from_be_bytes([1, 0, 0, index]),
        Color::Rgb(red, green, blue) => u32::from_be_bytes([2, red, green, blue]),
    }
}

fn color(number: u32) -> Color {
    match number.to_be_bytes() {
        [0, ..] => Color::Default,
        [1, _, _, index] => Color::Indexed(index),
        [_, red, green, blue] => Color::Rgb(red, green, blue),
    }
}

impl Style {
    pub(crate) fn new(pen: Pen) -> Style {
        Style {
            fg: number(pen.fg),
            bg: number(pen.bg),
            underline: number(pen.underline),
            attrs: pen.attrs,
            link: pen.link,
        }
    }

    /// Whether a space in this style can be seen.
    pub(crate) fn shows(self) -> bool {
        const SHOWS: Attrs =
            Attrs(Attrs::INVERSE.0 | Attrs::STRIKETHROUGH.0 | Attrs::ANY_UNDERLINE.0);
        self.fg != 0 || self.bg != 0 || self.attrs.0 & SHOWS.0 != 0
    }

    pub(crate) fn pen(self) -> Pen {
        Pen {
            fg: color(self.fg),
            bg: color(self.bg),
            underline: color(self.underline),
            attrs: self.attrs,
            link: self.link,
        }
    }
}
