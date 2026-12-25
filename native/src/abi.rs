//! The functions of `include/yeoul.h`, which says what each does.
//!
//! What they point to belongs to the terminal and is valid until the next call with it.

use crate::boxes::{Boxes, Part};
use crate::host::{COLORS, Host, PLACE, Shown};
use crate::keys::{self, Encoded, Encoding, Key, Kind, Pointer, Settings};
use crate::lines;
use std::ffi::{CStr, c_char};

/// A terminal.
pub struct Terminal {
    host: Host,
    boxes: Boxes,
}

/// Bytes in the terminal's memory.
#[repr(C)]
pub struct Text {
    /// Where.
    pub bytes: *const u8,
    /// How many.
    pub length: usize,
}

/// See `yeoul_info` in the header.
#[repr(C)]
#[derive(Default)]
pub struct Info {
    pub cols: u32,
    pub rows: u32,
    pub history: u32,
    pub offset: u32,
    pub modes: u32,
    pub cursor_row: u32,
    pub cursor_col: u32,
    pub cursor_visible: u32,
    pub cursor_shape: u32,
    pub cursor_blinks: u32,
    pub frame_offset: u32,
    pub alternate: u32,
    pub palette_changed: u32,
    pub live_cursor_row: u32,
    pub live_cursor_col: u32,
    pub bells: u32,
    pub first_row: u64,
}

/// See `yeoul_row` in the header.
#[repr(C)]
pub struct Row {
    pub cells: *const u32,
    pub cell_count: usize,
    pub runs: *const u32,
    pub run_count: usize,
    pub clusters: *const u8,
    pub cluster_length: usize,
    pub wrapped: u32,
    pub changed: u32,
}

/// See `yeoul_word` in the header.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Range {
    pub from_line: i32,
    pub from_col: u32,
    pub to_line: i32,
    pub to_col: u32,
}

impl Range {
    fn of((from, to): lines::Range) -> Self {
        let line = |line: isize| i32::try_from(line).unwrap_or(0);
        Range {
            from_line: line(from.0),
            from_col: number(from.1),
            to_line: line(to.0),
            to_col: number(to.1),
        }
    }
}

/// The terminal behind a pointer.
///
/// # Safety
///
/// It comes from [`yeoul_new`], wasn't given to [`yeoul_free`], and no other call with it runs.
unsafe fn get<'a>(terminal: *mut Terminal) -> &'a mut Host {
    // SAFETY: the caller sees to it.
    unsafe { &mut (*terminal).host }
}

/// # Safety
///
/// `length` bytes can be read at `bytes`, or it is 0.
unsafe fn slice<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
    if length == 0 || bytes.is_null() {
        return &[];
    }
    // SAFETY: the caller sees to it.
    unsafe { std::slice::from_raw_parts(bytes, length) }
}

/// # Safety
///
/// `text` is null or ends in a zero.
unsafe fn name<'a>(text: *const c_char) -> &'a str {
    if text.is_null() {
        return "";
    }
    // SAFETY: the caller sees to it.
    unsafe { CStr::from_ptr(text) }.to_str().unwrap_or("")
}

/// # Safety
///
/// `out` is null or can be written.
unsafe fn put<T>(out: *mut T, value: T) {
    if !out.is_null() {
        // SAFETY: the caller sees to it.
        unsafe { out.write(value) }
    }
}

/// Where a list is. An empty one has an address that no memory has, such as 1. Go ends a program that has that on its stack.
fn address<T>(list: &[T]) -> *const T {
    if list.is_empty() {
        std::ptr::null()
    } else {
        list.as_ptr()
    }
}

fn text(host: &Host) -> Text {
    Text {
        bytes: address(host.text.as_bytes()),
        length: host.text.len(),
    }
}

fn number(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn describe(shown: &Shown, changed: bool) -> Row {
    Row {
        cells: address(&shown.cells),
        cell_count: shown.cells.len(),
        runs: address(&shown.runs),
        run_count: shown.runs.len() / crate::host::RUN,
        clusters: address(&shown.clusters),
        cluster_length: shown.clusters.len(),
        wrapped: shown.flags & 1,
        changed: u32::from(changed),
    }
}

/// The version of this interface.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_abi_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn yeoul_new(cols: u32, rows: u32, scrollback: u32) -> *mut Terminal {
    let mut host = Host::new(cols as usize, rows as usize, scrollback as usize);
    // Programs ask for it, and some wait for the answer.
    host.set_name(concat!("yeoul ", env!("CARGO_PKG_VERSION")));
    Box::into_raw(Box::new(Terminal {
        host,
        boxes: Boxes::default(),
    }))
}

