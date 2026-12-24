package yeoul

/*
#include <stdlib.h>
#include "yeoul.h"
*/
import "C"

import (
	"runtime"
	"unsafe"
)

// Modifiers are the keys that are held.
type Modifiers uint32

const (
	Shift Modifiers = 1 << iota
	Alt             // Option on a Mac.
	Ctrl
	Meta // Command on a Mac.
	AltGraph
	CapsLock
	NumLock
)

// KeyEvent is what happens to a key.
type KeyEvent uint32

const (
	KeyDown KeyEvent = iota
	KeyRepeat
	KeyUp
)

// Key has the names that the web has for keys: Key is what it does ("a", "Enter", "ArrowUp"), and Code where it is ("KeyA").
type Key struct {
	Key, Code string
	Modifiers Modifiers
	Event     KeyEvent
	// OptionIsMeta has Option on a Mac act as Alt does elsewhere, instead of making other characters.
	OptionIsMeta bool
}

// Encode gives what a key sends. If types is true it is for the text that the platform makes of the key instead: send that, so that dead keys
// and input methods work.
func (t *Terminal) Encode(key Key) (data []byte, types bool) {
	name, code := C.CString(key.Key), C.CString(key.Code)
	defer C.free(unsafe.Pointer(name))
	defer C.free(unsafe.Pointer(code))
	var keyboard C.uint32_t
	if runtime.GOOS == "darwin" {
		keyboard |= C.YEOUL_MAC
	}
	if key.OptionIsMeta {
		keyboard |= C.YEOUL_OPTION_IS_META
	}
	t.with(func() {
		var out C.yeoul_text
		answer := C.yeoul_key(t.handle, name, code, C.uint32_t(key.Modifiers), C.uint32_t(key.Event), keyboard, &out)
		data, types = text(out), answer == C.YEOUL_KEY_TYPES
	})
	return
}

// EncodePaste gives what a paste sends. What could end it early or be taken for a key isn't in it.
func (t *Terminal) EncodePaste(pasted string) (data []byte) {
	bytes := []byte(pasted)
	if len(bytes) == 0 {
		return nil
	}
	t.with(func() {
		var out C.yeoul_text
		C.yeoul_paste(t.handle, (*C.uint8_t)(unsafe.Pointer(&bytes[0])), C.size_t(len(bytes)), &out)
		data = text(out)
	})
	return
}

// MouseEvent is what the mouse does.
type MouseEvent uint32

const (
	MouseDown MouseEvent = iota
	MouseUp
	MouseMove
)

// MouseButton is a button of it.
type MouseButton uint32

const (
	LeftButton MouseButton = iota
	MiddleButton
	RightButton
	NoButton
)

// EncodeMouse gives what the mouse sends at a cell of the view: nothing if the program didn't ask for it.
func (t *Terminal) EncodeMouse(event MouseEvent, button MouseButton, col, row int, held Modifiers) (data []byte) {
	t.with(func() {
		var out C.yeoul_text
		C.yeoul_mouse(t.handle, C.uint32_t(event), C.uint32_t(button), C.uint32_t(max(col, 0)), C.uint32_t(max(row, 0)), C.uint32_t(held), &out)
		data = text(out)
	})
	return
}

// Wheel turns the wheel by so many rows, down if positive. It moves the view, or gives what is for the program.
func (t *Terminal) Wheel(rows, col, row int, held Modifiers) (data []byte) {
	t.with(func() {
		var out C.yeoul_text
		if C.yeoul_wheel(t.handle, C.int32_t(rows), C.uint32_t(max(col, 0)), C.uint32_t(max(row, 0)), C.uint32_t(held), &out) != 0 {
			data = text(out)
		}
	})
	t.changed()
	return
}

// EncodeFocus gives what a new focus sends.
func (t *Terminal) EncodeFocus(focused bool) (data []byte) {
	t.with(func() {
		var out C.yeoul_text
		C.yeoul_focus(t.handle, flag(focused), &out)
		data = text(out)
	})
	return
}
