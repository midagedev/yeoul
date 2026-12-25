//! usage: bench [OTHER] | bench inputs DIR
//!
//! Throughput, the memory of a full scrollback and the time to read it, here and in `alacritty_terminal`, on made-up
//! output of a few kinds.
//! Takes about two minutes on a machine that does nothing else. Build it with `--release`. On a machine with cores of
//! different speeds, keep it on one of them (`taskset`).
//!
//! OTHER is this same program built with another version of the library, which then takes part as `before`.
//!
//! With `inputs` it only writes the input of each kind into DIR, for `tools/speed.sh`.
//!
//! Each run is a process of its own (`bench MEASURE SIDE KIND`), so that no run finds memory that another one
//! left behind. The sides take turns.

use differential::reference::Reference;
use std::fmt::Write;
use std::hint::black_box;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use yeoul::Term;

const COLS: usize = 120;
const ROWS: usize = 40;
const SCROLLBACK: usize = 10_000;
/// Input for one pass, and what a host reads at once.
const INPUT: usize = 8 << 20;
const CHUNK: usize = 64 << 10;
const RUNS: usize = 5;
/// How long one run feeds the input again and again.
const TIME: Duration = Duration::from_millis(400);

type Add = fn(&mut String, usize);

/// Each writes one line, or one screen, of its kind.
const KINDS: [(&str, Add); 9] = [
    ("plain", plain),
    ("short", short),
    ("sgr", sgr),
    ("cjk", cjk),
    ("mixed", mixed),
    ("emoji", emoji),
    ("marks", marks),
    ("redraw", redraw),
    ("editor", editor),
];
/// Name, unit, and how many of what [`run`] returns make one. The last three look at all cells of the screen, look at
/// them with those of the scrollback, and get the text of all that.
const MEASURES: [(&str, &str, f64); 5] = [
    ("speed", "MiB/s", 1.0),
    ("memory", "MiB", 1024.0),
    ("screen", "us", 1.0),
    ("cells", "ms", 1000.0),
    ("text", "ms", 1000.0),
];
const SIDES: [&str; 2] = ["yeoul", "alacritty_terminal"];

/// Lines of different lengths, some longer than the screen is wide.
fn plain(out: &mut String, round: usize) {
    let words = "the quick brown fox jumps over the lazy dog and runs away from it all ";
    let len = 20 + round * 37 % 130;
    out.extend(words.chars().cycle().skip(round % words.len()).take(len));
    out.push_str("\r\n");
}

