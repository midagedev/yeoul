//! usage: fuzz [FIRST_SEED [COUNT [LENGTH [KINDS]]]]
//!
//! Runs random programs and prints the smallest form of those on which the two terminals differ. `KINDS` is any of
//! `w` (wide characters and marks), `r` (resizes) and `a` (the alternate screen); default all.

use differential::program::{self, Kinds, Op};
use differential::{compare, raw, shrink};
use std::collections::BTreeMap;

/// `fuzz raw FIRST_SEED COUNT`
fn raw(first: u64, count: u64) {
    let mut found = std::collections::BTreeSet::new();
    for seed in first..first + count {
        let bytes = raw::random(seed);
        if raw::compare(&bytes.concat()).is_some() && found.len() < 40 {
            found.insert(raw::shrink(&bytes, |bytes| raw::compare(bytes).is_some()).concat());
        }
    }
    for bytes in &found {
        let what = raw::compare(bytes).expect("still different");
        let what: Vec<&str> = what
            .lines()
            .map(|line| line.trim_end_matches([' ', '|']))
            .collect();
        println!(
            "=== {:?}\n{}",
            bytes.escape_ascii().to_string(),
            what.join("\n")
        );
    }
    println!("{} kinds", found.len());
    std::process::exit(i32::from(!found.is_empty()));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "raw") {
        let number = |index: usize| args[index].parse().expect("a number");
        raw(number(1), number(2));
    }
    let number = |index: usize, default: u64| {
        args.get(index)
            .map_or(default, |arg| arg.parse().expect("a number"))
    };
    let kinds = args.get(3).map_or(Kinds::ALL, |kinds| Kinds {
        wide: kinds.contains('w'),
        resize: kinds.contains('r'),
        alt: kinds.contains('a'),
        own: false,
    });
    let first = number(0, 0);
    // By the last step, which is the one that shows the difference: the shortest program for each.
    let mut found: BTreeMap<String, (usize, u64, String)> = BTreeMap::new();
    let mut bad = 0u64;
    for seed in first..first + number(1, 10_000) {
        let program = program::random(seed, kinds, number(2, 40) as usize);
        if compare(&program, false).is_none() {
            continue;
        }
        bad += 1;
        if bad > 3000 {
            break;
        }
        let small = shrink(&program, false);
        let mismatch = compare(&small, false).expect("still different");
        let key: String = match small.ops.last() {
            Some(Op::Text(_)) => String::from("text"),
            Some(Op::Resize(..)) => String::from("resize"),
            op => format!("{op:?}")
                .chars()
                .filter(|ch| !ch.is_ascii_digit())
                .collect(),
        };
        let entry = (
            small.ops.len(),
            seed,
            format!("{small:?}\n{}", mismatch.what),
        );
        let best = found.entry(key).or_insert_with(|| entry.clone());
        if entry.0 < best.0 {
            *best = entry;
        }
    }
    for (key, (_, seed, what)) in &found {
        println!("=== {key} seed {seed}\n{what}");
    }
    println!("{bad} programs differ, {} kinds", found.len());
    std::process::exit(i32::from(bad > 0));
}
