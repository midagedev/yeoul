//! Lines that go to the scrollback without being on the screen first, because more follow in the same call of `feed`.
//!
//! In small pieces the input never has enough lines for that, so both ways have to give the same.

use yeoul::{Event, Term};

/// Numbers that only depend on the last one.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = (self.0.wrapping_mul(6_364_136_223_846_793_005))
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }
}

/// All that can be read of the screen that is shown, and what the terminal has besides.
fn state(term: &Term) -> String {
    let grid = term.grid();
    let mut out = format!(
        "{:?} {:?} {:?} {:?}\n",
        grid.cursor(),
        grid.saved_cursor(),
        term.modes(),
        grid.placements()
    );
    for line in -(grid.history_len() as isize)..term.rows() as isize {
        let row = grid.row(line).unwrap();
        let cells: Vec<_> = row.cells().collect();
        out += &format!("{} {} {cells:?}\n", row.is_wrapped(), row.is_wide_pushed());
    }
    out
}

/// Feeds `input` as a whole and in pieces of up to 9 bytes.
#[track_caller]
fn feed_both(whole: &mut Term, cut: &mut Term, input: &str, random: &mut Random) {
    let events = whole.feed(input.as_bytes());
    let mut others: Vec<Event> = Vec::new();
    let mut rest = input.as_bytes();
    while !rest.is_empty() {
        let (part, more) = rest.split_at((1 + random.below(9)).min(rest.len()));
        others.extend(cut.feed(part));
        rest = more;
    }
    assert_eq!(events, others, "{input:?}");
    assert!(state(whole) == state(cut), "{input:?}");
}

fn lines(random: &mut Random, cols: usize) -> String {
    let mut out = String::new();
    for _ in 0..random.below(60) {
        match random.below(80) {
            0 => out += "\x1b[31m",
            1 => out += "\x1b[m",
            2 => out += "한글",
            3 => out += "\t",
            4 => out += "\n",
            _ => {}
        }
        let too_long = random.below(20) == 0;
        let len = random.below(cols + 1 + usize::from(too_long));
        for _ in 0..len {
            out.push(char::from(b"abcd    ~"[random.below(9)]));
        }
        out += "\r\n";
    }
    out
}

#[test]
fn whole_or_in_pieces() {
    for seed in 0..1500 {
        let mut random = Random(seed);
        let (cols, rows) = (2 + random.below(12), 1 + random.below(6));
        let mut whole = Term::new(cols, rows, [0, 1, 5, 70, 200][random.below(5)]);
        if random.below(4) == 0 {
            whole.set_image_limit(1 << 20);
        }
        let mut cut = whole.clone();
        for _ in 0..12 {
            // Most of these are states in which a line has to go over the screen.
            let mut n = |end| random.below(end);
            let before = match n(20) {
                0 => format!("\x1b[{};{}H", 1 + n(rows), 1 + n(cols)),
                1 => format!("\x1b[{};{}r\x1b[99H", 1 + n(rows), 1 + n(rows)),
                2 => format!("\x1b[?69h\x1b[{};{}s\x1b[99H", 1 + n(cols), 1 + n(cols)),
                3 => format!("\x1b[?{}{}", [7, 69, 1049, 2027, 6][n(5)], ["h", "l"][n(2)]),
                4 => format!("\x1b[4{}", ["h", "l"][n(2)]),
                5 => format!("\x1b[{}m", [0, 1, 41, 7][n(4)]),
                6 => format!("\x1b({}", ["0", "B"][n(2)]),
                7 => "\x1b[1\"q".into(),
                8 => "\x1b[!p\x1b[m\x1b[r\x1b[?69l\x1b[99H".into(),
                9 => "\x1b_Ga=T,q=2,f=24,s=1,v=1,c=2,r=2;AAAA\x1b\\".into(),
                10 => "\x1b7\x1b[99H".into(),
                11 => "\x1b[99Hwords\x1b[A".into(),
                12 => "\x1b]8;;http://a\x1b\\".into(),
                13 => "\x1b]8;;\x1b\\".into(),
                _ => String::new(),
            };
            feed_both(&mut whole, &mut cut, &before, &mut random);
            let mut input = lines(&mut random, cols);
            if random.below(3) == 0 {
                // What REP repeats is the last character, also of a line that passed.
                input += "\x1b[2b";
            }
            feed_both(&mut whole, &mut cut, &input, &mut random);
        }
        // The rows that passed are read again when they come back to the screen.
        whole.resize(cols + 3, rows + 4);
        cut.resize(cols + 3, rows + 4);
        assert!(state(&whole) == state(&cut), "seed {seed}");
    }
}

#[test]
fn what_is_kept_of_many_lines() {
    let mut term = Term::new(20, 3, 100);
    let mut input = String::new();
    for number in 0..5000 {
        input += &format!("line {number}  \r\n");
    }
    term.feed(input.as_bytes());
    assert_eq!(term.grid().history_len(), 100);
    for (line, number) in (-100..2).zip(4898..) {
        let row = term.grid().row(line).unwrap();
        assert_eq!(row.text(), format!("line {number}"));
    }
}
