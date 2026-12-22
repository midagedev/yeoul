//! usage: versus speed|memory yeoul|alacritty FILE
//!
//! One run for `versus/run.py`, which compares with Ghostty too. `versus/ghostty.c` does the same as this.
//!
//! `speed` prints MiB per second, after a first pass that fills the scrollback. `memory` prints the KiB that the process
//! grew by with the file in the terminal (Linux only).

use differential::reference::Reference;
use std::hint::black_box;
use std::time::Instant;
use yeoul::Term;

const COLS: usize = 120;
const ROWS: usize = 40;
const SCROLLBACK: usize = 10_000;
const CHUNK: usize = 64 << 10;
const SECONDS: f64 = 0.5;

/// Resident memory of this process that isn't of a file, in KiB.
fn resident() -> i64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let line = status.lines().find(|line| line.starts_with("RssAnon:"));
    line.and_then(|line| line.split_whitespace().nth(1))
        .and_then(|number| number.parse().ok())
        .expect("RssAnon")
}

fn run(what: &str, input: &[u8], mut feed: impl FnMut(&[u8]), before: i64) {
    let mut pass = || input.chunks(CHUNK).for_each(&mut feed);
    pass();
    if what == "memory" {
        println!("{}", resident() - before);
        return;
    }
    let (start, mut passes) = (Instant::now(), 0);
    while start.elapsed().as_secs_f64() < SECONDS {
        pass();
        passes += 1;
    }
    let fed = (input.len() * passes) as f64 / f64::from(1 << 20);
    println!("{:.1}", fed / start.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, name, file] = args.as_slice() else {
        panic!("usage: versus speed|memory yeoul|alacritty FILE")
    };
    let input = std::fs::read(file).expect("the file");
    let before = if what == "memory" { resident() } else { 0 };
    // Each gives what it has to tell its host after every chunk, as Ghostty does through its callbacks.
    if name == "yeoul" {
        let mut term = Term::new(COLS, ROWS, SCROLLBACK);
        run(
            what,
            &input,
            |chunk| drop(black_box(term.feed(chunk))),
            before,
        );
    } else {
        assert_eq!(name, "alacritty");
        let mut term = Reference::new(COLS, ROWS, SCROLLBACK);
        let feed = |chunk: &[u8]| {
            term.feed(chunk);
            drop(black_box(term.events()));
        };
        run(what, &input, feed, before);
    }
}
