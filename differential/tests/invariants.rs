//! What has to hold for the library alone, on random programs.

use differential::program::{self, Kinds, Op, Random};
use differential::raw;
use yeoul::{CellWidth, Colors, Event, Grid, ImageFormat, Placement, Term};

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

const LETTERS: [u8; 26] = *b"aqiIpftomsvxywhXYcrCUPBzdZ";

/// One command of kitty's protocol. Most have what a picture needs, so that there are some to go wrong with.
fn kitty(random: &mut Random) -> Vec<u8> {
    let number = |random: &mut Random| match random.below(12) {
        0 => String::from("4294967295"),
        1 => String::from("-1"),
        2 => String::from("2147483648"),
        3 => String::from("1000"),
        4 => String::from("99999999999999999999"),
        _ => random.below(6).to_string(),
    };
    let (width, height) = (1 + random.below(40), 1 + random.below(60));
    let mut text = String::from("\x1b_G");
    let action = random.pick(&["T", "T", "T", "t", "p", "p", "d", "q", "f"]);
    text += &format!("a={action},i={}", random.below(4));
    let depth = 3 + random.below(2);
    let mut len = 0;
    if matches!(action, "T" | "t" | "q") {
        text += &format!(",f={},s={width},v={height}", depth * 8);
        len = (width * height * depth).div_ceil(3) * 4 - random.below(8) / 7 * 4;
    }
    if action == "d" {
        let what = random.pick(&[
            "a", "A", "i", "I", "n", "c", "C", "p", "q", "x", "Y", "z", "R",
        ]);
        text += &format!(",d={what}");
    }
    for _ in 0..random.below(5) {
        let letter = LETTERS[2 + random.below(LETTERS.len() - 2)];
        if !matches!(letter, b'f' | b's' | b'v' | b't' | b'o' | b'd') || random.below(8) == 0 {
            text += &format!(",{}={}", letter as char, number(random));
        }
    }
    text.push(';');
    text += &"A".repeat(len);
    text += "\x1b\\";
    text.into_bytes()
}

fn sixel(random: &mut Random) -> Vec<u8> {
    let mut text = String::from("\x1bPq");
    for _ in 0..random.below(12) {
        text += &match random.below(6) {
            0 => String::from("-"),
            1 => String::from("$"),
            2 => format!("!{}~", random.below(90)),
            3 => format!("\"1;1;{};{}", random.below(50), random.below(50)),
            4 => format!("#{};2;100;0;50", random.below(300)),
            _ => String::from("@N"),
        };
    }
    text += "\x1b\\";
    text.into_bytes()
}

fn file(random: &mut Random) -> Vec<u8> {
    let size = |random: &mut Random| random.pick(&["auto", "3", "0", "25px", "50%", "999999", "x"]);
    let (width, height) = (size(random), size(random));
    let arguments = format!(
        "inline=1;width={width};height={height};preserveAspectRatio={};doNotMoveCursor={}",
        random.below(2),
        random.below(2)
    );
    // GIF89a, 20 by 40 or 10,000 by 1.
    let data = random.pick(&["R0lGODlhFAAoAA==", "R0lGODlhECcBAA==", "R0lG"]);
    let text = if random.below(3) == 0 {
        format!(
            "\x1b]1337;MultipartFile={arguments}\x07\x1b]1337;FilePart={data}\x07\x1b]1337;FileEnd\x07"
        )
    } else {
        format!("\x1b]1337;File={arguments}:{data}\x07")
    };
    text.into_bytes()
}

/// What moves, cuts or covers pictures.
fn around(random: &mut Random) -> Vec<u8> {
    let (a, b) = (random.below(12), random.below(12));
    let text = match random.below(22) {
        0 => format!("\x1b[{a};{b}H"),
        1 => format!("\x1b[{a};{b}r"),
        2 => format!("\x1b[{a}S"),
        3 => format!("\x1b[{a}T"),
        4 => format!("\x1b[{a}L"),
        5 => format!("\x1b[{a}M"),
        6 => format!("\x1b[{a}@"),
        7 => format!("\x1b[{a}P"),
        8 => format!("\x1b[{}J", a % 4),
        9 => format!("\x1b[{}K", a % 3),
        10 => format!("\x1b[?69h\x1b[{a};{b}s"),
        11 => String::from("\x1b[?69l"),
        12 => String::from(random.pick(&["\x1b[?1049h", "\x1b[?1049l", "\x1b[?80h", "\x1b[?80l"])),
        13 => String::from("\x1bM"),
        14 => format!("\x1b[{a}X"),
        15 => format!("\x1b[1;{a};4;{b};{b};{a}$v"),
        16 => format!(
            "\x1b[38;5;{}m\u{10eeee}\u{305}\u{305}\u{10eeee}\u{305}\u{30d}\x1b[m",
            a % 4
        ),
        17 if a == 0 => String::from("\x1bc"),
        18 if a == 0 => String::from("\x1b[3J"),
        _ => String::from(random.pick(&["\n", "\n\n\n", "\r\n", "text", "漢字", "a b c d e f g"])),
    };
    text.into_bytes()
}

