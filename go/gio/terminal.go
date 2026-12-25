// Package gio has a terminal widget for Gio apps.
//
//	terminal := yeoul.New(80, 24, 10_000)
//	widget := yeoulgio.New(terminal, view.Options{}, window.Invalidate)
//	terminal.Start(yeoul.Command{}) // The user's shell. Or terminal.Write what comes over SSH, with OnData for the way back.
//	...
//	widget.Layout(gtx)
package gio

import (
	"image"
	"image/color"
	"io"
	"runtime"
	"strings"
	"time"

	"gioui.org/f32"
	"gioui.org/io/clipboard"
	"gioui.org/io/event"
	"gioui.org/io/key"
	"gioui.org/io/pointer"
	"gioui.org/io/semantic"
	"gioui.org/io/transfer"
	"gioui.org/layout"
	"gioui.org/op"
	"gioui.org/op/clip"
	"gioui.org/op/paint"
	"github.com/midagedev/yeoul/go"
	"github.com/midagedev/yeoul/go/view"
)

// Terminal is the widget. As many columns and rows as fit are in it.
type Terminal struct {
	// OnLink gets a hyperlink that was clicked with Ctrl, or Command on a Mac. A program chose it: look at it before you open it.
	OnLink func(link string)

	view    *view.View
	rows    []row
	size    image.Point
	scale   float32
	started bool
	button  yeoul.MouseButton

	// What an input method has in its field is the only source of text: `sent` is the part that the program has.
	field, sent []rune
	composed    key.Range
	selected    key.Range
	told        told
	label       string
	read        uint64
	drop        bool // The next text is of a key that was sent already.
}

type row struct {
	image   paint.ImageOp
	version uint64
}

type told struct {
	snippet   key.Snippet
	selection key.SelectionCmd
}

var nothing = key.Range{Start: -1, End: -1}

// New shows a terminal. invalidate is that of the window. The widget doesn't close the terminal.
func New(terminal *yeoul.Terminal, options view.Options, invalidate func()) *Terminal {
	t := &Terminal{view: view.New(terminal, options), button: yeoul.NoButton, composed: nothing}
	t.view.OnChange = invalidate
	return t
}

// View is what draws it, for the theme, the size of the text and the selection.
func (t *Terminal) View() *view.View { return t.view }

// Focus gives it the keyboard.
func (t *Terminal) Focus(gtx layout.Context) { gtx.Execute(key.FocusCmd{Tag: t}) }

// Layout handles what happened, and draws. It takes all the room that there is. The first one takes the keyboard.
func (t *Terminal) Layout(gtx layout.Context) layout.Dimensions {
	size := gtx.Constraints.Max
	if size != t.size || gtx.Metric.PxPerSp != t.scale {
		t.size, t.scale = size, gtx.Metric.PxPerSp
		t.view.Resize(size.X, size.Y, t.scale)
	}
	if !t.started {
		t.started = true
		t.Focus(gtx)
	}
	t.events(gtx)
	if !t.view.Frame() {
		gtx.Execute(op.InvalidateCmd{At: gtx.Now.Add(8 * time.Millisecond)})
	}
	t.tell(gtx)

	defer clip.Rect{Max: size}.Push(gtx.Ops).Pop()
	event.Op(gtx.Ops, t)
	semantic.LabelOp(t.text()).Add(gtx.Ops)
	key.InputHintOp{Tag: t, Hint: key.HintAny}.Add(gtx.Ops)
	if !t.view.Terminal().Info().Mouse {
		pointer.CursorText.Add(gtx.Ops)
	}
	rgb := t.view.Background()
	paint.Fill(gtx.Ops, color.NRGBA{R: uint8(rgb >> 16), G: uint8(rgb >> 8), B: uint8(rgb), A: 255})
	if len(t.rows) != t.view.Rows() {
		t.rows = make([]row, t.view.Rows())
	}
	_, height := t.view.CellSize()
	for at := range t.rows {
		picture, version := t.view.Row(at)
		if picture == nil {
			continue
		}
		one := &t.rows[at]
		if one.version != version {
			one.version, one.image = version, paint.NewImageOp(picture)
			one.image.Filter = paint.FilterNearest
		}
		place := op.Offset(image.Pt(0, at*height)).Push(gtx.Ops)
		area := clip.Rect{Max: picture.Rect.Max}.Push(gtx.Ops)
		one.image.Add(gtx.Ops)
		paint.PaintOp{}.Add(gtx.Ops)
		area.Pop()
		place.Pop()
	}
	return layout.Dimensions{Size: size}
}