/// # Safety
///
/// `terminal` is null or from [`yeoul_new`], and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_free(terminal: *mut Terminal) {
    if !terminal.is_null() {
        // SAFETY: `yeoul_new` made it from a box, and the caller sees to the rest.
        drop(unsafe { Box::from_raw(terminal) });
    }
}

/// # Safety
///
/// As for [`get`] and [`slice`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_feed(terminal: *mut Terminal, bytes: *const u8, length: usize) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal).feed(slice(bytes, length)) }
}

/// # Safety
///
/// As for [`get`] and [`name`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_set_name(terminal: *mut Terminal, text: *const c_char) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal).set_name(name(text)) }
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_set_cell_size(terminal: *mut Terminal, width: u32, height: u32) {
    let size = |pixels: u32| u16::try_from(pixels).unwrap_or(u16::MAX);
    // SAFETY: the caller sees to it.
    unsafe { get(terminal).set_cell_size(size(width), size(height)) }
}

/// # Safety
///
/// As for [`get`], and there are 19 numbers at `rgb`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_set_colors(terminal: *mut Terminal, rgb: *const u32) {
    if rgb.is_null() {
        return;
    }
    // SAFETY: the caller sees to it.
    let (host, rgb) = unsafe { (get(terminal), std::slice::from_raw_parts(rgb, 19)) };
    let mut colors = [(0, 0, 0); 19];
    for (color, &rgb) in colors.iter_mut().zip(rgb) {
        let [_, red, green, blue] = rgb.to_be_bytes();
        *color = (red, green, blue);
    }
    host.set_colors(&colors);
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_set_scrollback(terminal: *mut Terminal, rows: u32) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.set_scrollback(rows as usize);
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_resize(terminal: *mut Terminal, cols: u32, rows: u32) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.resize(cols as usize, rows as usize);
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_reset(terminal: *mut Terminal) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.reset();
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_scroll_to(terminal: *mut Terminal, offset: u32) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.scroll_to(offset as usize);
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_look(terminal: *mut Terminal, insist: u32) -> u32 {
    // SAFETY: the caller sees to it.
    u32::from(unsafe { get(terminal) }.look(insist != 0))
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_drawn(terminal: *mut Terminal) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.drawn();
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_info(terminal: *mut Terminal, out: *mut Info) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let (term, frame) = (host.term(), &host.frame);
    let info = Info {
        cols: number(term.cols()),
        rows: number(term.rows()),
        history: number(term.grid().history_len()),
        offset: number(host.offset()),
        modes: host.modes(),
        cursor_row: number(frame.cursor_row),
        cursor_col: number(frame.cursor_col),
        cursor_visible: u32::from(frame.cursor_visible),
        cursor_shape: frame.cursor_shape,
        cursor_blinks: u32::from(frame.cursor_blinks),
        frame_offset: number(frame.offset),
        alternate: u32::from(frame.alternate),
        palette_changed: u32::from(host.palette_changed),
        live_cursor_row: number(term.cursor().row),
        live_cursor_col: number(term.cursor().col),
        bells: host.bells,
        first_row: term.grid().dropped_rows(),
    };
    host.bells = 0;
    // SAFETY: the caller sees to it.
    unsafe { put(out, info) }
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_palette(terminal: *mut Terminal) -> *const u32 {
    // SAFETY: the caller sees to it.
    let palette: &[u32; COLORS] = &unsafe { get(terminal) }.palette;
    palette.as_ptr()
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_row(terminal: *mut Terminal, at: u32, out: *mut Row) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let Some((shown, changed)) = host.rows.get(at as usize) else {
        return 0;
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, describe(shown, *changed)) }
    1
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_read(terminal: *mut Terminal, line: i32, out: *mut Row) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    if !host.read(line as isize) {
        return 0;
    }
    // SAFETY: the caller sees to it.
    unsafe { put(out, describe(&host.probe, false)) }
    1
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_copy(
    terminal: *mut Terminal,
    from_line: i32,
    from_col: u32,
    to_line: i32,
    to_col: u32,
    block: u32,
    out: *mut Text,
) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let from = (from_line as isize, from_col as usize);
    host.copy(from, (to_line as isize, to_col as usize), block != 0);
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_link(terminal: *mut Terminal, line: i32, col: u32, out: *mut Text) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    host.link(line as isize, col as usize);
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_word(
    terminal: *mut Terminal,
    line: i32,
    col: u32,
    out: *mut Range,
) -> u32 {
    // SAFETY: the caller sees to it.
    let term = unsafe { get(terminal) }.term();
    let Some(found) = lines::word(term, (line as isize, col as usize)) else {
        return 0;
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, Range::of(found)) }
    1
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_line(terminal: *mut Terminal, line: i32, out: *mut Range) -> u32 {
    // SAFETY: the caller sees to it.
    let Some(found) = lines::line(unsafe { get(terminal) }.term(), line as isize) else {
        return 0;
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, Range::of(found)) }
    1
}

