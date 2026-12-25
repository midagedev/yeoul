// Package yeoul is a terminal engine: it gets the bytes that a program prints, and knows what the screen looks like.
//
// A [Terminal] is an [io.Writer]. What the program has to get, such as answers to its questions and keys, comes to OnData. The packages
// fyne and gio next to this one are widgets with it, and package view is for any other toolkit.
//
//	terminal := yeoul.New(80, 24, 10_000)
//	defer terminal.Close()
//	terminal.OnData = func(data []byte) { pty.Write(data) }
//	io.Copy(terminal, pty)
//
// The engine is in Rust and is linked statically with cgo.
package yeoul

/*
#cgo CFLAGS: -I${SRCDIR}/lib
#cgo darwin,arm64 LDFLAGS: ${SRCDIR}/lib/libyeoul_darwin_arm64.a
#cgo darwin,amd64 LDFLAGS: ${SRCDIR}/lib/libyeoul_darwin_amd64.a
#cgo linux,amd64 LDFLAGS: ${SRCDIR}/lib/libyeoul_linux_amd64.a -lm -ldl -lpthread
#cgo linux,arm64 LDFLAGS: ${SRCDIR}/lib/libyeoul_linux_arm64.a -lm -ldl -lpthread
#cgo windows,amd64 LDFLAGS: ${SRCDIR}/lib/libyeoul_windows_amd64.a -lntdll -luserenv -lws2_32 -lbcrypt -lkernel32
#include <stdlib.h>
#include "yeoul.h"

#cgo noescape yeoul_feed
#cgo nocallback yeoul_feed
#cgo noescape yeoul_row
#cgo nocallback yeoul_row
#cgo noescape yeoul_info
#cgo nocallback yeoul_info
#cgo noescape yeoul_box
#cgo nocallback yeoul_box
*/
import "C"

import (
	"runtime"
	"strings"
	"sync"
	"unsafe"
)

// Terminal is one terminal. Its methods can be called from any goroutine. After Close they do nothing.
//
// Set the functions before the first Write. They are called by the goroutine that called the method which made them due, and can call
// methods of the terminal.
type Terminal struct {
	// OnData gets what is for the program: keys, pastes, and answers, without which many programs wait.
	OnData func(data []byte)
	// OnTitle gets the title that the program gives its window.
	OnTitle func(title string)
	// OnCopy gets a text that the program wants on the clipboard. Without it the program can't put any there.
	OnCopy func(text string)
	// OnBell is for the bell.
	OnBell func()
	// OnResize gets each new size, for the program's terminal.
	OnResize func(cols, rows int)
	// OnChange says that there may be something new to draw. It is called often: only note it there.
	OnChange func()

	mutex  sync.Mutex
	handle *C.yeoul_terminal
}

// New makes a terminal. scrollback is how many rows are kept of those that left the screen.
func New(cols, rows, scrollback int) *Terminal {
	t := &Terminal{handle: C.yeoul_new(size(cols), size(rows), C.uint32_t(max(scrollback, 0)))}
	runtime.SetFinalizer(t, (*Terminal).Close)
	return t
}

func size(count int) C.uint32_t { return C.uint32_t(min(max(count, 1), 10_000)) }

// Close frees its memory. The error is always nil.
func (t *Terminal) Close() error {
	t.mutex.Lock()
	defer t.mutex.Unlock()
	if t.handle != nil {
		C.yeoul_free(t.handle)
		t.handle = nil
	}
	return nil
}

// with runs do with the lock, unless the terminal is closed.
func (t *Terminal) with(do func()) bool {
	t.mutex.Lock()
	defer t.mutex.Unlock()
	if t.handle != nil {
		do()
	}
	return t.handle != nil
}

func text(from C.yeoul_text) []byte {
	return C.GoBytes(unsafe.Pointer(from.bytes), C.int(from.length))
}

func (t *Terminal) changed() {
	if t.OnChange != nil {
		t.OnChange()
	}
}

