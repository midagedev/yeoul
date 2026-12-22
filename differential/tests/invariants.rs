//! What has to hold for the library alone, on random programs.

use differential::program::{self, Kinds, Op, Random};
use differential::raw;
use rattle_vt::{CellWidth, Colors, Event, Grid, Term};

const PROGRAMS: u64 = 4_000;

/// Feeds `bytes` in chunks of random sizes, empty ones included.
fn feed_in_chunks(term: &mut Term, mut bytes: &[u8], random: &mut Random) -> Vec<Event> {
    let mut events = Vec::new();
    while !bytes.is_empty() {
        let (chunk, rest) = bytes.split_at(random.below(6).min(bytes.len()));
        events.extend(term.feed(chunk));
        bytes = rest;
    }
    events
}

fn check_grid(grid: &Grid, cols: usize, rows: usize, scrollback: usize) {
    assert!(grid.history_len() <= scrollback);
    for cursor in [grid.cursor(), grid.saved_cursor()] {
        assert!(cursor.row < rows && cursor.col < cols);
    }
    for line in -(grid.history_len() as isize)..rows as isize {
        let row = grid.row(line).expect("a row");
        let cells: Vec<_> = row.cells().collect();
        assert_eq!(cells.len(), cols);
        for (col, cell) in cells.iter().enumerate() {
            let next = cells.get(col + 1).map(|cell| cell.width);
            assert_eq!(
                cell.width == CellWidth::Wide,
                next == Some(CellWidth::Continuation),
                "column {col} of {line}"
            );
        }
        assert_ne!(cells[0].width, CellWidth::Continuation);
        let mut text = String::new();
        let mut end = 0;
        for cell in &cells {
            if cell.width != CellWidth::Continuation {
                text.push(cell.ch);
                text.extend(cell.marks());
                if cell.ch != ' ' || !cell.marks().is_empty() {
                    end = text.len();
                }
            }
        }
        assert_eq!(row.text(), text[..end]);
        let mut end = 0;
        for (columns, pen) in row.runs() {
            assert!(columns.start == end && !columns.is_empty());
            end = columns.end;
            assert!(cells[columns].iter().all(|cell| cell.pen() == pen));
            assert!(cells.get(end).is_none_or(|cell| cell.pen() != pen));
        }
        assert_eq!(end, cols);
        if row.is_wide_pushed() {
            assert!(row.is_wrapped() && cells[cols - 1].ch == ' ');
        }
    }
    assert!(grid.row(rows as isize).is_none());
    assert!(grid.row(-(grid.history_len() as isize) - 1).is_none());
}

fn check(term: &Term, scrollback: usize) {
    let (cols, rows) = (term.cols(), term.rows());
    let (top, bottom) = term.scroll_region();
    assert!(top < bottom && bottom <= rows);
    let (left, right) = term.side_margins();
    assert!(left + 2 <= right && right <= cols);
    assert!(term.modes().left_right_margins || (left, right) == (0, cols));
    let cursor = term.cursor();
    assert!(!cursor.pending_wrap || [cols, right].contains(&(cursor.col + 1)));
    check_grid(term.main_grid(), cols, rows, scrollback);
    if term.modes().alt_screen {
        check_grid(term.grid(), cols, rows, 0);
    }
    for grid in [term.main_grid(), term.grid()] {
        for line in -(grid.history_len() as isize)..rows as isize {
            for cell in grid.row(line).expect("a row").cells() {
                assert_eq!(
                    cell.pen().link.is_none(),
                    term.hyperlink(cell.pen().link).is_none()
                );
            }
        }
    }
}

/// `Debug` shows every field, also those that the API doesn't.
fn state(term: &Term) -> String {
    format!("{term:?}")
}

#[test]
fn the_screen_stays_whole_and_cuts_do_not_matter() {
    for seed in 0..PROGRAMS {
        let program = program::random(seed, Kinds::OWN, 80);
        let new = || {
            let mut term = Term::new(program.cols, program.rows, program.scrollback);
            term.set_host_name("name");
            term.set_host_colors(Colors::from_ansi(&[(1, 2, 3); 16]));
            term
        };
        let (mut term, mut whole, mut cut) = (new(), new(), new());
        let mut random = Random::new(seed);
        let mut pending = Vec::new();
        // What each of the three told the host.
        let mut told = [const { Vec::new() }; 3];
        for op in &program.ops {
            if let Op::Resize(cols, rows) = *op {
                told[1].extend(whole.feed(&pending));
                told[2].extend(feed_in_chunks(&mut cut, &pending, &mut random));
                pending.clear();
                for term in [&mut term, &mut whole, &mut cut] {
                    term.resize(cols, rows);
                }
            } else {
                told[0].extend(term.feed(&op.bytes()));
                pending.extend(op.bytes());
            }
            check(&term, program.scrollback);
        }
        told[1].extend(whole.feed(&pending));
        told[2].extend(feed_in_chunks(&mut cut, &pending, &mut random));
        assert_eq!(told[0], told[1], "seed {seed}: {program:?}");
        assert_eq!(told[0], told[2], "seed {seed}: {program:?}");
        assert_eq!(state(&whole), state(&term), "seed {seed}: {program:?}");
        assert_eq!(state(&cut), state(&term), "seed {seed}: {program:?}");
    }
}

