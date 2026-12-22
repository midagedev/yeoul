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
                }
                1 => {
                    for op in &program::random(seed, Kinds::ALL, 80).ops {
                        bytes.extend(op.bytes());
                    }
                }
                _ => bytes.extend(raw::random(seed).concat()),
            }
        }
        std::fs::write(dir.join(format!("{file:03}")), bytes)?;
    }
    Ok(())
}