/// What a build or a listing prints: short lines, some empty, with a coloured word here and there.
fn short(out: &mut String, round: usize) {
    let _ = match round % 5 {
        0 => write!(
            out,
            "\x1b[1;32m   Compiling\x1b[0m crate-{round} v0.{}.1",
            round % 40
        ),
        1 => write!(
            out,
            "-rw-r--r-- 1 user {:>6} file{round}.rs",
            round * 37 % 99_999
        ),
        2 => write!(out, "\x1b[34mdir-{round}\x1b[0m"),
        3 => Ok(()),
        _ => write!(out, "test case_{round} ... \x1b[32mok\x1b[m"),
    };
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

/// 20 to 69 characters of `words`, from a different one each time.
fn some_of(out: &mut String, words: &str, round: usize) {
    let len = 20 + round * 13 % 50;
    out.extend(words.chars().cycle().skip(round % 20).take(len));
    out.push_str("\r\n");
}

fn cjk(out: &mut String, round: usize) {
    let words = "한글 텍스트와 漢字 그리고 かな 가 섞인 줄입니다. ";
    some_of(out, words, round);
}

/// Korean with about as much ASCII.
fn mixed(out: &mut String, round: usize) {
    let words =
        "error: src/main.rs 파일의 42번째 줄에서 값을 찾지 못했습니다 (code 7), retry 하세요. ";
    some_of(out, words, round);
}

/// With joiners, variation selectors and skin tones, as they come in real text.
fn emoji(out: &mut String, round: usize) {
    let words = "✅ done 🚀 😀👍🏽 ok ❤️ 👩‍💻 build 🎉🎉 ⚠️ ";
    some_of(out, words, round);
}

/// Decomposed Latin and Korean, and a script that is written with marks.
fn marks(out: &mut String, round: usize) {
    let words = "cafe\u{301} re\u{301}sume\u{301} nai\u{308}ve \u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af} नमस्ते a\u{302}\u{323} ";
    some_of(out, words, round);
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

/// The same as an editor draws code: a word or two of each colour, and comments in Korean.
fn editor(out: &mut String, round: usize) {
    const WORDS: [&str; 10] = [
        "let",
        "화면을",
        "render",
        "(",
        "다시",
        "그린다",
        "=",
        "buffer",
        "한 줄",
        "//",
    ];
    if round == 0 {
        out.push_str("\x1b[?1049h");
    }
    for row in 1..=ROWS {
        let _ = write!(
            out,
            "\x1b[{row};1H\x1b[2m│\x1b[0m\x1b[48;5;236m{row:>4} \x1b[0m"
        );
        for word in 0..12 {
            let color = (row * 5 + word * 3 + round) % 200 + 30;
            let text = WORDS[(row + word * 7 + round) % WORDS.len()];
            let _ = write!(out, "\x1b[38;2;{color};130;90m{text}\x1b[39m ");
        }
        out.push_str("\x1b[K");
    }
}

fn input(kind: &str) -> Vec<u8> {
    let (_, add) = KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .expect("a kind");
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

    /// Cells with an `x` in the last `history` rows of the scrollback and on the screen.
    fn count(&self, history: usize) -> usize {
        match self {
            Side::Ours(term) => (-(history as isize)..ROWS as isize)
                .filter_map(|line| term.row(line))
                .map(|row| row.cells().filter(|cell| cell.ch == 'x').count())
                .sum(),
            Side::Theirs(term) => term.count(history, ROWS, 'x'),
        }
    }

    fn text(&self, history: usize) -> String {
        match self {
            Side::Ours(term) => {
                let mut text = String::new();
                for line in -(history as isize)..ROWS as isize {
                    if let Some(row) = term.row(line) {
                        row.push_text(&mut text);
                        text.push('\n');
                    }
                }
                text
            }
            Side::Theirs(term) => term.text(history, ROWS),
        }
    }
}

/// Microseconds that `read` takes: the least of as many calls as there is time for.
fn least(read: impl Fn()) -> f64 {
    let start = Instant::now();
    let mut least = f64::MAX;
    while start.elapsed() < TIME {
        let start = Instant::now();
        read();
        least = least.min(start.elapsed().as_secs_f64() * 1e6);
    }
    least
}

/// Resident memory of this process in KiB, from `/proc` or, where there is none, from `ps`.
fn resident() -> u64 {
    if !Path::new("/proc/self/status").exists() {
        let id = std::process::id().to_string();
        let output = Command::new("ps").args(["-o", "rss=", "-p", &id]).output();
        let text = String::from_utf8_lossy(&output.expect("ps").stdout).into_owned();
        return text.trim().parse().expect("a number");
    }
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    line.and_then(|line| line.split_whitespace().nth(1))
        .and_then(|number| number.parse().ok())
        .expect("VmRSS")
}

/// One run: MiB/s with the scrollback full from the start, KiB for the terminal once it is full, or the microseconds to
/// read it then.
fn run(what: &str, side: &str, kind: &str) -> f64 {
    let bytes = input(kind);
    let before = resident();
    let mut term = Side::new(side);
    term.feed(&bytes);
    if what == "memory" {
        return resident().saturating_sub(before) as f64;
    }
    // The alternate screen has none.
    let history = if matches!(kind, "redraw" | "editor") {
        0
    } else {
        SCROLLBACK
    };
    match what {
        "screen" => return least(|| _ = black_box(term.count(0))),
        "cells" => return least(|| _ = black_box(term.count(history))),
        "text" => return least(|| drop(black_box(term.text(history)))),
        _ => {}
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
    if let [what, dir] = args.as_slice()
        && what == "inputs"
    {
        std::fs::create_dir_all(dir).expect("the folder");
        for (kind, _) in KINDS {
            std::fs::write(Path::new(dir).join(kind), input(kind)).expect("a file");
        }
        return;
    }
    if let [what, side, kind] = args.as_slice() {
        println!("{}", run(what, side, kind));
        return;
    }
    let me = std::env::current_exe().expect("this program");
    let child = |program: &Path, what: &str, side: &str, kind: &str| -> f64 {
        let output = Command::new(program)
            .args([what, side, kind])
            .output()
            .expect("a run");
        assert!(output.status.success(), "{what} {side} {kind}: {output:?}");
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("a number")
    };
    let mut sides: Vec<(&str, &Path, &str)> = SIDES
        .iter()
        .map(|side| (*side, me.as_path(), *side))
        .collect();
    if let [other] = args.as_slice() {
        sides.insert(0, ("before", Path::new(other), SIDES[0]));
    }
    println!(
        "{} {}, {COLS}x{ROWS}, {SCROLLBACK} rows of scrollback, chunks of {} KiB, {RUNS} runs: median (lowest to highest)",
        std::env::consts::ARCH,
        std::env::consts::OS,
        CHUNK >> 10
    );
    for (what, unit, scale) in MEASURES {
        for (kind, _) in KINDS {
            let mut runs = vec![Vec::new(); sides.len()];
            for _ in 0..RUNS {
                for ((_, program, side), runs) in sides.iter().zip(&mut runs) {
                    runs.push(child(program, what, side, kind) / scale);
                }
            }
            for ((name, ..), runs) in sides.iter().zip(runs) {
                let [low, median, high] = spread(runs);
                println!(
                    "{what:<6} {kind:<6} {name:<18} {median:>7.2} {unit} ({low:.2} to {high:.2})"
                );
            }
        }
    }
}
