//! yeoul, the terminal engine of this repository, for apps in other languages: `include/yeoul.h` is the interface.
//!
//! [`host`] is the same as for a browser. It knows which rows changed since they were drawn. [`keys`] is what keys and the
//! mouse send. [`abi`] is the thin layer that C calls, and `pty` runs programs.

pub mod abi;
pub mod boxes;
#[path = "../../web/binding/src/host.rs"]
pub mod host;
pub mod keys;
#[path = "../../web/binding/src/lines.rs"]
pub mod lines;
#[cfg(unix)]
pub mod pty;
