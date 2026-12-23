//! SGR: the sequence that sets colours and rendition.

use crate::cell::{Attrs, Color, Pen};
use crate::parser::Params;
use std::fmt::Write;

/// Applies `CSI ... m` to `pen`.
pub(crate) fn apply(pen: &mut Pen, params: &Params) {
    if params.has_groups() {
        apply_groups(pen, params);
        return;
    }
    // Nearly always so, and then each stands for itself.
    let mut rest = params.all();
    if matches!(rest, [] | [0]) {
        // Half of all sequences end what another one began.
        *pen = pen.plain();
        return;
    }
    while let [code, more @ ..] = rest {
        rest = more;
        if matches!(*code, 38 | 48 | 58) {
            let (color, more) = after_semicolons(rest);
            if let Some(color) = color {
                set_color(pen, *code, color);
            }
            rest = more;
        } else {
            simple(pen, *code);
        }
    }
}

/// The same where some of them are subparameters.
fn apply_groups(pen: &mut Pen, params: &Params) {
    let mut at = 0;
    while at < params.len() {
        let end = params.group_end(at);
        let group = params.slice(at, end);
        if group.len() > 1 {
            with_subparameters(pen, group);
            at = end;
        } else if matches!(group[0], 38 | 48 | 58) {
            let (color, next) = after_groups(params, end);
            if let Some(color) = color {
                set_color(pen, group[0], color);
            }
            at = next;
        } else {
            simple(pen, group[0]);
            at = end;
        }
    }
}

/// The parameters that set `pen`, without its hyperlink, whatever the pen was before.
pub(crate) fn describe(pen: Pen) -> String {
    const CODES: [(Attrs, &str); 13] = [
        (Attrs::BOLD, ";1"),
        (Attrs::DIM, ";2"),
        (Attrs::ITALIC, ";3"),
        (Attrs::UNDERLINE, ";4"),
        (Attrs::DOUBLE_UNDERLINE, ";4:2"),
        (Attrs::CURLY_UNDERLINE, ";4:3"),
        (Attrs::DOTTED_UNDERLINE, ";4:4"),
        (Attrs::DASHED_UNDERLINE, ";4:5"),
        (Attrs::BLINK, ";5"),
        (Attrs::INVERSE, ";7"),
        (Attrs::HIDDEN, ";8"),
        (Attrs::STRIKETHROUGH, ";9"),
        (Attrs::OVERLINE, ";53"),
    ];
    let mut text = String::from("0");
    for (flag, code) in CODES {
        if pen.attrs.contains(flag) {
            text.push_str(code);
        }
    }
    for (color, first) in [(pen.fg, 30u8), (pen.bg, 40), (pen.underline, 50)] {
        let first = u32::from(first);
        let _ = match color {
            Color::Default => Ok(()),
            Color::Indexed(index @ 0..8) if first < 50 => {
                write!(text, ";{}", first + u32::from(index))
            }
            Color::Indexed(index @ 8..16) if first < 50 => {
                write!(text, ";{}", first + 60 + u32::from(index - 8))
            }
            Color::Indexed(index) => write!(text, ";{}:5:{index}", first + 8),
            Color::Rgb(red, green, blue) => {
                write!(text, ";{}:2::{red}:{green}:{blue}", first + 8)
            }
        };
    }
    text
}

/// DECCARA. Without a code that it knows, 0 counts.
pub(crate) fn change(attrs: &mut Attrs, codes: &[u16]) {
    let mut known = false;
    for &code in codes {
        known |= matches!(code, 0 | 1 | 4 | 5 | 7 | 22 | 24 | 25 | 27);
        match code {
            0 => clear(attrs),
            1 => attrs.insert(Attrs::BOLD),
            4 => {
                attrs.remove(Attrs::ANY_UNDERLINE);
                attrs.insert(Attrs::UNDERLINE);
            }
            5 => attrs.insert(Attrs::BLINK),
            7 => attrs.insert(Attrs::INVERSE),
            22 => attrs.remove(Attrs::BOLD | Attrs::DIM),
            24 => attrs.remove(Attrs::ANY_UNDERLINE),
            25 => attrs.remove(Attrs::BLINK),
            27 => attrs.remove(Attrs::INVERSE),
            _ => {}
        }
    }
    if !known {
        clear(attrs);
    }
}

fn clear(attrs: &mut Attrs) {
    // "Normal intensity" is neither.
    attrs.remove(Attrs::BOLD | Attrs::DIM | Attrs::ANY_UNDERLINE | Attrs::BLINK | Attrs::INVERSE);
}

/// DECRARA. Without a code that it knows, 0 counts, which is all of them.
pub(crate) fn reverse(attrs: &mut Attrs, codes: &[u16]) {
    let mut known = false;
    for &code in codes {
        known |= matches!(code, 0 | 1 | 4 | 5 | 7);
        turn(attrs, code);
    }
    if !known {
        turn(attrs, 0);
    }
}

fn turn(attrs: &mut Attrs, code: u16) {
    for (number, flag) in [(1, Attrs::BOLD), (5, Attrs::BLINK), (7, Attrs::INVERSE)] {
        if code == number || code == 0 {
            if attrs.contains(flag) {
                attrs.remove(flag);
            } else {
                attrs.insert(flag);
            }
        }
    }
    if code == 4 || code == 0 {
        if attrs.bits() & Attrs::ANY_UNDERLINE.bits() == 0 {
            attrs.insert(Attrs::UNDERLINE);
        } else {
            attrs.remove(Attrs::ANY_UNDERLINE);
        }
    }
}

