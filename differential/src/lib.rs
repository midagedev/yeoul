//! Feeds the same input to `rattle-vt` and to `alacritty_terminal`, and compares everything both keep.
//!
//! `alacritty_terminal` is used only through its public API. It is a second opinion, not the reference: where the two
//! differ on purpose, `docs/differences.md` has the reasons, [`known`] keeps programs away from the case, and `tests/differences.rs`
//! holds both results.

pub mod cases;
pub mod known;
pub mod program;
pub mod raw;
pub mod reference;
pub mod snapshot;

use known::{Avoid, Known};
use program::{Op, Program};
use rattle_vt::Term;
use reference::Reference;
use snapshot::Snapshot;

/// The first step after which the two differ.
#[derive(Clone, Debug)]
pub struct Mismatch {
    pub step: usize,
    pub what: String,
}

/// How much of the random programs was compared.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Steps, with text and REP counted by the character.
    pub compared: u64,
    /// Those left out for a known difference.
    pub skipped: u64,
    pub resizes: u64,
    /// Programs that ended early at a resize.
    pub ended: u64,
}

/// [`compare_counting`] without the counts.
#[must_use]
pub fn compare(program: &Program, all: bool) -> Option<Mismatch> {
    compare_counting(program, all, &mut Stats::default())
}

/// Runs a program on both. Known differences are avoided as [`known::Known`] says, unless `all`.
pub fn compare_counting(program: &Program, all: bool, stats: &mut Stats) -> Option<Mismatch> {
    let mut ours = Term::new(program.cols, program.rows, program.scrollback);
    let mut theirs = Reference::new(program.cols, program.rows, program.scrollback);
    let mut known = Known::new(program.scrollback);
    for (step, op) in program.ops.iter().enumerate() {
        // Text goes in one character at a time, so that a known difference costs only that character, also when REP repeats it.
        let parts: Vec<Op> = match op {
            Op::Text(text) if !all => text.chars().map(|ch| Op::Text(ch.into())).collect(),
            _ if !all && op.is_repeat() => {
                vec![Op::repeat(1); op.param(0).max(1)]
            }
            _ => vec![op.clone()],
        };
        // What a resize has to keep: the text that is there once the number of rows has changed.
        let mut kept = None;
        let mut events = Vec::new();
        if let Op::Resize(_, rows) = op {
            let mut before = ours.clone();
            before.resize(ours.cols(), *rows);
            kept = Some(Snapshot::of_main(&before).lines());
        }
        for op in parts {
            let before = match known.difference(&ours, &op) {
                _ if all => Vec::new(),
                Avoid::No => Vec::new(),
                Avoid::Skip(_) => {
                    stats.skipped += 1;
                    continue;
                }
                Avoid::After(_, bytes) => bytes,
            };
            events.extend(ours.feed(&before));
            theirs.feed(&before);
            stats.compared += 1;
            if let Op::Resize(cols, rows) = op {
                stats.resizes += 1;
                ours.resize(cols, rows);
                theirs.resize(cols, rows);
            } else {
                let bytes = op.bytes();
                events.extend(ours.feed(&bytes));
                theirs.feed(&bytes);
            }
        }
        let now = Snapshot::of(&ours).with(events);
        let their_events = theirs.events();
        let theirs_now = theirs.snapshot().with(their_events);
        if program.scrollback == LARGE
            && kept.is_some_and(|kept| kept != Snapshot::of_main(&ours).lines())
        {
            let what = format!("the resize changed our text\n{}", now.picture());
            return Some(Mismatch { step, what });
        }
        if let Some(what) = now.difference(&theirs_now) {
            let leaves_alt =
                matches!(op, Op::Csi { private: "?", params, last: 'l' } if params == "1049");
            if !all && (matches!(op, Op::Resize(..)) || (leaves_alt && known.any_resize())) {
                // 24: where the rows end up is each one's own choice. Nothing after this can be compared.
                stats.ended += 1;
                return None;
            }
            return Some(Mismatch { step, what });
        }
        if let (false, Op::Resize(..)) = (all, op)
            && (now.has_coloured_blank() || known.coloured_alt())
        {
            // 25: rows cleared from here on can keep old colours there.
            stats.ended += 1;
            return None;
        }
    }
    None
}

/// Scrollback that a random program can't fill.
pub const LARGE: usize = 1000;

/// Removes steps, and shortens text, for as long as the two still differ.
#[must_use]
pub fn shrink(program: &Program, all: bool) -> Program {
    let mut best = program.clone();
    if let Some(mismatch) = compare(&best, all) {
        best.ops.truncate(mismatch.step + 1);
    }
    loop {
        let mut smaller = false;
        let mut at = best.ops.len();
        while at > 0 {
            at -= 1;
            let mut trial = best.clone();
            trial.ops.remove(at);
            if compare(&trial, all).is_some() {
                best = trial;
                smaller = true;
                continue;
            }
            if let Op::Text(text) = &best.ops[at] {
                let mut text = text.clone();
                if text.chars().count() > 1 {
                    text.pop();
                    let mut trial = best.clone();
                    trial.ops[at] = Op::Text(text);
                    if compare(&trial, all).is_some() {
                        best = trial;
                        smaller = true;
                    }
                }
            }
        }
        if !smaller {
            return best;
        }
    }
}