// text is what a screen reader reads: the rows on the screen, asked for again only when one of them changed.
func (t *Terminal) text() string {
	drawn := uint64(len(t.rows))
	for at := range t.view.Rows() {
		_, version := t.view.Row(at)
		drawn = drawn*1099511628211 + version
	}
	if drawn != t.read || t.label == "" {
		t.read, t.label = drawn, "terminal\n"+strings.TrimRight(t.view.Terminal().Text(), "\n ")
	}
	return t.label
}

const everything = key.ModCtrl | key.ModCommand | key.ModShift | key.ModAlt | key.ModSuper

var special = map[key.Name][2]string{
	key.NameLeftArrow: {"ArrowLeft"}, key.NameRightArrow: {"ArrowRight"}, key.NameUpArrow: {"ArrowUp"}, key.NameDownArrow: {"ArrowDown"},
	key.NameReturn: {"Enter"}, key.NameEnter: {"Enter", "NumpadEnter"}, key.NameEscape: {"Escape"}, key.NameHome: {"Home"}, key.NameEnd: {"End"},
	key.NameDeleteBackward: {"Backspace"}, key.NameDeleteForward: {"Delete"}, key.NamePageUp: {"PageUp"}, key.NamePageDown: {"PageDown"},
	key.NameTab: {"Tab"}, key.NameSpace: {" ", "Space"}, key.NameCtrl: {"Control", "ControlLeft"}, key.NameShift: {"Shift", "ShiftLeft"},
	key.NameAlt: {"Alt", "AltLeft"}, key.NameSuper: {"Meta", "MetaLeft"}, key.NameCommand: {"Meta", "MetaLeft"},
}

func names(name key.Name) yeoul.Key {
	if both, ok := special[name]; ok {
		if both[1] == "" {
			both[1] = both[0]
		}
		return yeoul.Key{Key: both[0], Code: both[1]}
	}
	text := string(name)
	switch {
	case len(text) == 1 && text[0] >= 'A' && text[0] <= 'Z':
		return yeoul.Key{Key: strings.ToLower(text), Code: "Key" + text}
	case len(text) == 1 && text[0] >= '0' && text[0] <= '9':
		return yeoul.Key{Key: text, Code: "Digit" + text}
	}
	return yeoul.Key{Key: text, Code: text}
}

func modifiers(of key.Modifiers) (all yeoul.Modifiers) {
	for theirs, ours := range map[key.Modifiers]yeoul.Modifiers{key.ModShift: yeoul.Shift, key.ModCtrl: yeoul.Ctrl, key.ModAlt: yeoul.Alt,
		key.ModCommand: yeoul.Meta, key.ModSuper: yeoul.Meta} {
		if of.Contain(theirs) {
			all |= ours
		}
	}
	return
}

func (t *Terminal) events(gtx layout.Context) {
	filters := []event.Filter{
		key.FocusFilter{Target: t},
		transfer.TargetFilter{Target: t, Type: "application/text"},
		pointer.Filter{Target: t, Kinds: pointer.Press | pointer.Release | pointer.Move | pointer.Drag | pointer.Scroll | pointer.Cancel,
			ScrollY: pointer.ScrollRange{Min: -1 << 20, Max: 1 << 20}},
		key.Filter{Focus: t, Optional: everything},
	}
	// Those that would move the focus have to be named.
	for name := range special {
		filters = append(filters, key.Filter{Focus: t, Name: name, Optional: everything})
	}
	for {
		next, ok := gtx.Event(filters...)
		if !ok {
			break
		}
		switch e := next.(type) {
		case key.FocusEvent:
			t.settle()
			t.view.Focus(e.Focus)
			if e.Focus {
				gtx.Execute(key.SoftKeyboardCmd{Show: true})
			}
		case key.EditEvent:
			if t.drop {
				t.drop = false
				continue
			}
			from, to := t.within(e.Range)
			t.field = append(append(append([]rune{}, t.field[:from]...), []rune(e.Text)...), t.field[to:]...)
			end := from + len([]rune(e.Text))
			t.selected = key.Range{Start: end, End: end}
		case key.CompositionEvent:
			t.composed = key.Range(e)
		case key.SelectionEvent:
			t.selected = key.Range(e)
		case key.SnippetEvent:
			t.told.snippet = key.Snippet{Range: nothing}
		case key.Event:
			t.key(gtx, e)
		case transfer.DataEvent:
			data := e.Open()
			text, err := io.ReadAll(io.LimitReader(data, 64<<20))
			data.Close()
			if err == nil {
				t.view.Paste(string(text))
			}
		case pointer.Event:
			t.mouse(gtx, e)
		}
	}
	t.sync()
}

func (t *Terminal) within(of key.Range) (from, to int) {
	if from, to = of.Start, of.End; from > to {
		from, to = to, from
	}
	from = min(max(from, 0), len(t.field))
	return from, min(max(to, from), len(t.field))
}