fn set_color(pen: &mut Pen, target: u16, color: Color) {
    match target {
        38 => pen.fg = color,
        48 => pen.bg = color,
        _ => pen.underline = color,
    }
}

fn set_underline(pen: &mut Pen, style: Attrs) {
    pen.attrs.remove(Attrs::ANY_UNDERLINE);
    pen.attrs.insert(style);
}

/// One of the first 16, which have codes of their own.
fn palette(index: u16) -> Color {
    Color::Indexed(index as u8)
}

fn indexed(index: u16) -> Option<Color> {
    u8::try_from(index).ok().map(Color::Indexed)
}

fn rgb(red: u16, green: u16, blue: u16) -> Option<Color> {
    match (u8::try_from(red), u8::try_from(green), u8::try_from(blue)) {
        (Ok(red), Ok(green), Ok(blue)) => Some(Color::Rgb(red, green, blue)),
        _ => None,
    }
}

/// The colour after `38;`, `48;` or `58;`, and the codes that follow it.
fn after_semicolons(codes: &[u16]) -> (Option<Color>, &[u16]) {
    match codes {
        [5, index, rest @ ..] => (indexed(*index), rest),
        [2, red, green, blue, rest @ ..] => (rgb(*red, *green, *blue), rest),
        // How many another colour space has is unknown.
        [2 | 5, ..] | [] => (None, &[]),
        [_, rest @ ..] => (None, rest),
    }
}

/// The same where some parameters are subparameters, from those at `start` on, and where the next code is.
fn after_groups(params: &Params, start: usize) -> (Option<Color>, usize) {
    // How many parameters the colour space asks for, itself included. How many another one has is unknown.
    let wanted = match params.get(start) {
        5 => 2,
        2 => 4,
        _ => 1,
    };
    let mut values = [0; 4];
    let mut at = start;
    for value in &mut values[..wanted] {
        if at >= params.len() {
            return (None, at);
        }
        *value = params.get(at);
        at = params.group_end(at);
    }
    let color = match values {
        [5, index, ..] => indexed(index),
        [2, red, green, blue] => rgb(red, green, blue),
        _ => None,
    };
    (color, at)
}

/// One parameter with subparameters after colons, such as `4:3` or `38:2::1:2:3`.
fn with_subparameters(pen: &mut Pen, group: &[u16]) {
    match group {
        [4, style] => match style {
            0 => set_underline(pen, Attrs::empty()),
            2 => set_underline(pen, Attrs::DOUBLE_UNDERLINE),
            3 => set_underline(pen, Attrs::CURLY_UNDERLINE),
            4 => set_underline(pen, Attrs::DOTTED_UNDERLINE),
            5 => set_underline(pen, Attrs::DASHED_UNDERLINE),
            // Also a style that this library doesn't know.
            _ => set_underline(pen, Attrs::UNDERLINE),
        },
        [4, ..] => set_underline(pen, Attrs::UNDERLINE),
        [target @ (38 | 48 | 58), kind, rest @ ..] => {
            let color = match (*kind, rest) {
                (5, [index, ..]) => indexed(*index),
                // ISO 8613-6 has a colour space before the components. Without it there are only three.
                (2, [red, green, blue]) => rgb(*red, *green, *blue),
                (2, [_, red, green, blue, ..]) => rgb(*red, *green, *blue),
                _ => None,
            };
            if let Some(color) = color {
                set_color(pen, *target, color);
            }
        }
        _ => {}
    }
}

fn simple(pen: &mut Pen, code: u16) {
    // Rattle compares with one number after the other, and with the ranges last. These are the most common.
    if code >= 30 {
        match code {
            30..=37 => pen.fg = palette(code - 30),
            39 => pen.fg = Color::Default,
            40..=47 => pen.bg = palette(code - 40),
            49 => pen.bg = Color::Default,
            53 => pen.attrs.insert(Attrs::OVERLINE),
            55 => pen.attrs.remove(Attrs::OVERLINE),
            59 => pen.underline = Color::Default,
            90..=97 => pen.fg = palette(code - 90 + 8),
            100..=107 => pen.bg = palette(code - 100 + 8),
            _ => {}
        }
        return;
    }
    match code {
        0 => *pen = pen.plain(),
        1 => pen.attrs.insert(Attrs::BOLD),
        2 => pen.attrs.insert(Attrs::DIM),
        3 => pen.attrs.insert(Attrs::ITALIC),
        4 => set_underline(pen, Attrs::UNDERLINE),
        5 | 6 => pen.attrs.insert(Attrs::BLINK),
        7 => pen.attrs.insert(Attrs::INVERSE),
        8 => pen.attrs.insert(Attrs::HIDDEN),
        9 => pen.attrs.insert(Attrs::STRIKETHROUGH),
        21 => set_underline(pen, Attrs::DOUBLE_UNDERLINE),
        22 => pen.attrs.remove(Attrs::BOLD | Attrs::DIM),
        23 => pen.attrs.remove(Attrs::ITALIC),
        24 => set_underline(pen, Attrs::empty()),
        25 => pen.attrs.remove(Attrs::BLINK),
        27 => pen.attrs.remove(Attrs::INVERSE),
        28 => pen.attrs.remove(Attrs::HIDDEN),
        29 => pen.attrs.remove(Attrs::STRIKETHROUGH),
        _ => {}
    }
}
