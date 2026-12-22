//! usage: inputs DIR COUNT
//!
//! Writes COUNT files of terminal output into DIR, the same ones every time, to compare two builds of
//! `examples/screen.rs` with `tools/screen-states.sh`. A third of them is ordinary output, a third uses everything the
//! random programs have, and a third is random bytes.

use differential::program::{self, Kinds};
use differential::raw;
use std::path::PathBuf;

/// Random programs in one file. They follow each other, so each one starts on the screen the last one left.
const PROGRAMS: u64 = 40;

/// What the random programs leave out, as the other library does something else.
const MORE: [&str; 8] = [
    "\x1b[!p",
    "\x1b[c\x1b[>c",
    "\x1b[?6n\x1b[?47$p",
    "\x1b]2; space\u{9b}\x07",
    "\x1b]2;gone\x18",
    "\x1b]8;id=9;http://a\x1b\\link",
    "e\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\
     \u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{302}",
    "\x1b[7 q\x1b[3 q",
];

/// Links enough to fill the table over the lines of one file.
fn links(seed: u64) -> String {
    (0..150)
        .map(|number| format!("\x1b]8;;file:///{seed}/{number}\x07{}", number % 10))
        .collect::<String>()
        + "\x1b]8;;\x07\r\n"
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, count] = args.as_slice() else {
        eprintln!("usage: inputs DIR COUNT");
        std::process::exit(2);
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir)?;
    let count: u64 = count.parse().expect("a number");
    for file in 0..count {
        let mut bytes = Vec::new();
        for seed in file * PROGRAMS..(file + 1) * PROGRAMS {
            match file % 3 {
                0 => {
                    let line = format!(
                        "\x1b[1;3{}m{seed:>5}\x1b[m 漢字 e\u{301} file-{file}\t",
                        seed % 8
                    );
                    bytes.extend_from_slice(line.as_bytes());
                    bytes.extend_from_slice("text ".repeat(seed as usize % 30).as_bytes());
                    bytes.extend_from_slice(b"\r\n");
                    if file % 30 == 0 {
                        bytes.extend_from_slice(links(seed).as_bytes());
                    }
                }
                1 => {
                    for op in &program::random(seed, Kinds::ALL, 80).ops {
                        bytes.extend(op.bytes());
                    }
                    bytes.extend_from_slice(MORE[seed as usize % MORE.len()].as_bytes());
                    if seed % 16 == 0 {
                        let long = "x".repeat(1000 * (1 + seed as usize / 16 % 5));
                        bytes.extend_from_slice(format!("\x1b]2;{long}\x07").as_bytes());
                        bytes.extend_from_slice(format!("\x1b]8;;{long}\x07b").as_bytes());
                    }
                }
                _ => bytes.extend(raw::random(seed).concat()),
            }
        }
        std::fs::write(dir.join(format!("{file:03}")), bytes)?;
    }
    Ok(())
}
