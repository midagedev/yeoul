// Package fyne has a terminal widget for Fyne apps.
//
//	terminal := yeoul.New(80, 24, 10_000)
//	widget := yeoulfyne.New(terminal, view.Options{})
//	terminal.Start(yeoul.Command{}) // The user's shell. Or terminal.Write what comes over SSH, with OnData for the way back.
//	window.SetContent(widget)
//	window.Canvas().Focus(widget)
package fyne

import (
	"image"
	"image/color"
	"net/url"
	"runtime"
	"strings"
	"sync/atomic"
	"time"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/canvas"
	"fyne.io/fyne/v2/driver/desktop"
	"fyne.io/fyne/v2/widget"
	"github.com/midagedev/yeoul/go"
	"github.com/midagedev/yeoul/go/view"
)

// Terminal is the widget. As many columns and rows as fit are in it.
type Terminal struct {
	widget.BaseWidget
	// OnLink opens a hyperlink that was clicked with Ctrl, or Command on a Mac. A program chose it. The default opens http, https and mailto.
	OnLink func(link string)

	view   *view.View
	due    atomic.Bool
	drop   bool // The next characters are of a key that was sent already.
	after  *yeoul.Key
	button yeoul.MouseButton
}

var (
	_ fyne.Focusable      = (*Terminal)(nil)
	_ fyne.Tabbable       = (*Terminal)(nil)
	_ fyne.Shortcutable   = (*Terminal)(nil)
	_ fyne.Scrollable     = (*Terminal)(nil)
	_ fyne.Draggable      = (*Terminal)(nil)
	_ desktop.Keyable     = (*Terminal)(nil)
	_ desktop.Mouseable   = (*Terminal)(nil)
	_ desktop.Hoverable   = (*Terminal)(nil)
	_ desktop.Cursorable  = (*Terminal)(nil)
	_ fyne.WidgetRenderer = (*renderer)(nil)
)

// New shows a terminal. The widget doesn't close it.
func New(terminal *yeoul.Terminal, options view.Options) *Terminal {
	t := &Terminal{view: view.New(terminal, options), button: yeoul.NoButton, OnLink: open}
	t.view.OnChange = t.schedule
	t.ExtendBaseWidget(t)
	return t
}

func open(link string) {
	if to, err := url.Parse(link); err == nil && (to.Scheme == "http" || to.Scheme == "https" || to.Scheme == "mailto") {
		fyne.CurrentApp().OpenURL(to)
	}
}

// View is what draws it, for the theme, the size of the text, the selection and the clipboard.
func (t *Terminal) View() *view.View { return t.view }

// schedule draws once for all that comes within a frame.
func (t *Terminal) schedule() {
	if !t.due.CompareAndSwap(false, true) {
		return
	}
	time.AfterFunc(8*time.Millisecond, func() {
		fyne.Do(func() {
			t.due.Store(false)
			t.Refresh()
		})
	})
}

func (t *Terminal) scale() float32 {
	if on := fyne.CurrentApp().Driver().CanvasForObject(t); on != nil {
		width, _ := on.PixelCoordinateForPosition(fyne.NewPos(1000, 0))
		return float32(width) / 1000
	}
	return 1
}

type renderer struct {
	t        *Terminal
	paper    *canvas.Rectangle
	rows     []*canvas.Raster
	versions []uint64
	objects  []fyne.CanvasObject
}

// CreateRenderer is for Fyne.
func (t *Terminal) CreateRenderer() fyne.WidgetRenderer {
	paper := canvas.NewRectangle(color.Black)
	return &renderer{t: t, paper: paper, objects: []fyne.CanvasObject{paper}}
}

func (r *renderer) Destroy()                     {}
func (r *renderer) Objects() []fyne.CanvasObject { return r.objects }
func (r *renderer) MinSize() fyne.Size           { return fyne.NewSize(40, 20) }

func (r *renderer) Layout(size fyne.Size) {
	scale := r.t.scale()
	r.paper.Resize(size)
	r.t.view.Resize(int(size.Width*scale), int(size.Height*scale), scale)
	r.Refresh()
}

