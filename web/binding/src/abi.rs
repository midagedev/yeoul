//! The functions that a page calls. `web/binding/ABI.md` lists them, for any other compiler of this source.
//!
//! A terminal is a pointer that [`yeoul_new`] gives and [`yeoul_free`] takes. The other functions answer with numbers, or
//! with pointers to lists in this module's memory. Such a list is only valid until the next call, because any call can
//! move it or let the memory grow. `web/view/src/engine.ts` is the only caller, and copies what it keeps.

use crate::host::{COLORS, Host, INPUT, Shown};
use crate::lines::{self, Range};

/// Rattle gives only a program with a `main` an allocator without being asked.
#[cfg(feature = "rattle")]
#[global_allocator]
static HEAP: std::alloc::Heap = std::alloc::Heap;

/// A [`Host`] and what is only here to be pointed at.
pub struct Handle {
    host: Host,
    input: Vec<u8>,
    /// See [`yeoul_info`] and [`yeoul_row`].
    info: [u32; 16],
    row: [u32; 8],
    /// See [`yeoul_word`] and [`yeoul_find`].
    range: [u32; 4],
}

/// The terminal behind a pointer from [`yeoul_new`].
fn get<'a>(handle: *mut Handle) -> &'a mut Handle {
    // SAFETY: the only caller passes what `yeoul_new` gave and doesn't use it after `yeoul_free`. WebAssembly runs one call
    // at a time and none of these functions calls back, so there is no second reference.
    unsafe { &mut *handle }
}

/// Where `list` is. In WebAssembly an address has 32 bits.
fn address<T>(list: &[T]) -> u32 {
    list.as_ptr() as usize as u32
}

/// A new terminal.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_new(cols: u32, rows: u32, scrollback: u32) -> *mut Handle {
    Box::into_raw(Box::new(Handle {
        host: Host::new(cols as usize, rows as usize, scrollback as usize),
        input: vec![0; INPUT],
        info: [0; 16],
        row: [0; 8],
        range: [0; 4],
    }))
}

/// The end of a terminal.
///
/// # Safety
///
/// `handle` comes from [`yeoul_new`] and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yeoul_free(handle: *mut Handle) {
    // SAFETY: `yeoul_new` made it from a box, and the caller sees to the rest.
    drop(unsafe { Box::from_raw(handle) });
}

/// Where the page writes what `yeoul_feed`, `yeoul_set_name` and `yeoul_set_colors` take. It has room for 65536 bytes.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_input(handle: *mut Handle) -> u32 {
    address(&get(handle).input)
}

/// Gives the first `len` bytes of the input to the terminal.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_feed(handle: *mut Handle, len: u32) {
    let Handle { host, input, .. } = get(handle);
    host.feed(&input[..(len as usize).min(INPUT)]);
}

/// Takes the first `len` bytes of the input as the name that programs are told.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_set_name(handle: *mut Handle, len: u32) {
    let Handle { host, input, .. } = get(handle);
    host.set_name(&String::from_utf8_lossy(
        &input[..(len as usize).min(INPUT)],
    ));
}

/// Takes 19 colours of 3 bytes from the input: 16 of the palette, foreground, background and cursor.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_set_colors(handle: *mut Handle) {
    let Handle { host, input, .. } = get(handle);
    let mut colors = [(0, 0, 0); 19];
    for (color, &[red, green, blue]) in colors.iter_mut().zip(input.as_chunks().0) {
        *color = (red, green, blue);
    }
    host.set_colors(&colors);
}

/// Changes how many rows of scrollback are kept.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_set_scrollback(handle: *mut Handle, rows: u32) {
    get(handle).host.set_scrollback(rows as usize);
}

/// Has the terminal keep up to `limit` bytes of pictures, with a cell of `width` by `height` pixels. Before it, it knows none.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_set_pictures(handle: *mut Handle, limit: u32, width: u32, height: u32) {
    let side = |value: u32| u16::try_from(value).unwrap_or(0);
    let host = &mut get(handle).host;
    host.set_pictures(limit as usize, side(width), side(height));
}

/// The pictures in view and in so many rows above and below it: how many places there are, and then
/// [`crate::host::PLACE`] numbers for each.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_pictures(handle: *mut Handle, above: u32, below: u32) -> u32 {
    let host = &mut get(handle).host;
    host.read_pictures(above as usize, below as usize);
    address(&host.places)
}

/// Changes the size.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_resize(handle: *mut Handle, cols: u32, rows: u32) {
    get(handle).host.resize(cols as usize, rows as usize);
}

/// Back to a new terminal.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_reset(handle: *mut Handle) {
    get(handle).host.reset();
}

/// Moves the view up into the scrollback by `offset` rows from the bottom.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_scroll_to(handle: *mut Handle, offset: u32) {
    get(handle).host.scroll_to(offset as usize);
}

/// Takes a new frame. 0 if a program is in the middle of drawing one, and the page doesn't `insist`.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_look(handle: *mut Handle, insist: u32) -> u32 {
    u32::from(get(handle).host.look(insist != 0))
}

/// The page has drawn the frame.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_drawn(handle: *mut Handle) {
    get(handle).host.drawn();
}

/// Numbers about the terminal as it is now, and from 8 on about the frame.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_info(handle: *mut Handle) -> u32 {
    let Handle { host, info, .. } = get(handle);
    let (term, frame) = (host.term(), &host.frame);
    *info = [
        term.cols() as u32,
        term.rows() as u32,
        term.grid().history_len() as u32,
        host.offset() as u32,
        host.modes(),
        term.cursor().row as u32,
        term.cursor().col as u32,
        host.bells,
        frame.cursor_row as u32,
        frame.cursor_col as u32,
        u32::from(frame.cursor_visible),
        frame.cursor_shape,
        u32::from(frame.cursor_blinks),
        frame.offset as u32,
        u32::from(frame.alternate),
        u32::from(host.palette_changed),
    ];
    let info = address(info);
    host.bells = 0;
    info
}

