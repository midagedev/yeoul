//! What a row gives in its different forms, on the screen and in the scrollback, which keeps it in another way.

use rattle_vt::{CellWidth, Color, Pen, Row, Term};

/// Each cell as its columns, its character with the marks, and the background.
fn cells(row: Row) -> Vec<(usize, String, Color)> {
    let columns = |width| match width {
        CellWidth::Single => 1,
        CellWidth::Wide => 2,
        CellWidth::Continuation => 0,
    };
    row.cells()
        .map(|cell| {
            let text = [cell.ch].into_iter().chain(cell.marks()).collect();
            (columns(cell.width), text, cell.pen().bg)
        })
        .collect()
}

fn cell(columns: usize, text: &str, bg: Color) -> (usize, String, Color) {
    (columns, text.to_owned(), bg)
}

/// Runs `check` on the first row that `input` leaves on a screen 5 columns wide, there and in the scrollback.
fn both(input: &str, check: impl Fn(Row)) {
    let mut term = Term::new(5, 2, 10);
    term.feed(input.as_bytes());
    check(term.row(0).unwrap());
    term.feed(b"\x1b[m\x1b[2;1H\n");
    assert_eq!(term.grid().history_len(), 1);
    check(term.row(-1).unwrap());
}

const NONE: Color = Color::Default;
const RED: Color = Color::Indexed(1);

#[test]
fn wide_characters_and_marks() {
    both("a\u{301}漢\u{fe0f}\u{301}b", |row| {
        let expected = [
            cell(1, "a\u{301}", NONE),
            cell(2, "漢\u{fe0f}\u{301}", NONE),
            cell(0, " ", NONE),
            cell(1, "b", NONE),
            cell(1, " ", NONE),
        ];
        assert_eq!(cells(row), expected);
        assert_eq!(row.text(), "a\u{301}漢\u{fe0f}\u{301}b");
    });
    // On the last column, and on a blank with nothing after it.
    both("abc漢\u{301}", |row| {
        assert_eq!(
            cells(row)[3..],
            [cell(2, "漢\u{301}", NONE), cell(0, " ", NONE)]
        );
    });
    both("a \u{301}", |row| {
        assert_eq!(cells(row)[1], cell(1, " \u{301}", NONE));
        assert_eq!(row.text(), "a \u{301}");
    });
}

#[test]
fn blanks_at_the_end() {
    // The row wraps, so its spaces are text, but `text` still leaves them out.
    both("ab   c", |row| {
        assert!(row.is_wrapped());
        assert_eq!((row.cells().len(), row.text().as_str()), (5, "ab"));
    });
    both("abcd漢", |row| {
        assert!(row.is_wide_pushed());
        assert_eq!((row.cells().len(), row.text().as_str()), (5, "abcd"));
    });
    // Coloured ones after the text, then plain ones.
    both("a\x1b[41m  ", |row| {
        let expected = [
            cell(1, "a", NONE),
            cell(1, " ", RED),
            cell(1, " ", RED),
            cell(1, " ", NONE),
            cell(1, " ", NONE),
        ];
        assert_eq!(cells(row), expected);
        assert_eq!(row.text(), "a");
    });
}

#[test]
fn runs_of_a_pen() {
    let red = Pen {
        bg: RED,
        ..Pen::default()
    };
    let plain = Pen::default();
    let runs = |row: Row| row.runs().collect::<Vec<_>>();
    both("", |row| assert_eq!(runs(row), [(0..5, plain)]));
    both("ab", |row| assert_eq!(runs(row), [(0..5, plain)]));
    both("a\x1b[41m漢", |row| {
        assert_eq!(runs(row), [(0..1, plain), (1..3, red), (3..5, plain)]);
    });
    both("\x1b[41mabcde", |row| assert_eq!(runs(row), [(0..5, red)]));
    both("\x1b[41mab\x1b[mcde", |row| {
        assert_eq!(runs(row), [(0..2, red), (2..5, plain)]);
    });
}

#[test]
fn text_goes_to_the_end_of_a_string() {
    both("漢b", |row| {
        let mut text = String::from("a ");
        row.push_text(&mut text);
        assert_eq!(text, "a 漢b");
    });
    // More than is copied at once.
    let long = "0123456789".repeat(20);
    let mut term = Term::new(300, 1, 10);
    term.feed(long.as_bytes());
    assert_eq!(term.row(0).unwrap().text(), long);
}

#[test]
fn cells_know_how_many_are_left() {
    both("漢\u{301}b", |row| {
        let mut cells = row.cells();
        for left in (0..5).rev() {
            assert!(cells.next().is_some());
            assert_eq!(cells.len(), left);
        }
        assert!(cells.next().is_none() && cells.next().is_none());
    });
}

#[test]
fn dropped_rows_number_the_scrollback() {
    let mut term = Term::new(10, 2, 3);
    term.feed(b"a\r\nb\r\nc\r\nd\r\ne");
    // Three rows went up, and all have room.
    assert_eq!(
        (term.grid().dropped_rows(), term.grid().history_len()),
        (0, 3)
    );
    term.feed(b"\r\nf\r\ng");
    assert_eq!(
        (term.grid().dropped_rows(), term.grid().history_len()),
        (2, 3)
    );
    assert_eq!(term.row(-3).unwrap().text(), "c");
    term.set_scrollback(1);
    assert_eq!(
        (term.grid().dropped_rows(), term.grid().history_len()),
        (4, 1)
    );
    assert_eq!(term.row(-1).unwrap().text(), "e");
    term.feed(b"\x1b[3J");
    assert_eq!(
        (term.grid().dropped_rows(), term.grid().history_len()),
        (5, 0)
    );
    // The count goes on after a full reset.
    term.feed(b"\r\nh\x1bc");
    assert_eq!(
        (term.grid().dropped_rows(), term.grid().history_len()),
        (6, 0)
    );
    term.feed(b"1\r\n2\r\n3");
    assert_eq!(term.grid().history_len(), 1);
}