func (t *Terminal) send(data []byte) {
	if len(data) > 0 && t.OnData != nil {
		t.OnData(data)
	}
}

// Write shows what the program printed. The pieces can be cut anywhere. The error is always nil.
func (t *Terminal) Write(data []byte) (int, error) {
	if len(data) == 0 {
		return 0, nil
	}
	var replies, title, copied []byte
	var titled, wants bool
	bells := 0
	open := t.with(func() {
		C.yeoul_feed(t.handle, (*C.uint8_t)(unsafe.Pointer(&data[0])), C.size_t(len(data)))
		var out C.yeoul_text
		C.yeoul_take_replies(t.handle, &out)
		replies = text(out)
		if titled = C.yeoul_take_title(t.handle, &out) != 0; titled {
			title = text(out)
		}
		if wants = C.yeoul_take_copy(t.handle, &out) != 0; wants {
			copied = text(out)
		}
		if t.OnBell != nil {
			bells = t.info().Bells
		}
	})
	if !open {
		return len(data), nil
	}
	t.send(replies)
	if titled && t.OnTitle != nil {
		t.OnTitle(string(title))
	}
	if wants && t.OnCopy != nil {
		t.OnCopy(string(copied))
	}
	if bells > 0 {
		t.OnBell()
	}
	t.changed()
	return len(data), nil
}

// Resize gives it another size.
func (t *Terminal) Resize(cols, rows int) {
	other := false
	t.with(func() {
		if info := t.info(); info.Cols != int(size(cols)) || info.Rows != int(size(rows)) {
			C.yeoul_resize(t.handle, size(cols), size(rows))
			other = true
		}
	})
	if !other {
		return
	}
	if t.OnResize != nil {
		t.OnResize(int(size(cols)), int(size(rows)))
	}
	t.changed()
}

// Reset makes it a new terminal of the same size.
func (t *Terminal) Reset() {
	t.with(func() { C.yeoul_reset(t.handle) })
	t.changed()
}

// SetScrollback changes how many rows are kept.
func (t *Terminal) SetScrollback(rows int) {
	t.with(func() { C.yeoul_set_scrollback(t.handle, C.uint32_t(max(rows, 0))) })
	t.changed()
}

// SetName sets the name that programs get if they ask which terminal it is, with a version after it. Without this it is yeoul's.
func (t *Terminal) SetName(name string) {
	c := C.CString(name)
	defer C.free(unsafe.Pointer(c))
	t.with(func() { C.yeoul_set_name(t.handle, c) })
}

// Theme has colours as 0xRRGGBB.
type Theme struct {
	Foreground, Background, Cursor uint32
	// Selection is laid over what is selected, half transparent.
	Selection uint32
	// ANSI are the 16 colours that programs know by number.
	ANSI [16]uint32
}

// DefaultTheme is a dark one.
var DefaultTheme = Theme{
	Foreground: 0xd8dbe2, Background: 0x101214, Cursor: 0xe8eaf0, Selection: 0x35507a,
	ANSI: [16]uint32{
		0x22262b, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
		0x5c6370, 0xf07f88, 0xabd68c, 0xf4d08c, 0x7dc1ff, 0xd68eee, 0x6ccad6, 0xffffff,
	},
}

// SetTheme sets the colours. Programs are told them if they ask, and so know whether the background is dark.
func (t *Terminal) SetTheme(theme Theme) {
	var rgb [19]C.uint32_t
	for at, color := range theme.ANSI {
		rgb[at] = C.uint32_t(color)
	}
	rgb[16], rgb[17], rgb[18] = C.uint32_t(theme.Foreground), C.uint32_t(theme.Background), C.uint32_t(theme.Cursor)
	t.with(func() { C.yeoul_set_colors(t.handle, &rgb[0]) })
	t.changed()
}

