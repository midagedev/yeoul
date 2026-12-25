//! yeoul, the terminal engine of this repository, for a browser.
//!
//! [`host`] has all the work and is ordinary safe Rust with tests that run anywhere. [`abi`] is the thin layer that a
//! page calls: functions with numbers, and pointers into this module's memory that `web/view/src/engine.ts` reads.

pub mod abi;
pub mod host;
pub mod lines;
