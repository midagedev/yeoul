//! Terminal emulation without I/O: bytes in, screen grid out.
//!
//! [`Term`] takes the bytes a program writes to its terminal, in chunks of any size, and keeps what a terminal would
//! show: the cells of the main and the alternate screen, scrollback, cursors and modes. What the host has to do about
//! the input comes back as [`Event`]s.
//!
//! ```
//! use yeoul::{Event, Term};
//!
//! let mut term = Term::new(20, 3, 100);
//! let events = term.feed(b"\x1b[1mhello\x1b[0m\r\nworld\x1b[6n");
//! assert_eq!(term.row(0).unwrap().text(), "hello");
//! assert_eq!(term.cursor().row, 1);
//! assert_eq!(events, [Event::Reply("\x1b[2;6R".into())]);
//! ```
//!
//! The library has no dependencies. Its source also compiles with Rattle, in that language's Rust dialect, so it
//! keeps to what both accept; see `docs/rattle.md`.

mod base64;
mod break_table;
mod cell;
mod cluster;
mod color;
mod event;
mod grid;
mod image;
mod inflate;
mod link;
mod modes;
mod packed;
mod parser;
mod placeholder;
mod read;
mod reflow;
mod row;
mod sgr;
mod sixel;
mod term;
mod utf8;
mod width;
mod width_table;

pub use cell::{Attrs, Cell, CellWidth, Color, Marks, Pen};
pub use color::{Colors, Slot};
pub use event::Event;
pub use grid::{Charset, Cursor, Grid};
pub use image::{Image, ImageFormat, Placement, Source};
#[doc(hidden)]
// For whoever builds on yeoul and has something packed: battle reads its translations with it.
pub use inflate::inflate;
pub use link::{Hyperlink, LinkId};
pub use modes::{CursorShape, CursorStyle, Modes};
pub use read::{Cells, Runs};
pub use row::Row;
pub use term::Term;
pub use width::{UNICODE_VERSION, char_width};
