//! usage: show COLSxROWS SCROLLBACK STEP...
//!
//! Runs one program on both terminals and prints both screens. A step is `COLSxROWS` for a resize, or bytes with
//! Rust's escapes `\e`, `\r`, `\n`, `\t` and `\xNN`.

use differential::reference::Reference;
use differential::snapshot::Snapshot;
use rattle_vt::Term;

fn size(text: &str) -> Option<(usize, usize)> {
    let (cols, rows) = text.split_once('x')?;
    Some((cols.parse().ok()?, rows.parse().ok()?))
}

fn unescape(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        if ch != '\\' {
            out.extend_from_slice(ch.to_string().as_bytes());
            continue;
        }
        let kind = rest.chars().next().expect("something after the backslash");
        rest = &rest[kind.len_utf8()..];
        match kind {
            'e' => out.push(0x1b),
            'r' => out.push(b'\r'),
            'n' => out.push(b'\n'),
            't' => out.push(b'\t'),
            'x' => {
                out.push(u8::from_str_radix(&rest[..2], 16).expect("two hex digits"));
                rest = &rest[2..];
            }
            _ => panic!("unknown escape {kind:?}"),
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cols, rows) = size(&args[0]).expect("a size");
    let scrollback = args[1].parse().expect("the scrollback");
    let mut ours = Term::new(cols, rows, scrollback);
    let mut theirs = Reference::new(cols, rows, scrollback);
    let mut events = Vec::new();
    for step in &args[2..] {
        if let Some((cols, rows)) = size(step) {
            ours.resize(cols, rows);
            theirs.resize(cols, rows);
        } else {
            let bytes = unescape(step);
            events.extend(ours.feed(&bytes));
            theirs.feed(&bytes);
        }
    }
    let their_events = theirs.events();
    let ours = Snapshot::of(&ours).with(events);
    let theirs = theirs.snapshot().with(their_events);
    match ours.difference(&theirs) {
        Some(what) => println!("{what}"),
        None => println!("the same\n{}", ours.picture()),
    }
}
