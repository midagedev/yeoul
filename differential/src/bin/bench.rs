//! usage: bench
//!
//! Throughput and the memory of a full scrollback, here and in `alacritty_terminal`, on made-up output of a few kinds.
//! Takes about a minute on a machine that does nothing else. Build it with `--release`.
//!
//! Each run is a process of its own (`bench speed|memory SIDE KIND`), so that no run finds memory that another one
//! left behind. The two sides take turns.

use differential::reference::Reference;
use rattle_vt::Term;
use std::fmt::Write;
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

const COLS: usize = 120;
const ROWS: usize = 40;
const SCROLLBACK: usize = 10_000;
/// Input for one pass, and what a host reads at once.
const INPUT: usize = 8 << 20;
const CHUNK: usize = 64 << 10;
const RUNS: usize = 5;
/// How long one run feeds the input again and again.
const TIME: Duration = Duration::from_millis(1200);

const KINDS: [&str; 4] = ["plain", "sgr", "cjk", "redraw"];
const SIDES: [&str; 2] = ["rattle-vt", "alacritty_terminal"];

/// Lines of different lengths, some longer than the screen is wide.
fn plain(out: &mut String, round: usize) {
    let words = "the quick brown fox jumps over the lazy dog and runs away from it all ";
    let len = 20 + round * 37 % 130;
    out.extend(words.chars().cycle().skip(round % words.len()).take(len));
    out.push_str("\r\n");
}

/// A colour change every few characters.
fn sgr(out: &mut String, round: usize) {
    for part in 0..15 {
        let n = (round * 7 + part * 31) % 256;
        let _ = write!(
            out,
            "\x1b[1;38;2;{n};{};9mfn\x1b[0m\x1b[48;5;{n}m (x)\x1b[m",
            255 - n
        );
    }
    out.push_str("\r\n");
}

fn cjk(out: &mut String, round: usize) {
    let words = "한글 텍스트와 漢字 그리고 かな 가 섞인 줄입니다. ";
    out.extend(
        words
            .chars()
            .cycle()
            .skip(round % 20)
            .take(20 + round * 13 % 50),
    );
    out.push_str("\r\n");
}

/// The whole alternate screen, row by row, as a full-screen program draws it.
fn redraw(out: &mut String, round: usize) {
    if round == 0 {
        out.push_str("\x1b[?1049h");
    }
    out.push_str("\x1b[?25l");
    for row in 1..=ROWS {
        let _ = write!(
            out,
            "\x1b[{row};1H\x1b[7m{row:>4}\x1b[27m \x1b[3{}m",
            (row + round) % 8
        );
        for col in 0..COLS - 5 {
            out.push(char::from(b'a' + ((row * 3 + col + round) % 26) as u8));
        }
        out.push_str("\x1b[m");
    }
    out.push_str("\x1b[?25h");
}

fn input(kind: &str) -> Vec<u8> {
    let add = match kind {
        "plain" => plain,
        "sgr" => sgr,
        "cjk" => cjk,
        "redraw" => redraw,
        _ => panic!("unknown kind {kind}"),
    };
    let mut out = String::with_capacity(INPUT + (64 << 10));
    let mut round = 0;
    while out.len() < INPUT {
        add(&mut out, round);
        round += 1;
    }
    out.into_bytes()
}

enum Side {
    Ours(Box<Term>),
    Theirs(Box<Reference>),
}

impl Side {
    fn new(name: &str) -> Side {
        if name == SIDES[0] {
            Side::Ours(Box::new(Term::new(COLS, ROWS, SCROLLBACK)))
        } else {
            Side::Theirs(Box::new(Reference::new(COLS, ROWS, SCROLLBACK)))
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(CHUNK) {
            match self {
                Side::Ours(term) => drop(black_box(term.feed(chunk))),
                Side::Theirs(term) => {
                    term.feed(chunk);
                    drop(black_box(term.events()));
                }
            }
        }
    }
}

/// Resident memory of this process in KiB. Linux only.
fn resident() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    line.and_then(|line| line.split_whitespace().nth(1))
        .and_then(|number| number.parse().ok())
        .expect("VmRSS")
}

/// One run: MiB/s with the scrollback full from the start, or KiB for the terminal once it is full.
fn run(what: &str, side: &str, kind: &str) -> f64 {
    let bytes = input(kind);
    let before = resident();
    let mut term = Side::new(side);
    term.feed(&bytes);
    if what == "memory" {
        return resident().saturating_sub(before) as f64;
    }
    let start = Instant::now();
    let mut fed = 0;
    while start.elapsed() < TIME {
        term.feed(&bytes);
        fed += bytes.len();
    }
    fed as f64 / f64::from(1 << 20) / start.elapsed().as_secs_f64()
}

/// Lowest, median and highest of the runs.
fn spread(mut runs: Vec<f64>) -> [f64; 3] {
    runs.sort_by(f64::total_cmp);
    [runs[0], runs[runs.len() / 2], runs[runs.len() - 1]]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [what, side, kind] = args.as_slice() {
        println!("{}", run(what, side, kind));
        return;
    }
    let me = std::env::current_exe().expect("this program");
    let child = |what: &str, side: &str, kind: &str| -> f64 {
        let output = Command::new(&me)
            .args([what, side, kind])
            .output()
            .expect("a run");
        assert!(output.status.success(), "{what} {side} {kind}: {output:?}");
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("a number")
    };
    println!(
        "{} {}, {COLS}x{ROWS}, {SCROLLBACK} rows of scrollback, chunks of {} KiB, {RUNS} runs: median (lowest to highest)",
        std::env::consts::ARCH,
        std::env::consts::OS,
        CHUNK >> 10
    );
    for (what, unit, scale) in [("speed", "MiB/s", 1.0), ("memory", "MiB", 1024.0)] {
        for kind in KINDS {
            let mut runs = [const { Vec::new() }; 2];
            for _ in 0..RUNS {
                for (side, runs) in SIDES.iter().zip(&mut runs) {
                    runs.push(child(what, side, kind) / scale);
                }
            }
            for (side, runs) in SIDES.iter().zip(runs) {
                let [low, median, high] = spread(runs);
                println!(
                    "{what:<6} {kind:<6} {side:<18} {median:>7.1} {unit} ({low:.1} to {high:.1})"
                );
            }
        }
    }
}
