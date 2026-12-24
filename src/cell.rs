//! What one screen cell holds.

use crate::link::LinkId;
use crate::utf8;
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
    /// SGR 5 or 6.
    pub const BLINK: Attrs = Attrs(1 << 11);
    /// SGR 53.
    pub const OVERLINE: Attrs = Attrs(1 << 12);
    /// DECSCA 1: DECSEL, DECSED and DECSERA don't erase the cell. Nothing to draw, and SGR 0 leaves it on.
    pub const PROTECTED: Attrs = Attrs(1 << 13);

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
        const NAMES: [(Attrs, &str); 14] = [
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
            (Attrs::BLINK, "blink"),
            (Attrs::OVERLINE, "overline"),
            (Attrs::PROTECTED, "protected"),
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
            attrs: Attrs(self.attrs.0 & Attrs::PROTECTED.0),
            ..Pen::default()
        }
    }

    /// What an erased cell looks like: only the background colour stays.
    pub(crate) fn erased(self) -> Style {
        Style {
            colors: u64::from(number(self.bg)) << 32,
            rest: 0,
        }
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

/// One cell of the screen, as [`crate::Row::cells`] gives it.
#[derive(Clone, Copy, Debug)]
pub struct Cell<'a> {
    /// The base character. A blank cell and a [`CellWidth::Continuation`] hold a space.
    pub ch: char,
    /// How many columns the character takes.
    pub width: CellWidth,
    pub(crate) style: Style,
    pub(crate) marks: Marks<'a>,
}

impl<'a> Cell<'a> {
    /// How it is drawn. [`crate::Row::runs`] has the same for all columns of a run at once.
    #[inline]
    #[must_use]
    pub fn pen(&self) -> Pen {
        self.style.pen()
    }

    /// The characters after the base. They are zero-width ones that are stacked on it: combining marks, joiners,
    /// variation selectors. Under mode 2027 they are the rest of the cluster, so an emoji can be among them. At most 30.
    #[inline]
    #[must_use]
    pub fn marks(&self) -> Marks<'a> {
        self.marks
    }

    /// Whether the cell looks like one that nothing was ever drawn in.
    #[inline]
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.ch == ' '
            && self.marks.is_empty()
            && self.width == CellWidth::Single
            && self.style == Style::default()
    }
}

/// The characters of a cell after its base, in the order they came.
#[derive(Clone, Copy, Debug)]
pub struct Marks<'a>(pub(crate) Kept<'a>);

/// The two forms in which a row has them.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kept<'a> {
    /// With the column of the cell.
    Listed(&'a [(usize, char)]),
    /// Checked UTF-8.
    Text(&'a [u8]),
}

pub(crate) const NO_MARKS: Marks<'static> = Marks(Kept::Text(&[]));

impl Marks<'_> {
    /// Whether there are none left.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self.0 {
            Kept::Listed(marks) => marks.is_empty(),
            Kept::Text(text) => text.is_empty(),
        }
    }
}

impl Iterator for Marks<'_> {
    type Item = char;

    #[inline]
    fn next(&mut self) -> Option<char> {
        match &mut self.0 {
            Kept::Listed(marks) => {
                let (&(_, mark), rest) = marks.split_first()?;
                *marks = rest;
                Some(mark)
            }
            Kept::Text(text) => {
                let (mark, len) = utf8::decode(text)?;
                *text = &text[len..];
                Some(mark)
            }
        }
    }
}

/// A [`Pen`] in a form that is quick to compare and to fill cells with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    /// The numbers of the background and, in the low half, the foreground.
    colors: u64,
    /// The link, the attributes and, in the low half, the number of the underline's colour.
    rest: u64,
}

/// A number for each colour: which kind it is, and its parts. 0 is the default colour.
#[inline]
fn number(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::Indexed(index) => 1 << 24 | u32::from(index),
        Color::Rgb(red, green, blue) => {
            2 << 24 | u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
        }
    }
}

#[inline]
fn color(number: u32) -> Color {
    match number.to_be_bytes() {
        [0, ..] => Color::Default,
        [1, _, _, index] => Color::Indexed(index),
        [_, red, green, blue] => Color::Rgb(red, green, blue),
    }
}

impl Style {
    #[inline]
    pub(crate) fn new(pen: Pen) -> Style {
        Style {
            colors: u64::from(number(pen.bg)) << 32 | u64::from(number(pen.fg)),
            rest: u64::from(pen.link.number()) << 48
                | u64::from(pen.attrs.0) << 32
                | u64::from(number(pen.underline)),
        }
    }

    #[inline]
    pub(crate) fn is_default(self) -> bool {
        self.colors | self.rest == 0
    }

    /// What `==` says, for which Rattle has no contract.
    #[inline]
    pub(crate) fn is(self, other: Style) -> bool {
        self.colors == other.colors && self.rest == other.rest
    }

    /// The same in parts of 32 bits.
    #[inline]
    pub(crate) fn parts(self) -> [u32; 4] {
        [
            self.colors as u32,
            (self.colors >> 32) as u32,
            self.rest as u32,
            (self.rest >> 32) as u32,
        ]
    }

    #[inline]
    pub(crate) fn from_parts(parts: [u32; 4]) -> Style {
        let [fg, bg, underline, others] = parts;
        Style {
            colors: u64::from(bg) << 32 | u64::from(fg),
            rest: u64::from(others) << 32 | u64::from(underline),
        }
    }

    /// Puts what `change` returns in place of the link, if there is one. Nothing else is touched, as there can be a
    /// million of these.
    #[inline]
    pub(crate) fn change_link_in(parts: &mut [u32; 4], change: &mut impl FnMut(LinkId) -> LinkId) {
        let others = parts[3];
        if others >> 16 == 0 {
            return;
        }
        let link = change(LinkId::from_number((others >> 16) as u16));
        parts[3] = others & 0xffff | u32::from(link.number()) << 16;
    }

    #[inline]
    pub(crate) fn attrs(self) -> Attrs {
        Attrs((self.rest >> 32) as u16)
    }

    pub(crate) fn set_attrs(&mut self, attrs: Attrs) {
        self.rest = self.rest & !(0xffff << 32) | u64::from(attrs.0) << 32;
    }

    #[inline]
    pub(crate) fn link(self) -> LinkId {
        LinkId::from_number((self.rest >> 48) as u16)
    }

    pub(crate) fn set_link(&mut self, link: LinkId) {
        self.rest = self.rest & !(0xffff << 48) | u64::from(link.number()) << 48;
    }

    /// Whether a space in this style can be seen.
    pub(crate) fn shows(self) -> bool {
        const SHOWS: Attrs = Attrs(
            Attrs::INVERSE.0 | Attrs::STRIKETHROUGH.0 | Attrs::OVERLINE.0 | Attrs::ANY_UNDERLINE.0,
        );
        self.colors != 0 || self.attrs().0 & SHOWS.0 != 0
    }

    pub(crate) fn is_protected(self) -> bool {
        self.attrs().contains(Attrs::PROTECTED)
    }

    #[inline]
    pub(crate) fn pen(self) -> Pen {
        Pen {
            fg: color(self.colors as u32),
            bg: color((self.colors >> 32) as u32),
            underline: color(self.rest as u32),
            attrs: self.attrs(),
            link: self.link(),
        }
    }
}
