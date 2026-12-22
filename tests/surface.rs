//! What an embedder that snapshots a terminal needs, read through the public API only: everything of both screens
//! without switching between them, and enough to tell each mode.

use rattle_vt::{CellWidth, Charset, Color, Cursor, Grid, Row, Term};

#[derive(Debug, PartialEq)]
struct Position {
    row: u16,
    col: u16,
    pending_wrap: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pen {
    fg: Color,
    bg: Color,
    attrs: u16,
}

#[derive(Debug, PartialEq)]
struct Cell {
    ch: char,
    combining: String,
    pen: Pen,
    width: CellWidth,
}

#[derive(Debug, PartialEq)]
struct RowDump {
    cells: Vec<Cell>,
    wrapped: bool,
    pushed_wide: bool,
}

#[derive(Debug, PartialEq)]
struct GridDump {
    /// Scrollback first.
    rows: Vec<RowDump>,
    cursor: Position,
    pen: Pen,
    saved_cursor: Position,
    saved_pen: Pen,
    kitty_keyboard: u8,
    line_drawing: [bool; 4],
    saved_line_drawing: [bool; 4],
}

fn position(cursor: &Cursor) -> Position {
    Position {
        row: cursor.row as u16,
        col: cursor.col as u16,
        pending_wrap: cursor.pending_wrap,
    }
}

fn pen(pen: rattle_vt::Pen) -> Pen {
    Pen {
        fg: pen.fg,
        bg: pen.bg,
        attrs: pen.attrs.bits(),
    }
}

fn dump_row(row: &Row) -> RowDump {
    let cell = |cell: &rattle_vt::Cell| Cell {
        ch: cell.ch,
        combining: cell.marks().to_owned(),
        pen: pen(cell.pen),
        width: cell.width,
    };
    RowDump {
        cells: row.cells().iter().map(cell).collect(),
        wrapped: row.is_wrapped(),
        pushed_wide: row.is_wide_pushed(),
    }
}

fn dump_grid(grid: &Grid, rows: usize, history: usize) -> GridDump {
    let first = -(grid.history_len().min(history) as isize);
    let drawing = |cursor: &Cursor| cursor.charsets.map(|set| set == Charset::LineDrawing);
    GridDump {
        rows: (first..rows as isize)
            .map(|line| dump_row(grid.row(line).expect("a row")))
            .collect(),
        cursor: position(grid.cursor()),
        pen: pen(grid.cursor().pen),
        saved_cursor: position(grid.saved_cursor()),
        saved_pen: pen(grid.saved_cursor().pen),
        kitty_keyboard: grid.kitty_keyboard(),
        line_drawing: drawing(grid.cursor()),
        saved_line_drawing: drawing(grid.saved_cursor()),
    }
}

/// The hidden main screen if the alternate one is shown, and the one that is shown.
fn dump(term: &Term, history: usize) -> (Option<GridDump>, GridDump) {
    let main = term
        .modes()
        .alt_screen
        .then(|| dump_grid(term.main_grid(), term.rows(), history));
    (main, dump_grid(term.grid(), term.rows(), history))
}

#[test]
fn both_screens_can_be_read_at_once() {
    let mut term = Term::new(4, 2, 100);
    term.feed(b"1\r\n2\r\n3\r\n\x1b[31mabcd\x1b[>1u\x1b)0\x1b[?1049h\x1b[mxy\x1b[>3u\x1b7\r");
    let (main, shown) = dump(&term, 1);
    let main = main.expect("the main screen");
    let text = |dump: &GridDump| {
        let row = |row: &RowDump| row.cells.iter().map(|cell| cell.ch).collect::<String>();
        dump.rows.iter().map(row).collect::<Vec<_>>()
    };
    assert_eq!(text(&main), ["2   ", "3   ", "abcd"]);
    assert_eq!(
        main.saved_cursor,
        Position {
            row: 1,
            col: 3,
            pending_wrap: true
        }
    );
    assert_eq!(main.saved_line_drawing, [false, true, false, false]);
    assert_ne!(main.saved_pen, Pen::default());
    assert_eq!((main.kitty_keyboard, shown.kitty_keyboard), (1, 3));
    assert_eq!(shown.pen, Pen::default());
    assert_eq!(
        shown.cursor,
        Position {
            row: 1,
            col: 0,
            pending_wrap: false
        }
    );
    assert_eq!(shown.rows.len(), 2);
    term.feed(b"\x1b[?1049l");
    let (none, shown) = dump(&term, 100);
    assert!(none.is_none());
    assert_eq!(shown.rows.len(), 4);
}
