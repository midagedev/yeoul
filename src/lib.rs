//! Terminal emulation without I/O: bytes in, screen grid out.
//!
//! [`Term`] takes the bytes a program writes to its terminal, in chunks of any size, and keeps what a terminal would
//! show: the cells of the main and the alternate screen, scrollback, cursors and modes.
//!
//! ```
//! use rattle_vt::Term;
//!
//! let mut term = Term::new(20, 3, 100);
//! term.feed(b"\x1b[1mhello\x1b[0m\r\nworld");
//! assert_eq!(term.row(0).unwrap().text(), "hello");
//! assert_eq!(term.cursor().row, 1);
//! ```
//!
//! The library has no dependencies. Its source also compiles with Rattle, in that language's Rust dialect, so it
//! keeps to what both accept; see `docs/rattle.md`.

mod cell;
mod grid;
mod modes;
mod parser;
mod reflow;
mod row;
mod sgr;
mod term;
mod width;
mod width_table;

pub use cell::{Attrs, Cell, CellWidth, Color, Pen};
pub use grid::{Charset, Cursor, Grid};
pub use modes::Modes;
pub use row::Row;
pub use term::Term;
pub use width::{UNICODE_VERSION, char_width};