func (r *renderer) Refresh() {
	v, scale := r.t.view, r.t.scale()
	if !v.Frame() {
		r.t.schedule()
		return
	}
	if rgb := v.Background(); r.paper.FillColor != rgba(rgb) {
		r.paper.FillColor = rgba(rgb)
		r.paper.Refresh()
	}
	for len(r.rows) < v.Rows() {
		at := len(r.rows)
		row := canvas.NewRaster(func(int, int) image.Image {
			if at < v.Rows() {
				if picture, _ := v.Row(at); picture != nil {
					return picture
				}
			}
			return image.NewRGBA(image.Rect(0, 0, 1, 1))
		})
		row.ScaleMode = canvas.ImageScalePixels
		r.rows, r.versions, r.objects = append(r.rows, row), append(r.versions, 0), append(r.objects, row)
	}
	for at, row := range r.rows {
		if at >= v.Rows() {
			row.Hide()
			r.versions[at] = 0
			continue
		}
		picture, version := v.Row(at)
		if picture == nil {
			continue
		}
		size := fyne.NewSize(float32(picture.Rect.Dx())/scale, float32(picture.Rect.Dy())/scale)
		row.Move(fyne.NewPos(0, float32(at)*size.Height))
		row.Show()
		if row.Size() != size {
			row.Resize(size)
		} else if r.versions[at] != version {
			row.Refresh()
		}
		r.versions[at] = version
	}
}

func rgba(rgb uint32) color.Color {
	return color.NRGBA{R: uint8(rgb >> 16), G: uint8(rgb >> 8), B: uint8(rgb), A: 255}
}

// Keys. Fyne has the text of a key come after it, and that of a key that ends what an input method composes too: it belongs before that key.
// So a key that is sent as such waits until the next event.

// AcceptsTab is for Fyne: Tab is for the program.
func (t *Terminal) AcceptsTab() bool { return true }

// FocusGained is for Fyne.
func (t *Terminal) FocusGained() { t.view.Focus(true) }

// FocusLost is for Fyne.
func (t *Terminal) FocusLost() {
	t.flush()
	t.view.Focus(false)
}

func (t *Terminal) flush() {
	if key := t.after; key != nil {
		t.after = nil
		t.view.Key(*key)
	}
}

func (t *Terminal) key(name fyne.KeyName, held yeoul.Modifiers) {
	t.flush()
	key, known := names(name, held)
	t.drop = false
	if !known {
		return
	}
	if data, types := t.view.Terminal().Encode(key); types || len(data) == 0 {
		return
	}
	if len(key.Key) == 1 {
		// One such as Ctrl+C. If it makes a character too, as with Option on a Mac, that isn't wanted.
		t.view.Key(key)
		t.drop = true
		return
	}
	t.after = &key
	fyne.CurrentApp().Driver().DoFromGoroutine(t.flush, false)
}

// TypedKey is for Fyne.
func (t *Terminal) TypedKey(event *fyne.KeyEvent) { t.key(event.Name, held()) }

// TypedRune is for Fyne.
func (t *Terminal) TypedRune(character rune) {
	if t.drop {
		return
	}
	t.view.Text(string(character))
}

// KeyDown is for Fyne, which has TypedKey for the same.
func (t *Terminal) KeyDown(*fyne.KeyEvent) { t.drop = false }

// KeyUp is for Fyne.
func (t *Terminal) KeyUp(event *fyne.KeyEvent) {
	t.flush()
	if key, known := names(event.Name, held()); known {
		key.Event = yeoul.KeyUp
		t.view.Key(key)
	}
}