// SetCellSize says how many pixels a cell has. Programs ask for it to know how large a picture gets.
func (t *Terminal) SetCellSize(width, height int) {
	t.with(func() { C.yeoul_set_cell_size(t.handle, C.uint32_t(max(width, 0)), C.uint32_t(max(height, 0))) })
}

// Send gives data to OnData, as if it was typed.
func (t *Terminal) Send(data []byte) { t.send(data) }

// ScrollTo moves the view up into the scrollback, by so many rows from the bottom. There it stays while output comes.
func (t *Terminal) ScrollTo(offset int) {
	t.with(func() { C.yeoul_scroll_to(t.handle, C.uint32_t(max(offset, 0))) })
	t.changed()
}

// Range is from one cell to another, both included. The lines count as for [Terminal.Read].
type Range struct{ FromLine, FromCol, ToLine, ToCol int }

func rangeOf(found C.uint32_t, c C.yeoul_range) (Range, bool) {
	return Range{int(c.from_line), int(c.from_col), int(c.to_line), int(c.to_col)}, found != 0
}

// WordAt is what a double click on a cell selects: a word as shells and paths have them. It can go on in the next row.
func (t *Terminal) WordAt(line, col int) (cells Range, ok bool) {
	t.with(func() {
		var out C.yeoul_range
		found := C.yeoul_word(t.handle, C.int32_t(line), C.uint32_t(max(col, 0)), &out)
		cells, ok = rangeOf(found, out)
	})
	return
}

// LineAt is all rows of the line that a row belongs to.
func (t *Terminal) LineAt(line int) (cells Range, ok bool) {
	t.with(func() {
		var out C.yeoul_range
		found := C.yeoul_line(t.handle, C.int32_t(line), &out)
		cells, ok = rangeOf(found, out)
	})
	return
}

// FindOptions says how to look for a text. Without any it looks for an older one, and upper and lower case are the same.
type FindOptions struct{ Forwards, MatchCase bool }

// Find looks for a text in the screen and the scrollback, and on from the other end after the last place. If `now` is one of the places the
// answer is the next one, and else the nearest. It can be nil.
func (t *Terminal) Find(text string, options FindOptions, now *Range) (cells Range, ok bool) {
	flags := C.uint32_t(C.YEOUL_BACKWARDS)
	if options.Forwards {
		flags = 0
	}
	if options.MatchCase {
		flags |= C.YEOUL_MATCH_CASE
	}
	t.with(func() {
		var from, out C.yeoul_range
		var given *C.yeoul_range
		if now != nil {
			from = C.yeoul_range{C.int32_t(now.FromLine), C.uint32_t(max(now.FromCol, 0)), C.int32_t(now.ToLine), C.uint32_t(max(now.ToCol, 0))}
			given = &from
		}
		found := C.yeoul_find(t.handle, (*C.uint8_t)(unsafe.StringData(text)), C.size_t(len(text)), flags, given, &out)
		cells, ok = rangeOf(found, out)
	})
	return
}

// Reveal moves the view so that a line is in it, if it isn't.
func (t *Terminal) Reveal(line int) {
	t.with(func() { C.yeoul_reveal(t.handle, C.int32_t(line)) })
	t.changed()
}

// CursorShape is what the program wants its cursor to look like.
type CursorShape int

const (
	CursorDefault CursorShape = iota
	CursorBlock
	CursorUnderline
	CursorBar
)

// Info says how a terminal is.
type Info struct {
	Cols, Rows int
	// History is how many rows are in the scrollback, and Offset how far the view is up in it.
	History, Offset int
	// FirstRow is the number of the oldest row that is kept. A row keeps its number: good for the ends of a selection.
	FirstRow uint64
	// The cursor of the last frame. Its row counts from the top of the view, and can be below it.
	CursorRow, CursorCol        int
	CursorVisible, CursorBlinks bool
	CursorShape                 CursorShape
	// FrameOffset is Offset at the last frame.
	FrameOffset int
	// PaletteChanged is about the last frame.
	PaletteChanged bool
	// AlternateScreen is on for programs that take the whole screen, such as Vim.
	AlternateScreen bool
	// BracketedPaste, FocusReporting and Mouse are what the program asked for.
	BracketedPaste, FocusReporting, Mouse bool
	// Bells are those since the last call. With OnBell there are none.
	Bells int
}

