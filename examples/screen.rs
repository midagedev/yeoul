//! Reads the bytes of a file into a terminal and prints the screen as text.
//!
//! usage: screen [--state] FILE [COLSxROWS]...
//!
//! With several sizes, the input is cut into equal parts and the terminal is resized before each. `--state` prints
//! everything the library keeps in place of the text, to compare two builds of it.

use std::process::ExitCode;
use yeoul::{Attrs, CellWidth, Charset, Color, Colors, Cursor, Event, Grid, LinkId, Slot, Term};

fn size(text: &str) -> Option<(usize, usize)> {
    let (cols, rows) = text.split_once('x')?;
    Some((cols.parse().ok()?, rows.parse().ok()?))
}

fn color(color: Color) -> String {
    match color {
        Color::Default => String::from("-"),
        Color::Indexed(index) => format!("{index}"),
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
    }
}

fn rgb(rgb: Option<(u8, u8, u8)>) -> String {
    match rgb {
        Some((red, green, blue)) => format!("{red:02x}{green:02x}{blue:02x}"),
        None => String::from("-"),
    }
}

fn link(term: &Term, link: LinkId) -> String {
    match term.hyperlink(link) {
        Some(link) => format!(" link {:?} {:?}", link.id, link.uri),
        None => String::new(),
    }
}

fn print_event(event: &Event) {
    match event {
        Event::Title(title) => println!("title {title:?}"),
        Event::Bell => println!("bell"),
        Event::Reply(reply) => println!("reply {reply:?}"),
        Event::Copy(text) => println!("copy {text:?}"),
    }
}

fn print_cursor(term: &Term, name: &str, cursor: &Cursor) {
    let mut sets = String::new();
    for set in cursor.charsets {
        sets.push(match set {
            Charset::LineDrawing => '0',
            Charset::British => 'A',
            Charset::Ascii => 'B',
        });
    }
    println!(
        "{name} {} {} {} pen {} {} {} {:?} sets {sets} {} {:?}{}",
        cursor.row,
        cursor.col,
        cursor.pending_wrap,
        color(cursor.pen.fg),
        color(cursor.pen.bg),
        color(cursor.pen.underline),
        cursor.pen.attrs,
        cursor.active_charset,
        cursor.single_shift,
        link(term, cursor.pen.link),
    );
}

fn print_grid(term: &Term, name: &str, grid: &Grid) {
    println!(
        "{name} history {} kitty {:?} saved origin {}",
        grid.history_len(),
        grid.kitty_stack(),
        grid.saved_origin()
    );
    print_cursor(term, "cursor", grid.cursor());
    print_cursor(term, "saved", grid.saved_cursor());
    let first = -(grid.history_len() as isize);
    for line in first..term.rows() as isize {
        let Some(row) = grid.row(line) else {
            println!("no row {line}");
            continue;
        };
        println!(
            "{line} {} {} |{}|",
            row.is_wrapped(),
            row.is_wide_pushed(),
            row.text()
        );
        for (col, cell) in row.cells().enumerate() {
            if cell.is_blank() {
                continue;
            }
            let width = match cell.width {
                CellWidth::Single => 1,
                CellWidth::Wide => 2,
                CellWidth::Continuation => 0,
            };
            print!("  {col}:{:x}/{width}", u32::from(cell.ch));
            for mark in cell.marks() {
                print!("+{:x}", u32::from(mark));
            }
            if cell.pen().attrs != Attrs::empty() {
                print!(" {:x}", cell.pen().attrs.bits());
            }
            println!(
                " {} {} {}{}",
                color(cell.pen().fg),
                color(cell.pen().bg),
                color(cell.pen().underline),
                link(term, cell.pen().link)
            );
        }
    }
}

fn main() -> ExitCode {
    let mut state = false;
    let mut path = None;
    let mut sizes = Vec::new();
    for arg in std::env::args().skip(1) {
        if arg == "--state" {
            state = true;
        } else if path.is_none() {
            path = Some(arg);
        } else if let Some(size) = size(&arg) {
            sizes.push(size);
        } else {
            eprintln!("not a size: {arg}");
            return ExitCode::from(2);
        }
    }
    let Some(path) = path else {
        eprintln!("usage: screen [--state] FILE [COLSxROWS]...");
        return ExitCode::from(2);
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    if sizes.is_empty() {
        sizes.push((80, 24));
    }
    let (cols, rows) = sizes[0];
    let mut term = Term::new(cols, rows, 1000);
    term.set_host_name("screen");
    let mut colors = Colors::from_ansi(&[(0x12, 0x34, 0x56); 16]);
    colors.set(Slot::Background, (0, 0, 0));
    term.set_host_colors(colors);
    let part = bytes.len().div_ceil(sizes.len()).max(1);
    let mut parts = bytes.chunks(part);
    for &(cols, rows) in &sizes {
        term.resize(cols, rows);
        if let Some(part) = parts.next() {
            for event in term.feed(part) {
                if state {
                    print_event(&event);
                }
            }
        }
    }
    if state {
        println!(
            "{} {} {:?} {:?}",
            term.cols(),
            term.rows(),
            term.scroll_region(),
            term.side_margins()
        );
        println!("{:?}", term.modes());
        println!("title {:?} cursor {:?}", term.title(), term.cursor_style());
        for index in 0..=255 {
            print!("{} ", rgb(term.color(Slot::Indexed(index))));
        }
        for slot in [Slot::Foreground, Slot::Background, Slot::Cursor] {
            print!("{slot:?} {} ", rgb(term.color(slot)));
        }
        println!();
        let stops: Vec<usize> = (0..term.cols())
            .filter(|&col| term.is_tab_stop(col))
            .collect();
        println!("tab stops {stops:?}");
        print_grid(&term, "main", term.main_grid());
        if term.modes().alt_screen {
            print_grid(&term, "alt", term.grid());
        }
    } else {
        print!("{}", term.text());
    }
    ExitCode::SUCCESS
}