// parts are what is typed for good, and what is still being composed.
func (t *Terminal) parts() (done []rune, draft string) {
	if t.composed.Start < 0 || t.composed.Start == t.composed.End {
		return t.field, ""
	}
	from, to := t.within(t.composed)
	return append(append([]rune{}, t.field[:from]...), t.field[to:]...), string(t.field[from:to])
}

// sync sends what is new in the field, with a DEL for each character that is gone.
func (t *Terminal) sync() {
	done, draft := t.parts()
	same := 0
	for same < len(done) && same < len(t.sent) && done[same] == t.sent[same] {
		same++
	}
	if text := strings.Repeat("\x7f", len(t.sent)-same) + string(done[same:]); text != "" {
		t.view.Text(text)
	}
	t.sent = append([]rune{}, done...)
	t.view.Draft(draft)
	if draft == "" && len(t.field) > 256 {
		t.clear()
	}
}

func (t *Terminal) clear() {
	t.field, t.sent, t.composed, t.selected = nil, nil, nothing, key.Range{}
	t.view.Draft("")
}

// settle sends what is being composed as it is: whoever typed it saw it, and takes it for typed.
func (t *Terminal) settle() {
	t.composed = nothing
	t.sync()
	t.clear()
}

// tell has the input method know what is in the field, and where the cursor is.
func (t *Terminal) tell(gtx layout.Context) {
	snippet := key.Snippet{Range: key.Range{End: len(t.field)}, Text: string(t.field)}
	if snippet != t.told.snippet {
		t.told.snippet = snippet
		gtx.Execute(key.SnippetCmd{Tag: t, Snippet: snippet})
	}
	at := t.view.Cursor()
	height := float32(at.Dy())
	selection := key.SelectionCmd{Tag: t, Range: t.selected, Caret: key.Caret{
		Pos: f32.Pt(float32(at.Min.X), float32(at.Min.Y)+height*0.8), Ascent: height * 0.8, Descent: height * 0.2}}
	if selection != t.told.selection {
		t.told.selection = selection
		gtx.Execute(selection)
	}
}

func (t *Terminal) key(gtx layout.Context, e key.Event) {
	one := names(e.Name)
	one.Modifiers = modifiers(e.Modifiers)
	mac := runtime.GOOS == "darwin"
	if e.State == key.Release {
		one.Event = yeoul.KeyUp
		t.view.Key(one)
		return
	}
	if clip := key.ModCtrl | key.ModShift; mac && e.Modifiers == key.ModCommand || !mac && e.Modifiers == clip {
		switch e.Name {
		case "C":
			t.Copy(gtx)
			return
		case "V":
			t.Paste(gtx)
			return
		}
	}
	data, types := t.view.Terminal().Encode(one)
	if types || len(data) == 0 {
		t.drop = false
		return
	}
	if len(one.Key) > 1 {
		t.settle()
	} else if mac {
		// Its text came before it.
		done, _ := t.parts()
		t.sent = append([]rune{}, done...)
	} else {
		t.drop = true
	}
	t.view.Key(one)
}

// Copy puts what is selected on the clipboard.
func (t *Terminal) Copy(gtx layout.Context) {
	if text := t.view.Selected(); text != "" {
		gtx.Execute(clipboard.WriteCmd{Type: "application/text", Data: io.NopCloser(strings.NewReader(text))})
	}
}

// Paste types what is on the clipboard.
func (t *Terminal) Paste(gtx layout.Context) { gtx.Execute(clipboard.ReadCmd{Tag: t}) }

func (t *Terminal) mouse(gtx layout.Context, e pointer.Event) {
	held := modifiers(e.Modifiers)
	x, y := e.Position.X, e.Position.Y
	switch e.Kind {
	case pointer.Press:
		t.settle()
		t.Focus(gtx)
		command := key.ModCtrl
		if runtime.GOOS == "darwin" {
			command = key.ModCommand
		}
		if link := t.view.LinkAt(x, y); link != "" && t.OnLink != nil && e.Modifiers == command {
			t.OnLink(link)
			return
		}
		switch {
		case e.Buttons.Contain(pointer.ButtonSecondary):
			t.button = yeoul.RightButton
		case e.Buttons.Contain(pointer.ButtonTertiary):
			t.button = yeoul.MiddleButton
		default:
			t.button = yeoul.LeftButton
		}
		t.view.Mouse(yeoul.MouseDown, t.button, x, y, held)
	case pointer.Release, pointer.Cancel:
		t.view.Mouse(yeoul.MouseUp, t.button, x, y, held)
		t.button = yeoul.NoButton
	case pointer.Move, pointer.Drag:
		t.view.Mouse(yeoul.MouseMove, t.button, x, y, held)
	case pointer.Scroll:
		t.view.Wheel(e.Scroll.Y, x, y, held)
	}
}