func (t *Terminal) info() Info {
	var c C.yeoul_information
	C.yeoul_info(t.handle, &c)
	return Info{
		Cols: int(c.cols), Rows: int(c.rows), History: int(c.history), Offset: int(c.offset), FirstRow: uint64(c.first_row),
		CursorRow: int(c.cursor_row), CursorCol: int(c.cursor_col), CursorVisible: c.cursor_visible != 0, CursorBlinks: c.cursor_blinks != 0,
		CursorShape: CursorShape(c.cursor_shape), FrameOffset: int(c.frame_offset), PaletteChanged: c.palette_changed != 0,
		AlternateScreen: c.modes&C.YEOUL_ALTERNATE_SCREEN != 0, BracketedPaste: c.modes&C.YEOUL_BRACKETED_PASTE != 0,
		FocusReporting: c.modes&C.YEOUL_FOCUS_REPORTING != 0,
		Mouse:          c.modes&(C.YEOUL_MOUSE_CLICK|C.YEOUL_MOUSE_DRAG|C.YEOUL_MOUSE_MOTION) != 0, Bells: int(c.bells),
	}
}

// Info says how it is now.
func (t *Terminal) Info() (info Info) {
	t.with(func() { info = t.info() })
	return
}

// Look takes a new frame, which Row and Info then tell of. It gives false, and the last frame stays, if a program is in the middle of drawing
// one. Insist if that goes on for longer than about a second.
func (t *Terminal) Look(insist bool) (fresh bool) {
	t.with(func() { fresh = C.yeoul_look(t.handle, flag(insist)) != 0 })
	return
}

// Drawn says that the frame is drawn: no row has changed since.
func (t *Terminal) Drawn() { t.with(func() { C.yeoul_drawn(t.handle) }) }

func flag(on bool) C.uint32_t {
	if on {
		return 1
	}
	return 0
}

// Palette gives the 259 colours of the frame: 256, the foreground, the background and the cursor.
func (t *Terminal) Palette() (colors [259]uint32) {
	t.with(func() {
		copy(colors[:], unsafe.Slice((*uint32)(unsafe.Pointer(C.yeoul_palette(t.handle))), len(colors)))
	})
	return
}

// Bits of a [Cell].
const (
	Wide         Cell = 1 << 21 // It takes two columns,
	Continuation Cell = 1 << 22 // and this is the second one, with nothing to draw.
	Cluster      Cell = 1 << 23 // Several characters make it up: see [Row.Text].
	character    Cell = 0x1fffff
)

// Cell is a character, with the bits above.
type Cell uint32

// Rune is its character, if it isn't a cluster.
func (c Cell) Rune() rune { return rune(c & character) }

// Bits of [Run.Attributes]. From bit 16 on it has the number of the hyperlink.
const (
	Bold uint32 = 1 << iota
	Dim
	Italic
	Underline
	Inverse
	Strikethrough
	Hidden
	DoubleUnderline
	CurlyUnderline
	DottedUnderline
	DashedUnderline
	Blink
	Overline
)

// Run is a run of columns that look alike, up to End. A colour is 0 for the default, 1<<24 | index, or 2<<24 | 0xRRGGBB.
type Run struct {
	End                               uint32
	Foreground, Background, Underline uint32
	Attributes                        uint32
}

// Row is a row of a terminal. Use one again and again: its slices then stay.
type Row struct {
	Cells []Cell
	Runs  []Run
	// Wrapped: the line goes on in the next row. Changed: since [Terminal.Drawn].
	Wrapped, Changed bool
	clusters         []byte
}