fn check_place(place: &Placement) {
    let image = &place.image;
    assert!((1..=10_000).contains(&image.width) && (1..=10_000).contains(&image.height));
    let pixels = image.width as usize * image.height as usize;
    match image.format {
        ImageFormat::Rgb => assert_eq!(image.data.len(), pixels * 3),
        ImageFormat::Rgba => assert_eq!(image.data.len(), pixels * 4),
        _ => {}
    }
    let source = place.source;
    assert!(source.width > 0 && source.x + source.width <= image.width);
    assert!(source.height > 0 && source.y + source.height <= image.height);
    assert!((1..=1000).contains(&place.rows) && (1..=1000).contains(&place.cols));
    for number in [place.x, place.y, place.width, place.height] {
        assert!(number.is_finite(), "{place:?}");
    }
    assert!(place.width > 0.0 && place.height > 0.0, "{place:?}");
}

fn check_pictures(term: &Term, limit: usize, moved: bool) {
    let mut bytes = 0;
    let grids = [term.main_grid(), term.grid()];
    for grid in &grids[..1 + usize::from(term.modes().alt_screen)] {
        let places = grid.placements();
        assert!(places.len() <= 1024 && grid.images().len() <= 1024);
        bytes += (grid.images().iter())
            .map(|(_, _, image)| image.data.len())
            .sum::<usize>();
        for place in &places {
            check_place(place);
            // One whose rows are all gone goes too.
            let end = place.line + place.rows as isize;
            assert!(place.is_virtual || end > -(grid.history_len() as isize));
        }
        // What is in cells has them for itself, until some are `moved` onto others: by text that wraps anew, which
        // takes the corners of pictures along, or by rows of which only a part scrolls.
        let own: Vec<_> = (places.iter())
            .filter(|place| place.in_cells && !place.is_virtual && !moved)
            .collect();
        for (at, a) in own.iter().enumerate() {
            for b in &own[at + 1..] {
                let rows =
                    a.line.max(b.line)..(a.line + a.rows as isize).min(b.line + b.rows as isize);
                let cols = a.col.max(b.col)..(a.col + a.cols).min(b.col + b.cols);
                assert!(rows.is_empty() || cols.is_empty(), "{a:?}\n{b:?}");
            }
        }
    }
    assert!(bytes <= limit, "{bytes} of {limit}");
    let shown = term.pictures(-(term.grid().history_len() as isize)..term.rows() as isize);
    for place in &shown {
        check_place(place);
        assert!(!place.is_virtual && place.col + place.cols <= term.cols());
    }
    assert!(shown.is_sorted_by_key(|place| place.z));
}

/// Of what places pictures on a screen and moves them there, only a part is proved.
#[test]
fn pictures_stay_whole_and_cuts_do_not_matter() {
    let mut seen = 0;
    for seed in 0..PROGRAMS {
        let mut random = Random::new(seed);
        let (cols, rows) = (2 + random.below(14), 1 + random.below(9));
        let scrollback = random.below(12);
        let limit = [1 << 20, 1 << 20, 9_000, 0][random.below(4)];
        let new = || {
            let mut term = Term::new(cols, rows, scrollback);
            term.set_image_limit(limit);
            term
        };
        let (mut term, mut cut) = (new(), new());
        let mut moved = false;
        for _ in 0..random.below(40) {
            if random.below(14) == 0 {
                moved = true;
                let (cols, rows) = (2 + random.below(14), 1 + random.below(9));
                term.resize(cols, rows);
                cut.resize(cols, rows);
            } else {
                let bytes = match random.below(9) {
                    0 | 1 => kitty(&mut random),
                    2 => sixel(&mut random),
                    3 => file(&mut random),
                    _ => around(&mut random),
                };
                let at = random.below(bytes.len() + 1);
                let mut told = cut.feed(&bytes[..at]);
                told.extend(cut.feed(&bytes[at..]));
                assert_eq!(term.feed(&bytes), told, "seed {seed}");
            }
            check(&term, scrollback);
            moved |= term.modes().left_right_margins;
            check_pictures(&term, limit, moved);
            assert_eq!(state(&term), state(&cut), "seed {seed}");
            seen += term.main_grid().placements().len();
        }
    }
    assert!(seen > 50_000, "{seen}");
}
