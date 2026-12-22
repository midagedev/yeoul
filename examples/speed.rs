//! Prints how many MiB of each file a terminal takes in a second.
//!
//! usage: speed FILE...
//!
//! 120 by 40 cells, 10,000 rows of scrollback that are full before the time starts, and 64 KiB for each call.
//! `tools/speed.sh` compares several builds of this program.

use std::process::ExitCode;
use std::time::Instant;
use yeoul::Term;

fn feed(term: &mut Term, bytes: &[u8]) -> usize {
    let mut events = 0;
    for chunk in bytes.chunks(64 << 10) {
        events += term.feed(chunk).len();
    }
    events
}

fn main() -> ExitCode {
    for path in std::env::args().skip(1) {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{path}: {error}");
                return ExitCode::FAILURE;
            }
        };
        let mut term = Term::new(120, 40, 10_000);
        let mut events = feed(&mut term, &bytes);
        let start = Instant::now();
        let mut passes = 0;
        while passes == 0 || start.elapsed().as_millis() < 300 {
            events += feed(&mut term, &bytes);
            passes += 1;
        }
        let seconds = start.elapsed().as_secs_f64();
        let mib = (bytes.len() * passes) as f64 / 1_048_576.0;
        println!("{path} {:.1} {events}", mib / seconds);
    }
    ExitCode::SUCCESS
}