func (r *Row) fill(c *C.yeoul_row_t) {
	r.Cells = append(r.Cells[:0], unsafe.Slice((*Cell)(unsafe.Pointer(c.cells)), int(c.cell_count))...)
	r.Runs = append(r.Runs[:0], unsafe.Slice((*Run)(unsafe.Pointer(c.runs)), int(c.run_count))...)
	r.clusters = append(r.clusters[:0], unsafe.Slice((*byte)(unsafe.Pointer(c.clusters)), int(c.cluster_length))...)
	r.Wrapped, r.Changed = c.wrapped != 0, c.changed != 0
}

// Text is what is in a column, and empty for the second half of a wide character.
func (r *Row) Text(col int) string {
	cell := r.Cells[col]
	switch {
	case cell&Continuation != 0:
		return ""
	case cell&Cluster != 0:
		at := int(cell.Rune())
		return string(r.clusters[at+1 : at+1+int(r.clusters[at])])
	}
	return string(cell.Rune())
}

// String is its text, without the spaces at its end.
func (r *Row) String() string {
	var all strings.Builder
	for col := range r.Cells {
		all.WriteString(r.Text(col))
	}
	return strings.TrimRight(all.String(), " ")
}

// Row reads a row of the frame. False if there is none.
func (t *Terminal) Row(at int, row *Row) (found bool) {
	if at < 0 {
		return false
	}
	t.with(func() {
		var c C.yeoul_row_t
		if found = C.yeoul_row(t.handle, C.uint32_t(at), &c) != 0; found {
			row.fill(&c)
		}
	})
	return
}

// Read reads any row as it is now: from 0 on those of the screen, and -1 is the newest of the scrollback. False if there is none.
func (t *Terminal) Read(line int, row *Row) (found bool) {
	t.with(func() {
		var c C.yeoul_row_t
		if found = C.yeoul_read(t.handle, C.int32_t(line), &c) != 0; found {
			row.fill(&c)
		}
	})
	return
}

// Text is what is on the screen now, a line for each row.
func (t *Terminal) Text() string {
	var all strings.Builder
	var row Row
	for at := 0; t.Read(at, &row); at++ {
		all.WriteString(row.String())
		all.WriteByte('\n')
	}
	return all.String()
}

// TextBetween is the text from one cell to another, both included, with the lines of Read. Lines that only wrapped are one.
func (t *Terminal) TextBetween(fromLine, fromCol, toLine, toCol int) (between string) {
	t.with(func() {
		var out C.yeoul_text
		C.yeoul_copy(t.handle, C.int32_t(fromLine), C.uint32_t(max(fromCol, 0)), C.int32_t(toLine), C.uint32_t(max(toCol, 0)), 0, &out)
		between = string(text(out))
	})
	return
}

// LinkAt is where the hyperlink at a cell goes, or nothing, with the lines of Read. A program chose it: look at it before you open it.
func (t *Terminal) LinkAt(line, col int) (link string) {
	t.with(func() {
		var out C.yeoul_text
		C.yeoul_link(t.handle, C.int32_t(line), C.uint32_t(max(col, 0)), &out)
		link = string(text(out))
	})
	return
}

// Part is a part of a cell to fill with the colour of the text, in pixels, with how opaque it is up to 255.
type Part struct {
	Left, Top, Right, Bottom uint16
	Alpha                    uint32
}

// Box gives the parts of a line, block or other character that has to meet its neighbours, for a cell of so many pixels, where a light line
// has `line`. False if the font has to draw the character.
func (t *Terminal) Box(character rune, width, height, line int) (parts []Part, drawn bool) {
	if character < 0x2500 {
		return nil, false
	}
	t.with(func() {
		var out *C.yeoul_box_part
		count := C.yeoul_box(t.handle, C.uint32_t(character), C.uint32_t(width), C.uint32_t(height), C.uint32_t(line), &out)
		if drawn = out != nil; drawn {
			parts = append(parts, unsafe.Slice((*Part)(unsafe.Pointer(out)), int(count))...)
		}
	})
	return
}