// TypedShortcut is for Fyne. On a Mac Command+C and V are for the clipboard, and elsewhere Ctrl+Shift+C and V, or Ctrl+Insert and Shift+Insert.
func (t *Terminal) TypedShortcut(shortcut fyne.Shortcut) {
	mac := runtime.GOOS == "darwin"
	switch s := shortcut.(type) {
	case *fyne.ShortcutCopy:
		if mac || s.Secondary {
			t.Copy()
			return
		}
		t.key(fyne.KeyC, yeoul.Ctrl)
	case *fyne.ShortcutPaste:
		if mac || s.Secondary {
			t.Paste()
			return
		}
		t.key(fyne.KeyV, yeoul.Ctrl)
	case *fyne.ShortcutCut:
		if s.Secondary {
			t.key(fyne.KeyDelete, yeoul.Shift)
		} else if !mac {
			t.key(fyne.KeyX, yeoul.Ctrl)
		}
	case *fyne.ShortcutSelectAll:
		if !mac {
			t.key(fyne.KeyA, yeoul.Ctrl)
		}
	case *fyne.ShortcutUndo:
		if !mac {
			t.key(fyne.KeyZ, yeoul.Ctrl)
		}
	case *fyne.ShortcutRedo:
		if !mac {
			t.key(fyne.KeyY, yeoul.Ctrl)
		}
	case *desktop.CustomShortcut:
		if !mac && s.Modifier == fyne.KeyModifierControl|fyne.KeyModifierShift && (s.KeyName == fyne.KeyC || s.KeyName == fyne.KeyV) {
			if s.KeyName == fyne.KeyC {
				t.Copy()
			} else {
				t.Paste()
			}
			return
		}
		t.key(s.KeyName, modifiers(s.Modifier))
	}
}

// Copy puts what is selected on the clipboard.
func (t *Terminal) Copy() {
	if text := t.view.Selected(); text != "" {
		fyne.CurrentApp().Clipboard().SetContent(text)
	}
}

// Paste types what is on the clipboard.
func (t *Terminal) Paste() { t.view.Paste(fyne.CurrentApp().Clipboard().Content()) }

func held() yeoul.Modifiers {
	if driver, ok := fyne.CurrentApp().Driver().(desktop.Driver); ok {
		return modifiers(driver.CurrentKeyModifiers())
	}
	return 0
}

func modifiers(of fyne.KeyModifier) (all yeoul.Modifiers) {
	for theirs, ours := range map[fyne.KeyModifier]yeoul.Modifiers{fyne.KeyModifierShift: yeoul.Shift, fyne.KeyModifierControl: yeoul.Ctrl,
		fyne.KeyModifierAlt: yeoul.Alt, fyne.KeyModifierSuper: yeoul.Meta} {
		if of&theirs != 0 {
			all |= ours
		}
	}
	return
}

var special = map[fyne.KeyName][2]string{
	fyne.KeyEscape: {"Escape"}, fyne.KeyReturn: {"Enter"}, fyne.KeyEnter: {"Enter", "NumpadEnter"}, fyne.KeyTab: {"Tab"},
	fyne.KeyBackspace: {"Backspace"}, fyne.KeyInsert: {"Insert"}, fyne.KeyDelete: {"Delete"}, fyne.KeyRight: {"ArrowRight"},
	fyne.KeyLeft: {"ArrowLeft"}, fyne.KeyDown: {"ArrowDown"}, fyne.KeyUp: {"ArrowUp"}, fyne.KeyPageUp: {"PageUp"},
	fyne.KeyPageDown: {"PageDown"}, fyne.KeyHome: {"Home"}, fyne.KeyEnd: {"End"}, fyne.KeySpace: {" ", "Space"},
	desktop.KeyShiftLeft: {"Shift", "ShiftLeft"}, desktop.KeyShiftRight: {"Shift", "ShiftRight"},
	desktop.KeyControlLeft: {"Control", "ControlLeft"}, desktop.KeyControlRight: {"Control", "ControlRight"},
	desktop.KeyAltLeft: {"Alt", "AltLeft"}, desktop.KeyAltRight: {"Alt", "AltRight"},
	desktop.KeySuperLeft: {"Meta", "MetaLeft"}, desktop.KeySuperRight: {"Meta", "MetaRight"},
	desktop.KeyMenu: {"ContextMenu"}, desktop.KeyPrintScreen: {"PrintScreen"}, desktop.KeyCapsLock: {"CapsLock"},
	"'": {"'", "Quote"}, ",": {",", "Comma"}, "-": {"-", "Minus"}, ".": {".", "Period"}, "/": {"/", "Slash"}, "\\": {"\\", "Backslash"},
	"[": {"[", "BracketLeft"}, "]": {"]", "BracketRight"}, ";": {";", "Semicolon"}, "=": {"=", "Equal"}, "`": {"`", "Backquote"},
}