/// The number of the oldest row that is kept; see `Grid::dropped_rows`. Its low 32 bits, or the others if `high` isn't 0.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_first_row(handle: *mut Handle, high: u32) -> u32 {
    let row = get(handle).host.term().grid().dropped_rows();
    if high == 0 {
        (row & 0xffff_ffff) as u32
    } else {
        (row >> 32) as u32
    }
}

/// The colours of the frame, as 259 numbers 0xRRGGBB.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_palette(handle: *mut Handle) -> u32 {
    let palette: &[u32; COLORS] = &get(handle).host.palette;
    address(palette)
}

fn describe(row: &mut [u32; 8], shown: &Shown, changed: bool) -> u32 {
    *row = [
        address(&shown.cells),
        shown.cells.len() as u32,
        address(&shown.runs),
        shown.runs.len() as u32,
        address(&shown.clusters),
        shown.clusters.len() as u32,
        shown.flags,
        u32::from(changed),
    ];
    address(row)
}

/// A row of the frame: address and length of its cells, runs and clusters, its flags, and whether it changed. 0 if there
/// is none.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_row(handle: *mut Handle, at: u32) -> u32 {
    let Handle { host, row, .. } = get(handle);
    match host.rows.get(at as usize) {
        Some((shown, changed)) => describe(row, shown, *changed),
        None => 0,
    }
}

/// The same for any row as it is now: `0..rows` are the screen, `-1` is the newest one in the scrollback.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_read(handle: *mut Handle, line: i32) -> u32 {
    let Handle { host, row, .. } = get(handle);
    if host.read(line as isize) {
        describe(row, &host.probe, false)
    } else {
        0
    }
}

/// The text of a part of the screen, for `yeoul_text`. Returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_copy(
    handle: *mut Handle,
    from_line: i32,
    from_col: u32,
    to_line: i32,
    to_col: u32,
    block: u32,
) -> u32 {
    let host = &mut get(handle).host;
    let from = (from_line as isize, from_col as usize);
    let to = (to_line as isize, to_col as usize);
    host.copy(from, to, block != 0);
    host.text.len() as u32
}

/// The target of the hyperlink at a cell, for `yeoul_text`. Returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_link(handle: *mut Handle, line: i32, col: u32) -> u32 {
    let host = &mut get(handle).host;
    host.link(line as isize, col as usize);
    host.text.len() as u32
}

fn place(range: &mut [u32; 4], found: Option<Range>) -> u32 {
    let Some((from, to)) = found else {
        return 0;
    };
    // The caller reads the rows as signed.
    *range = [from.0 as u32, from.1 as u32, to.0 as u32, to.1 as u32];
    address(range)
}

/// What a double click on a cell selects: the row and the column of its first and its last cell. 0 if there is no such
/// cell.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_word(handle: *mut Handle, line: i32, col: u32) -> u32 {
    let Handle { host, range, .. } = get(handle);
    place(
        range,
        lines::word(host.term(), (line as isize, col as usize)),
    )
}

/// All rows of the line that a row belongs to, like `yeoul_word`.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_line(handle: *mut Handle, line: i32) -> u32 {
    let Handle { host, range, .. } = get(handle);
    place(range, lines::line(host.term(), line as isize))
}

/// Looks for the first `len` bytes of the input, and answers like `yeoul_word`. `flags` has 1 to tell upper from lower case,
/// 2 to look back, and 4 if the other numbers are what is selected; see [`lines::find`].
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_find(
    handle: *mut Handle,
    len: u32,
    flags: u32,
    from_line: i32,
    from_col: u32,
    to_line: i32,
    to_col: u32,
) -> u32 {
    let Handle {
        host, input, range, ..
    } = get(handle);
    let text = String::from_utf8_lossy(&input[..(len as usize).min(INPUT)]);
    let from = (from_line as isize, from_col as usize);
    let now = (flags & 4 != 0).then_some((from, (to_line as isize, to_col as usize)));
    let found = lines::find(host.term(), &text, flags & 1 == 0, flags & 2 != 0, now);
    place(range, found)
}

/// Takes the new title, for `yeoul_text`. Returns its length, or -1 if it is still the same.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_take_title(handle: *mut Handle) -> i32 {
    let host = &mut get(handle).host;
    match host.title.take() {
        Some(title) => {
            host.text = title;
            host.text.len() as i32
        }
        None => -1,
    }
}

/// Takes the text that the program wants on the clipboard, for `yeoul_text`. Returns its length, 0 if there is none.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_take_copy(handle: *mut Handle) -> u32 {
    let host = &mut get(handle).host;
    host.text = host.copied.take().unwrap_or_default();
    host.text.len() as u32
}

/// Takes the bytes that go to the program, for `yeoul_text`. Returns their length.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_take_replies(handle: *mut Handle) -> u32 {
    let host = &mut get(handle).host;
    host.text.clear();
    host.text.push_str(&String::from_utf8_lossy(&host.replies));
    host.replies.clear();
    host.text.len() as u32
}

/// Where the text of the last call is.
#[unsafe(no_mangle)]
pub extern "C" fn yeoul_text(handle: *mut Handle) -> u32 {
    address(get(handle).host.text.as_bytes())
}
