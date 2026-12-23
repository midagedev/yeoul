//! Pictures: kitty's protocol, sixel and iTerm2's files.

use yeoul::{Event, ImageFormat, Placement, Term};

const LIMIT: usize = 1 << 20;

fn term(cols: usize, rows: usize, scrollback: usize) -> Term {
    let mut term = Term::new(cols, rows, scrollback);
    term.set_image_limit(LIMIT);
    term.set_cell_size(10, 20);
    term
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for group in bytes.chunks(3) {
        let bits = group
            .iter()
            .fold(0u32, |bits, &byte| bits << 8 | u32::from(byte))
            << (8 * (3 - group.len()));
        for at in 0..4 {
            if at <= group.len() {
                out.push(DIGITS[(bits >> (18 - 6 * at)) as usize & 63].into());
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A command with a picture of `width` by `height` pixels.
fn picture(control: &str, width: usize, height: usize) -> String {
    let data = base64(&vec![7; width * height * 3]);
    format!("\x1b_Gf=24,s={width},v={height},{control};{data}\x1b\\")
}

/// A file with nothing but the header of a PNG.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut file = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    file.extend(width.to_be_bytes());
    file.extend(height.to_be_bytes());
    file.extend(b"\x08\x06\0\0\0");
    file
}

fn all(term: &Term) -> Vec<Placement> {
    let history = term.grid().history_len() as isize;
    term.pictures(-history..term.rows() as isize)
}

/// Line, column, rows and columns of each.
fn places(term: &Term) -> Vec<(isize, usize, usize, usize)> {
    let place = |it: &Placement| (it.line, it.col, it.rows, it.cols);
    all(term).iter().map(place).collect()
}

fn at(term: &Term) -> (usize, usize) {
    (term.cursor().row, term.cursor().col)
}

fn replies(events: Vec<Event>) -> Vec<String> {
    let reply = |event| match event {
        Event::Reply(text) => Some(text.replace('\x1b', "^")),
        _ => None,
    };
    events.into_iter().filter_map(reply).collect()
}

fn answers(term: &mut Term, input: &str) -> Vec<String> {
    replies(term.feed(input.as_bytes()))
}

#[test]
fn nothing_without_the_hosts_word() {
    let mut term = Term::new(20, 5, 10);
    let input = picture("a=T,i=1", 10, 20) + "\x1bPq~\x1b\\\x1b]1337;File=inline=1:AAAA\x07x\x1b[c";
    assert_eq!(answers(&mut term, &input), ["^[?62;22c"]);
    assert_eq!(term.text().trim_end(), "x");
    assert!(all(&term).is_empty());
    assert_eq!(
        answers(&mut term, "\x1b[14t\x1b[16t\x1b[?1;1;0S\x1b[?80$p"),
        ["^[?80;0$y"]
    );
}

#[test]
fn questions() {
    let mut term = term(20, 5, 10);
    assert_eq!(
        answers(
            &mut term,
            "\x1b[c\x1b[14t\x1b[16t\x1b[?1;1;0S\x1b[?2;1;0S\x1b[?80$p"
        ),
        [
            "^[?62;4;22c",
            "^[4;100;200t",
            "^[6;20;10t",
            "^[?1;0;1024S",
            "^[?2;0;10000;10000S",
            "^[?80;2$y"
        ]
    );
    let ask = |control: &str| format!("\x1b_Ga=q,{control}\x1b\\");
    assert_eq!(
        answers(&mut term, &ask("i=31,s=1,v=1,f=24;AAAA")),
        ["^_Gi=31;OK^\\"]
    );
    assert!(all(&term).is_empty() && term.image_bytes() == 0);
    for (control, code) in [
        ("i=1,s=1,v=1,f=24,t=f;L2V0Yy9wYXNzd2Q=", "EINVAL"),
        ("i=1,s=1,v=1,f=24,t=s;AAAA", "EINVAL"),
        ("i=1,s=2,v=1,f=24;AAAA", "ENODATA"),
        ("i=1,s=1,v=1,f=24;A*AA", "EINVAL"),
        ("i=1,s=0,v=1;AAAA", "EINVAL"),
        ("i=1,s=4294967295,v=4294967295;AAAA", "EINVAL"),
        ("i=1,s=9999,v=9999;AAAA", "EFBIG"),
        ("i=1,s=1,v=1,f=24,o=z;AAAA", "EINVAL"),
        ("i=1,f=100;AAAA", "EBADPNG"),
        ("i=1,s=1,v=1,f=7;AAAA", "EINVAL"),
    ] {
        let answer = answers(&mut term, &ask(control)).concat();
        assert!(answer.contains(code), "{control}: {answer}");
        assert!(answers(&mut term, &ask(&format!("q=2,{control}"))).is_empty());
        assert_eq!(answers(&mut term, &ask(&format!("q=1,{control}"))).len(), 1);
    }
    // Without a number there is nobody to answer to.
    assert!(answers(&mut term, "\x1b_Ga=q,s=1,v=1,f=24;AAAA\x1b\\").is_empty());
    assert!(answers(&mut term, "\x1b_Ga=q,i=1,q=1,s=1,v=1,f=24;AAAA\x1b\\").is_empty());
}

#[test]
fn sent_and_shown() {
    let mut term = term(20, 6, 10);
    assert_eq!(
        answers(&mut term, &format!("ab{}", picture("a=T,i=5", 25, 30))),
        ["^_Gi=5;OK^\\"]
    );
    assert_eq!(places(&term), [(0, 2, 2, 3)]);
    let shown = &all(&term)[0];
    assert_eq!((shown.width, shown.height), (2.5, 1.5));
    assert_eq!(shown.image.format, ImageFormat::Rgb);
    assert_eq!(shown.image.data, [7; 25 * 30 * 3]);
    assert_eq!(at(&term), (1, 5));
    // Again by its number, scaled, and with the cursor where it was.
    assert_eq!(
        answers(&mut term, "\x1b[H\x1b_Ga=p,i=5,p=3,c=10,r=4,C=1\x1b\\"),
        ["^_Gi=5,p=3;OK^\\"]
    );
    assert_eq!(places(&term), [(0, 2, 2, 3), (0, 0, 4, 10)]);
    assert_eq!(at(&term), (0, 0));
    // The same place moves. With only the columns, the shape stays.
    term.feed(b"\x1b[2H\x1b_Ga=p,i=5,p=3,c=5,q=2\x1b\\");
    assert_eq!(places(&term), [(0, 2, 2, 3), (1, 0, 3, 5)]);
    assert_eq!(
        answers(&mut term, "\x1b_Ga=p,i=6\x1b\\"),
        ["^_Gi=6;ENOENT:no such image^\\"]
    );
    // Another picture with the number takes the place of the first.
    term.feed(picture("a=t,i=5,q=2", 1, 1).as_bytes());
    assert!(all(&term).is_empty());
    assert_eq!(term.image_bytes(), 3);
}

#[test]
fn a_part_of_a_picture() {
    let mut term = term(20, 6, 10);
    term.feed(picture("a=T,i=1,x=5,y=2,w=10,h=100,X=5,Y=3", 40, 40).as_bytes());
    let shown = &all(&term)[0];
    let source = shown.source;
    assert_eq!(
        (source.x, source.y, source.width, source.height),
        (5, 2, 10, 38)
    );
    assert_eq!((shown.x, shown.y), (0.5, 0.15));
    assert_eq!((shown.rows, shown.cols), (3, 2));
    assert_eq!(
        answers(&mut term, "\x1b_Ga=p,i=1,x=40\x1b\\"),
        ["^_Gi=1;EINVAL:nothing of the image is in that rectangle^\\"]
    );
}

#[test]
fn a_number_of_the_programs() {
    let mut term = term(20, 6, 10);
    let id = |answers: Vec<String>| {
        let answer = answers.concat();
        let rest = answer.strip_prefix("^_Gi=").unwrap();
        rest.split(',').next().unwrap().parse::<u32>().unwrap()
    };
    let first = id(answers(&mut term, &picture("a=t,I=9", 10, 20)));
    let second = id(answers(&mut term, &picture("a=t,I=9", 20, 20)));
    assert_ne!(first, second);
    let answer = answers(&mut term, "\x1b_Ga=p,I=9\x1b\\");
    assert_eq!(answer, [format!("^_Gi={second},I=9;OK^\\")]);
    assert_eq!(places(&term), [(0, 0, 1, 2)]);
    term.feed(b"\x1b_Ga=d,d=N,I=9\x1b\\");
    assert_eq!(term.grid().images().len(), 1);
}

#[test]
fn in_parts() {
    let mut term = term(20, 6, 10);
    let data = base64(&[9; 10 * 20 * 4]);
    let (a, rest) = data.split_at(400);
    let (b, c) = rest.split_at(400);
    let mut input = format!("\x1b_Ga=T,i=2,s=10,v=20,m=1;{a}\x1b\\");
    input += &format!("x\x1b_Gm=1;{b}\x1b\\\x1b_Gm=0;{c}\x1b\\");
    assert_eq!(answers(&mut term, &input), ["^_Gi=2;OK^\\"]);
    assert_eq!(all(&term)[0].image.data, [9; 800]);
    // One that was left off doesn't get into the next.
    term.feed(format!("\x1b_Ga=T,i=3,s=10,v=20,m=1;{a}\x1b\\").as_bytes());
    assert_eq!(
        answers(&mut term, &picture("a=T,i=4", 1, 1)),
        ["^_Gi=4;OK^\\"]
    );
    assert_eq!(term.image_bytes(), 803);
}

#[test]
fn it_scrolls_with_the_text_and_goes_with_it() {
    let mut term = term(20, 4, 3);
    // Two rows, and one more to scroll for as the cursor goes behind it in the last one.
    term.feed(format!("1\r\n2\r\n3\r\n4{}", picture("a=T,q=2", 10, 40)).as_bytes());
    assert_eq!(places(&term), [(2, 1, 2, 1)]);
    assert_eq!(term.row(2).unwrap().text(), "4");
    assert_eq!(at(&term), (3, 2));
    term.feed(b"\r\n\n\n");
    assert_eq!(places(&term), [(-1, 1, 2, 1)]);
    // Only the rows that are asked for.
    assert!(term.pictures(1..4).is_empty());
    assert_eq!(term.pictures(-1..0).len(), 1);
    term.feed(b"\n\n");
    assert_eq!(places(&term), [(-3, 1, 2, 1)]);
    term.feed(b"\n");
    assert_eq!(
        term.pictures(-4..4).len(),
        1,
        "its second row is still there"
    );
    term.feed(b"\n");
    assert!(term.pictures(-9..4).is_empty());
    assert_eq!(term.image_bytes(), 0);
}

#[test]
fn one_that_is_higher_than_the_screen() {
    let mut term = term(20, 4, 100);
    term.feed(picture("a=T,q=2,i=1", 10, 200).as_bytes());
    assert_eq!(places(&term), [(-6, 0, 10, 1)]);
    assert_eq!(at(&term), (3, 1));
    // Without scrollback only the end is left.
    term.feed(b"\x1b[?1049h\x1b[H");
    term.feed(picture("a=T,q=2,i=1", 10, 200).as_bytes());
    assert_eq!(places(&term), [(0, 0, 4, 1)]);
    assert_eq!(all(&term)[0].y, -6.0);
    term.feed(b"\x1b[?1049l");
    assert_eq!(places(&term), [(-6, 0, 10, 1)]);
    // The screen that is entered is empty.
    term.feed(b"\x1b[?1049h");
    assert!(places(&term).is_empty());
}

#[test]
fn in_a_scroll_region() {
    let mut term = term(20, 6, 100);
    term.feed(picture("a=T,q=2,C=1,i=1", 10, 40).as_bytes());
    term.feed(b"\x1b[4H");
    term.feed(picture("a=T,q=2,C=1,i=2", 10, 40).as_bytes());
    // The rows 3 to 6 move, and the first picture is above them.
    term.feed(b"\x1b[3;6r\x1b[6H\n");
    assert_eq!(places(&term), [(0, 0, 2, 1), (2, 0, 2, 1)]);
    term.feed(b"\n");
    assert_eq!(places(&term), [(0, 0, 2, 1), (2, 0, 1, 1)]);
    assert_eq!(all(&term)[1].y, -1.0);
    term.feed(b"\x1b[2T");
    assert_eq!(places(&term), [(0, 0, 2, 1), (4, 0, 1, 1)]);
    term.feed(b"\x1b[2T");
    assert_eq!(places(&term), [(0, 0, 2, 1)]);
    // Rows go to the scrollback from a region at the top, and what is below it stays.
    let mut term = self::term(20, 6, 100);
    term.feed(b"\x1b[5H");
    term.feed(picture("a=T,q=2,C=1,i=2", 10, 40).as_bytes());
    term.feed(b"\x1b[1;4r\x1b[4H\n\n");
    assert_eq!(term.grid().history_len(), 2);
    assert_eq!(places(&term), [(4, 0, 2, 1)]);
}

#[test]
fn deleting() {
    let set = || {
        let mut term = term(20, 6, 10);
        term.feed(picture("a=T,q=2,C=1,i=1,p=1", 20, 40).as_bytes());
        term.feed(b"\x1b[3;5H\x1b_Ga=p,q=2,C=1,i=1,p=2,z=7\x1b\\");
        term.feed(picture("a=T,q=2,C=1,i=2", 10, 20).as_bytes());
        assert_eq!(term.pictures(0..6).len(), 3);
        term
    };
    // What is asked, how many places are left, and how many pictures.
    for (what, left, stored) in [
        ("", 0, 2),
        ("d=a", 0, 2),
        ("d=A", 0, 0),
        ("d=i,i=1", 1, 2),
        ("d=I,i=1", 1, 1),
        ("d=i,i=1,p=2", 2, 2),
        ("d=I,i=1,p=2", 2, 2),
        ("d=c", 1, 2),
        ("d=C", 1, 1),
        ("d=p,x=1,y=1", 2, 2),
        ("d=p,x=1,y=3", 3, 2),
        ("d=q,x=5,y=3,z=7", 2, 2),
        ("d=x,x=5", 1, 2),
        ("d=y,y=3", 1, 2),
        ("d=z,z=7", 2, 2),
        ("d=r,x=1,y=2", 0, 2),
        ("d=R,x=2,y=4294967295", 2, 1),
        ("d=i", 3, 2),
        ("d=f,i=1", 3, 2),
    ] {
        let mut term = set();
        term.feed(format!("\x1b_Ga=d,{what}\x1b\\").as_bytes());
        let now = (term.pictures(0..6).len(), term.grid().images().len());
        assert_eq!(now, (left, stored), "{what}");
    }
}

#[test]
fn erasing_the_screen() {
    let mut term = term(20, 4, 10);
    term.feed(format!("a{}", picture("a=T,q=2,C=1,i=1", 10, 40)).as_bytes());
    // The rest of the line and of the screen is text, and kitty's pictures aren't.
    term.feed(b"\x1b[H\x1b[K\x1b[J");
    assert_eq!(places(&term), [(0, 1, 2, 1)]);
    // It goes to the scrollback like the text next to it.
    term.feed(b"\x1b[2J");
    assert_eq!(places(&term), [(-2, 1, 2, 1)]);
    term.feed(b"\x1b[3J");
    assert!(places(&term).is_empty() && term.image_bytes() == 0);
    term.feed(b"\x1b[?1049h");
    term.feed(picture("a=T,q=2,C=1,i=1", 10, 40).as_bytes());
    term.feed(b"\x1b[2J");
    assert!(places(&term).is_empty() && term.image_bytes() == 0);
    term.feed(picture("a=T,q=2,C=1,i=1", 10, 40).as_bytes());
    term.feed(b"\x1bc");
    assert_eq!(term.image_bytes(), 0);
    assert_eq!(
        answers(&mut term, "\x1b[c\x1b[16t"),
        ["^[?62;4;22c", "^[6;20;10t"]
    );
}

#[test]
fn another_size() {
    let mut term = term(10, 4, 100);
    // The picture is after a line that takes two rows at 10 columns, one at 20 and three at 6.
    let input = format!(
        "{}\r\nab{}\r\nend",
        "x".repeat(15),
        picture("a=T,q=2", 10, 20)
    );
    term.feed(input.as_bytes());
    assert_eq!(places(&term), [(2, 2, 1, 1)]);
    let same_text = |term: &Term| {
        let line = places(term)[0].0;
        assert_eq!(term.row(line).unwrap().text(), "ab");
    };
    for (cols, rows) in [(20, 4), (6, 4), (6, 2), (6, 9), (10, 4), (2, 1), (30, 9)] {
        term.resize(cols, rows);
        same_text(&term);
    }
}

#[test]
fn made_of_characters() {
    let mut term = term(20, 4, 10);
    term.feed(picture("a=T,q=2,i=66,U=1,c=4,r=2", 40, 20).as_bytes());
    assert!(all(&term).is_empty());
    assert_eq!(at(&term), (0, 0));
    let row = |mark: char| format!("\u{10eeee}{mark}\u{10eeee}\u{10eeee}{mark}\u{30e}\u{10eeee}");
    let text = format!(
        "a\x1b[38;5;66m{}\x1b[39m\r\n \x1b[38;2;0;0;66m{}\x1b[m",
        row('\u{305}'),
        row('\u{30d}')
    );
    term.feed(text.as_bytes());
    assert_eq!(places(&term), [(0, 1, 1, 4), (1, 1, 1, 4)]);
    let shown = all(&term);
    assert_eq!((shown[0].x, shown[0].y), (0.0, 0.5));
    assert_eq!(
        (shown[1].width, shown[1].height, shown[1].y),
        (4.0, 1.0, -0.5)
    );
    // They are text.
    term.feed(b"\x1b[H\x1b[K");
    assert_eq!(places(&term), [(1, 1, 1, 4)]);
    term.feed(b"\x1b_Ga=d,d=I,i=66\x1b\\");
    assert!(places(&term).is_empty() && term.image_bytes() == 0);
}

#[test]
fn sixels() {
    let mut term = term(20, 5, 10);
    term.feed(b"ab\x1bP0;1;0q\"1;1;25;30#1;2;100;0;0!25~-!25~-!25~-!25~-!25~\x1b\\");
    assert_eq!(places(&term), [(0, 2, 2, 3)]);
    assert_eq!(at(&term), (1, 2));
    assert_eq!(all(&term)[0].image.data[..4], [255, 0, 0, 255]);
    // What is written takes the place of a part.
    term.feed(b"\x1b[1;4Hx");
    assert_eq!(places(&term), [(0, 2, 1, 1), (0, 4, 1, 1), (1, 2, 1, 3)]);
    let pieces = all(&term);
    assert_eq!((pieces[1].x, pieces[2].y), (-2.0, -1.0));
    term.feed(b"\x1b[2H\x1b[K");
    assert_eq!(places(&term), [(0, 2, 1, 1), (0, 4, 1, 1)]);
    // Another picture there does too.
    term.feed(b"\x1b[H\x1bPq!50~\x1b\\");
    assert_eq!(places(&term), [(0, 0, 1, 5)]);
    term.feed(b"\x1b[H\x1b[J");
    assert!(places(&term).is_empty() && term.image_bytes() == 0);
    // At the bottom the screen scrolls for it.
    term.feed(b"\x1b[5H\x1bPq~-~-~-~-~\x1b\\");
    assert_eq!((places(&term), at(&term)), (vec![(3, 0, 2, 1)], (4, 0)));
    // Not in display mode.
    term.feed(b"\x1b[2J\x1b[?80h\x1b[5;5H\x1bPq~-~-~-~-~\x1b\\");
    assert_eq!((term.pictures(0..5).len(), at(&term)), (1, (4, 4)));
    assert_eq!(term.pictures(0..5)[0].line, 0);
}

/// Also in the rows that it moves into the scrollback to have room.
#[test]
fn a_new_one_takes_the_cells_of_the_old() {
    // One column and two rows, and three of each from the second of those rows on.
    let (old, new) = (
        "\x1bPq\"1;1;1;40!1~-----!1~\x1b\\",
        "\x1bPq!30~---------!30~\x1b\\",
    );
    for rows in [9, 3, 2] {
        let mut term = term(10, rows, 10);
        term.feed(old.as_bytes());
        assert_eq!(places(&term), [(0, 0, 2, 1)]);
        assert_eq!(at(&term), (1, 0));
        term.feed(new.as_bytes());
        let up = 4isize.saturating_sub(rows as isize).max(0);
        assert_eq!(places(&term), [(-up, 0, 1, 1), (1 - up, 0, 3, 3)], "{rows}");
    }
}

/// What is left of a picture below the screen moves with the rest of it.
#[test]
fn pieces_below_the_screen_scroll_too() {
    let mut term = term(3, 3, 0);
    // Three columns and four rows, from the second row on.
    let data = base64(b"GIF89a\x1e\0\x50\0");
    let file = format!("\x1b[2H\x1b]1337;File=inline=1;doNotMoveCursor=1:{data}\x07\x1b[3Habc");
    term.feed(file.as_bytes());
    assert_eq!(places(&term), [(1, 0, 1, 3)]);
    let pieces = |term: &Term| -> Vec<_> {
        let all = term.grid().placements();
        all.iter().map(|it| (it.line, it.rows, it.y)).collect()
    };
    assert_eq!(pieces(&term), [(1, 1, 0.0), (3, 2, -2.0)]);
    let mut down = term.clone();
    term.feed(b"\x1b[S");
    assert_eq!(pieces(&term), [(0, 1, 0.0), (2, 2, -2.0)]);
    // As with the text there, what leaves the screen is gone.
    down.feed(b"\x1b[T");
    assert_eq!(pieces(&down), [(2, 1, 0.0)]);
}

#[test]
fn files() {
    let mut term = term(20, 6, 10);
    let file = |arguments: &str, width, height| {
        let data = base64(&png(width, height));
        format!("\x1b]1337;File={arguments}:{data}\x07")
    };
    term.feed(file("name=YQ==;inline=1", 35, 30).as_bytes());
    assert_eq!(places(&term), [(0, 0, 2, 4)]);
    assert_eq!(at(&term), (1, 4));
    let mut size = |arguments: &str, width, height| {
        term.feed(b"\x1b[H\x1b[2J\x1b[3J");
        term.feed(file(arguments, width, height).as_bytes());
        places(&term)
            .first()
            .map(|&(_, _, rows, cols)| (rows, cols))
    };
    assert_eq!(size("inline=1;width=10", 40, 40), Some((5, 10)));
    assert_eq!(size("inline=1;width=50%;height=1", 40, 40), Some((1, 2)));
    assert_eq!(
        size("inline=1;width=10;height=1;preserveAspectRatio=0", 40, 40),
        Some((1, 10))
    );
    assert_eq!(size("inline=1;height=40px", 40, 40), Some((2, 4)));
    assert_eq!(
        size("inline=1", 400, 40),
        Some((1, 20)),
        "as wide as the screen"
    );
    assert_eq!(size("inline=0", 40, 40), None, "it is to be saved");
    assert_eq!(size("", 40, 40), None);
    assert_eq!(size("inline=1", 40, 0), None);
    term.feed(b"\x1b[H\x1b[2J\x1b[3J");
    let data = base64(&png(10, 20));
    let (a, b) = data.split_at(20);
    let parts = [
        "MultipartFile=inline=1",
        &format!("FilePart={a}"),
        &format!("FilePart={b}"),
        "FileEnd",
        "FileEnd",
    ];
    for part in parts {
        term.feed(format!("\x1b]1337;{part}\x07").as_bytes());
    }
    assert_eq!(places(&term), [(0, 0, 1, 1)]);
}

#[test]
fn the_oldest_goes_when_there_is_too_much() {
    let mut term = term(20, 6, 10);
    // Each takes a third of the limit.
    for id in 1..=5 {
        let input = picture(&format!("a=T,q=2,C=1,i={id}"), 300, 388);
        term.feed(input.as_bytes());
        assert!(term.image_bytes() <= LIMIT);
    }
    let ids: Vec<u32> = term.grid().images().iter().map(|it| it.0).collect();
    assert_eq!(ids, [3, 4, 5]);
    // One that nothing shows goes first.
    term.feed(b"\x1b_Ga=d,d=i,i=4\x1b\\");
    term.feed(picture("a=T,q=2,C=1,i=6", 300, 388).as_bytes());
    let ids: Vec<u32> = term.grid().images().iter().map(|it| it.0).collect();
    assert_eq!(ids, [3, 5, 6]);
    // Those of the screen that isn't shown count too.
    term.feed(b"\x1b[?1049h");
    term.feed(picture("a=T,q=2,C=1,i=7", 300, 388).as_bytes());
    assert_eq!(term.main_grid().images().len(), 2);
    term.set_image_limit(0);
    assert_eq!(term.image_bytes(), 0);
}

#[test]
fn what_never_ends() {
    let mut term = term(20, 6, 10);
    // Parts without a last one. The answer comes with it, and there is no picture.
    let part = format!("\x1b_Gm=1;{}\x1b\\", "A".repeat(4096));
    term.feed(b"\x1b_Ga=T,i=1,s=500,v=500,m=1;\x1b\\");
    for _ in 0..1000 {
        assert!(term.feed(part.as_bytes()).is_empty());
    }
    let end = answers(&mut term, "\x1b_Gm=0;AAAA\x1b\\");
    assert_eq!(end, ["^_Gi=1;EFBIG:too much data^\\"]);
    // Very many pictures, places, and pieces of places.
    for id in 1..3000 {
        term.feed(picture(&format!("a=T,q=2,C=1,i={id}"), 1, 1).as_bytes());
        term.feed(b"\x1b_Ga=p,q=2,C=1,i=1000\x1b\\\x1bPq!200~-!200~\x1b\\\x1b[1;4Hx\x1b[1;8Hx");
    }
    assert!(term.grid().images().len() <= 1024);
    assert!(term.grid().placements().len() <= 1024);
    // Of any size.
    term.feed(b"\x1b_Ga=p,i=2999,c=4294967295,r=4294967295,z=-99999999999\x1b\\");
    term.feed(b"\x1b_Ga=p,i=2999,c=1,X=4294967295,Y=4294967295,C=1\x1b\\");
    for place in term.grid().placements() {
        assert!(place.rows <= 1000 && place.cols <= 1000 && place.width.is_finite());
    }
}

/// Numbers that only depend on the last one.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = (self.0.wrapping_mul(6_364_136_223_846_793_005))
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }
}

/// Anything, in any order, cut anywhere: no panic, all limits kept, and always the same.
#[test]
fn anything() {
    let file = base64(&png(33, 47));
    for seed in 0..400 {
        let mut random = Random(seed);
        let (cols, rows) = (2 + random.below(12), 1 + random.below(6));
        let scrollback = random.below(3) * 4;
        let mut whole = term(cols, rows, scrollback);
        let mut cut = whole.clone();
        for _ in 0..60 {
            let mut n = |end| random.below(end);
            let input = match n(24) {
                0 | 1 => picture(&format!("a=T,i={},C={}", n(4), n(2)), 1 + n(60), 1 + n(150)),
                2 => picture(
                    &format!("a=T,B=1,i={},c={}", n(4), n(9)),
                    1 + n(60),
                    1 + n(90),
                ),
                3 => format!(
                    "\x1b_Ga=p,i={},p={},c={},r={},Y={}\x1b\\",
                    n(4),
                    n(3),
                    n(5),
                    n(9),
                    n(30)
                ),
                4 => format!(
                    "\x1b_Ga=d,d={},i={},x={},y={},z={}\x1b\\",
                    char::from(b"aAiIcCpPxXyYzZrRnNqQ"[n(20)]),
                    n(4),
                    n(9),
                    n(9),
                    n(2)
                ),
                5 | 6 => format!("\x1bPq!{}~-!{}~-@$#1A\x1b\\", n(90), n(200)),
                7 => format!("\x1b]1337;File=inline=1;width={}:{file}\x07", n(9)),
                8 => "\r\n".repeat(n(12)),
                9 | 10 => "word 한글 ".repeat(n(4)),
                11 => format!("\x1b[{};{}H", n(8), n(14)),
                12 => format!("\x1b[{}{}", n(4), char::from(b"JKLMSTPX@"[n(9)])),
                13 => format!("\x1b[{};{}r", n(5), n(8)),
                14 => format!(
                    "\x1b[?{}{}",
                    [1049, 47, 6, 80, 7, 69][n(6)],
                    ["h", "l"][n(2)]
                ),
                15 => format!("\x1b[{};{}s", n(5), n(14)),
                16 => format!("\x1b[{};{};{};{}$z", n(5), n(5), n(8), n(14)),
                17 => format!("\x1b[1;1;{};{};1;{};{}$v", n(5), n(9), n(5), n(9)),
                18 => "\x1bM".repeat(n(4)),
                19 => {
                    picture("a=T,U=1,i=1,c=3,r=2", 30, 30)
                        + "\x1b[38;5;1m\u{10eeee}\u{10eeee}\u{10eeee}\u{30d}\x1b[m"
                }
                20 => format!("\x1b[{}'}}\x1b[{}b", n(3), n(30)),
                21 if n(9) == 0 => "\x1bc".into(),
                22 => {
                    let (cols, rows) = (2 + n(14), 1 + n(8));
                    whole.resize(cols, rows);
                    cut.resize(cols, rows);
                    continue;
                }
                _ => "a".into(),
            };
            let events = whole.feed(input.as_bytes());
            let mut others = Vec::new();
            let mut rest = input.as_bytes();
            while !rest.is_empty() {
                let (part, more) = rest.split_at((1 + random.below(40)).min(rest.len()));
                others.extend(cut.feed(part));
                rest = more;
            }
            assert_eq!(events, others, "seed {seed}: {input:?}");
            assert_eq!(whole.grid().placements(), cut.grid().placements());
            let oldest = -(whole.grid().history_len() as isize);
            for place in whole.grid().placements() {
                assert!(place.rows > 0 && place.cols > 0);
                assert!(
                    place.is_virtual || place.line + place.rows as isize > oldest,
                    "seed {seed}: {input:?} {place:?} {oldest}"
                );
                assert!(place.is_virtual || place.line < 1000);
            }
            for place in all(&whole) {
                assert!(place.col + place.cols <= whole.cols(), "seed {seed}");
            }
            assert!(whole.image_bytes() <= LIMIT);
        }
    }
}
