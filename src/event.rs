//! What the host has to know or to do, apart from showing the screen.

/// Something that [`crate::Term::feed`] met in its input, in the order of the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The window title is now this one: OSC 0 or 2, a title taken back from the stack, or a full reset. Never the
    /// same title twice in a row.
    Title(String),
    /// BEL, other than the one that ends a string.
    Bell,
    /// What the terminal answers to a query. The host sends it to the program as if it were typed.
    Reply(String),
    /// Text that a program wants on the clipboard, by OSC 52: at most 768 KiB, and never empty. Whether it gets there
    /// is up to the host, as anything that is printed can ask for it. A program that asks what the clipboard has gets
    /// no answer.
    Copy(String),
}