/// A row in the scrollback gives what it gave on the screen, though it is kept in another form there.
#[test]
fn rows_stay_the_same_in_the_scrollback() {
    let mut compared = 0;
    for seed in 0..PROGRAMS {
        let program = program::random(seed, Kinds::OWN, 80);
        let mut term = Term::new(program.cols, program.rows, 1000);
        for op in &program.ops {
            if let Op::Resize(cols, rows) = *op {
                term.resize(cols, rows);
            } else {
                term.feed(&op.bytes());
            }
        }
        // Not in a sequence, on the main screen, at the bottom, and nothing colours the new rows.
        term.feed(b"\x18\x1b[?1049l\x1b[?6l\x1b[?69l\x1b[r\x1b[m\x1b[999;1H");
        let rows = term.rows();
        let dump = |term: &Term, first: isize| -> Vec<String> {
            (first..first + rows as isize)
                .map(|line| {
                    let row = term.row(line).expect("a row");
                    let cells = row.cells().map(|cell| {
                        let marks: String = cell.marks().collect();
                        format!("{:?} {marks:?} {:?} {:?}", cell.ch, cell.width, cell.pen())
                    });
                    let cells: Vec<String> = cells.collect();
                    let ends = (row.is_wrapped(), row.is_wide_pushed());
                    format!("{cells:?} {ends:?} {:?}", row.text())
                })
                .collect()
        };
        let before = dump(&term, 0);
        term.feed("\n".repeat(rows).as_bytes());
        assert_eq!(dump(&term, -(rows as isize)), before, "seed {seed}");
        compared += rows;
    }
    assert!(compared > 10_000, "{compared}");
}

#[test]
fn cuts_do_not_matter_in_random_bytes() {
    for seed in 0..20_000 {
        let bytes = raw::random(seed).concat();
        let mut whole = Term::new(7, 3, 5);
        let events = whole.feed(&bytes);
        check(&whole, 5);
        for at in 0..=bytes.len() {
            let mut cut = Term::new(7, 3, 5);
            let mut cut_events = cut.feed(&bytes[..at]);
            cut_events.extend(cut.feed(&bytes[at..]));
            assert_eq!(
                cut_events,
                events,
                "{:?} at {at}",
                bytes.escape_ascii().to_string()
            );
            assert_eq!(
                state(&cut),
                state(&whole),
                "{:?} at {at}",
                bytes.escape_ascii().to_string()
            );
        }
    }
}

#[test]
fn widening_brings_back_what_narrowing_wrapped() {
    for seed in 0..PROGRAMS {
        let mut random = Random::new(seed);
        let mut term = Term::new(40, 10, 1000);
        for _ in 0..1 + random.below(9) {
            for _ in 0..random.below(60) {
                term.feed(
                    random
                        .pick(&["a", "b", " c", "漢", "e\u{301}", "字"])
                        .as_bytes(),
                );
            }
            term.feed(b"\r\n");
        }
        let logical = |term: &Term| {
            let mut text = String::new();
            for line in -(term.grid().history_len() as isize)..term.rows() as isize {
                let row = term.row(line).expect("a row");
                let blank = usize::from(row.is_wide_pushed());
                for cell in row.cells().take(row.cells().len() - blank) {
                    if cell.width != CellWidth::Continuation {
                        text.push(cell.ch);
                        text.extend(cell.marks());
                    }
                }
                if !row.is_wrapped() {
                    text.truncate(text.trim_end_matches(' ').len());
                    text.push('\n');
                }
            }
            text.trim_end().to_owned()
        };
        let before = logical(&term);
        for _ in 0..4 {
            term.resize(2 + random.below(50), 1 + random.below(20));
            check(&term, 1000);
            assert_eq!(logical(&term), before, "seed {seed}");
        }
    }
}