// names has those that the web has for a key: what it does, and where it is.
func names(name fyne.KeyName, held yeoul.Modifiers) (key yeoul.Key, known bool) {
	key.Modifiers = held
	if both, ok := special[name]; ok {
		if key.Key, key.Code = both[0], both[1]; key.Code == "" {
			key.Code = key.Key
		}
		return key, true
	}
	text := string(name)
	switch {
	case len(text) == 1 && text[0] >= 'A' && text[0] <= 'Z':
		key.Key, key.Code = strings.ToLower(text), "Key"+text
		if held&yeoul.Shift != 0 {
			key.Key = text
		}
	case len(text) == 1 && text[0] >= '0' && text[0] <= '9':
		key.Key, key.Code = text, "Digit"+text
	case len(text) > 1 && text[0] == 'F' && text[1] >= '1' && text[1] <= '9':
		key.Key, key.Code = text, text
	default:
		return key, false
	}
	return key, true
}

// The mouse.

// Cursor is for Fyne.
func (t *Terminal) Cursor() desktop.Cursor {
	if t.view.Terminal().Info().Mouse {
		return desktop.DefaultCursor
	}
	return desktop.TextCursor
}

func (t *Terminal) at(where fyne.Position) (x, y float32) {
	scale := t.scale()
	return where.X * scale, where.Y * scale
}

// MouseDown is for Fyne.
func (t *Terminal) MouseDown(event *desktop.MouseEvent) {
	if on := fyne.CurrentApp().Driver().CanvasForObject(t); on != nil {
		on.Focus(t)
	}
	t.flush()
	x, y := t.at(event.Position)
	command := fyne.KeyModifierControl
	if runtime.GOOS == "darwin" {
		command = fyne.KeyModifierSuper
	}
	if link := t.view.LinkAt(x, y); link != "" && event.Modifier == command && event.Button == desktop.MouseButtonPrimary {
		t.OnLink(link)
		return
	}
	switch event.Button {
	case desktop.MouseButtonSecondary:
		t.button = yeoul.RightButton
	case desktop.MouseButtonTertiary:
		t.button = yeoul.MiddleButton
	default:
		t.button = yeoul.LeftButton
	}
	t.view.Mouse(yeoul.MouseDown, t.button, x, y, modifiers(event.Modifier))
}

// MouseUp is for Fyne.
func (t *Terminal) MouseUp(event *desktop.MouseEvent) {
	x, y := t.at(event.Position)
	t.view.Mouse(yeoul.MouseUp, t.button, x, y, modifiers(event.Modifier))
	t.button = yeoul.NoButton
}

// Dragged is for Fyne.
func (t *Terminal) Dragged(event *fyne.DragEvent) {
	x, y := t.at(event.Position)
	t.view.Mouse(yeoul.MouseMove, t.button, x, y, held())
}

// DragEnd is for Fyne: MouseUp comes too.
func (t *Terminal) DragEnd() {}

// MouseIn is for Fyne.
func (t *Terminal) MouseIn(*desktop.MouseEvent) {}

// MouseOut is for Fyne.
func (t *Terminal) MouseOut() {}

// MouseMoved is for Fyne.
func (t *Terminal) MouseMoved(event *desktop.MouseEvent) {
	x, y := t.at(event.Position)
	t.view.Mouse(yeoul.MouseMove, t.button, x, y, modifiers(event.Modifier))
}

// Scrolled is for Fyne.
func (t *Terminal) Scrolled(event *fyne.ScrollEvent) {
	x, y := t.at(event.Position)
	t.view.Wheel(-event.Scrolled.DY*t.scale(), x, y, held())
}