/// # Safety
///
/// As for [`get`], [`slice`] and [`put`], and `now` is null or points to a range.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_find(
    terminal: *mut Terminal,
    bytes: *const u8,
    length: usize,
    flags: u32,
    now: *const Range,
    out: *mut Range,
) -> u32 {
    // SAFETY: the caller sees to it.
    let (host, wanted, now) = unsafe { (get(terminal), slice(bytes, length), now.as_ref()) };
    let now = now.map(|now| {
        let from = (now.from_line as isize, now.from_col as usize);
        (from, (now.to_line as isize, now.to_col as usize))
    });
    let wanted = String::from_utf8_lossy(wanted);
    let (fold, back) = (flags & 1 == 0, flags & 2 != 0);
    let Some(found) = lines::find(host.term(), &wanted, fold, back, now) else {
        return 0;
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, Range::of(found)) }
    1
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_reveal(terminal: *mut Terminal, line: i32) {
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.reveal(line as isize);
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_take_title(terminal: *mut Terminal, out: *mut Text) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let Some(title) = host.title.take() else {
        return 0;
    };
    host.text = title;
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
    1
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_take_copy(terminal: *mut Terminal, out: *mut Text) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let Some(copied) = host.copied.take() else {
        return 0;
    };
    host.text = copied;
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
    1
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_take_replies(terminal: *mut Terminal, out: *mut Text) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    host.text = String::from_utf8_lossy(&host.replies).into_owned();
    host.replies.clear();
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`], [`name`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_key(
    terminal: *mut Terminal,
    key: *const c_char,
    code: *const c_char,
    modifiers: u32,
    event: u32,
    keyboard: u32,
    out: *mut Text,
) -> u32 {
    // SAFETY: the caller sees to it.
    let (host, key, code) = unsafe { (get(terminal), name(key), name(code)) };
    let kitty = (host.modes() >> 24) as u8;
    let settings = Settings::of(
        *host.term().modes(),
        kitty,
        keyboard & 1 != 0,
        keyboard & 2 != 0,
    );
    let kind = match event {
        0 => Kind::Down,
        1 => Kind::Repeat,
        _ => Kind::Up,
    };
    let event = Key {
        key,
        code,
        modifiers,
        kind,
    };
    let (answer, sent) = match keys::key(event, &settings) {
        Encoded::None => (0, String::new()),
        Encoded::Text => (1, String::new()),
        Encoded::Send(sent) => (2, sent),
    };
    host.text = sent;
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
    answer
}

/// # Safety
///
/// As for [`get`], [`slice`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_paste(
    terminal: *mut Terminal,
    bytes: *const u8,
    length: usize,
    out: *mut Text,
) {
    // SAFETY: the caller sees to it.
    let (host, pasted) = unsafe { (get(terminal), slice(bytes, length)) };
    let bracketed = host.term().modes().bracketed_paste;
    host.text = keys::paste(&String::from_utf8_lossy(pasted), bracketed);
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_mouse(
    terminal: *mut Terminal,
    event: u32,
    button: u32,
    col: u32,
    row: u32,
    modifiers: u32,
    out: *mut Text,
) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let modes = host.term().modes();
    let asked = modes.mouse_click || modes.mouse_drag || modes.mouse_motion;
    let (pointer, wanted) = match event {
        0 => (Pointer::Down, asked),
        1 => (Pointer::Up, asked),
        _ => (
            Pointer::Move,
            modes.mouse_motion || (modes.mouse_drag && button < 3),
        ),
    };
    let encoding = match (modes.mouse_sgr, modes.mouse_utf8) {
        (true, _) => Encoding::Sgr,
        (_, true) => Encoding::Utf8,
        _ => Encoding::Default,
    };
    host.text = if wanted {
        keys::mouse(pointer, button.min(67), col, row, modifiers, encoding)
    } else {
        String::new()
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_wheel(
    terminal: *mut Terminal,
    rows: i32,
    col: u32,
    row: u32,
    modifiers: u32,
    out: *mut Text,
) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    let modes = *host.term().modes();
    let (many, most) = (rows.unsigned_abs() as usize, host.term().rows());
    host.text.clear();
    let taken = if modes.mouse_click || modes.mouse_drag || modes.mouse_motion {
        let encoding = match (modes.mouse_sgr, modes.mouse_utf8) {
            (true, _) => Encoding::Sgr,
            (_, true) => Encoding::Utf8,
            _ => Encoding::Default,
        };
        let button = if rows < 0 { 64 } else { 65 };
        // A program can't draw more than that before the next event.
        host.text =
            keys::mouse(Pointer::Down, button, col, row, modifiers, encoding).repeat(many.min(32));
        true
    } else if modes.alt_screen {
        if modes.alternate_scroll {
            let first = if modes.application_cursor { 'O' } else { '[' };
            let last = if rows < 0 { 'A' } else { 'B' };
            host.text = format!("\x1b{first}{last}").repeat(many.min(most));
        }
        true
    } else {
        let offset = host.offset();
        host.scroll_to(if rows < 0 {
            offset.saturating_add(many)
        } else {
            offset.saturating_sub(many)
        });
        false
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
    u32::from(taken)
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_focus(terminal: *mut Terminal, focused: u32, out: *mut Text) {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    host.text.clear();
    if host.term().modes().focus_reporting {
        host.text
            .push_str(if focused != 0 { "\x1b[I" } else { "\x1b[O" });
    }
    // SAFETY: the caller sees to it.
    unsafe { put(out, text(host)) }
}

/// # Safety
///
/// As for [`get`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_set_pictures(
    terminal: *mut Terminal,
    limit: u32,
    width: u32,
    height: u32,
) {
    let side = |value: u32| u16::try_from(value).unwrap_or(0);
    // SAFETY: the caller sees to it.
    unsafe { get(terminal) }.set_pictures(limit as usize, side(width), side(height));
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_pictures(terminal: *mut Terminal, out: *mut *const u32) -> u32 {
    // SAFETY: the caller sees to it.
    let host = unsafe { get(terminal) };
    host.read_pictures(0, 0);
    // An address has more than the 32 bits that a page's has: `yeoul_picture` gives it.
    for place in host.places[1..].as_chunks_mut::<PLACE>().0 {
        place[4] = 0;
    }
    // SAFETY: the caller sees to it.
    unsafe { put(out, address(&host.places[1..])) }
    host.places[0]
}

/// # Safety
///
/// As for [`get`] and [`put`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_picture(
    terminal: *mut Terminal,
    picture: u32,
    out: *mut Text,
) -> u32 {
    // SAFETY: the caller sees to it.
    let Some(image) = unsafe { get(terminal) }.picture(picture) else {
        return 0;
    };
    let data = Text {
        bytes: address(&image.data),
        length: image.data.len(),
    };
    // SAFETY: the caller sees to it.
    unsafe { put(out, data) }
    1
}

/// # Safety
///
/// `terminal` is as for [`get`], and `out` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_box(
    terminal: *mut Terminal,
    character: u32,
    width: u32,
    height: u32,
    line: u32,
    out: *mut *const Part,
) -> usize {
    // SAFETY: the caller sees to it.
    let boxes = unsafe { &mut (*terminal).boxes };
    let parts = boxes.get(character, width, height, line);
    // NULL says that the font has to draw it, so none that are known need an address.
    static NONE: Part = Part {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        alpha: 0,
    };
    let at = parts.map_or(std::ptr::null(), |parts| parts.first().unwrap_or(&NONE));
    // SAFETY: the caller sees to it.
    unsafe { put(out, at) };
    parts.map_or(0, <[Part]>::len)
}
