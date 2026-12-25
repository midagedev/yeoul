// Package view shows a terminal in any toolkit that can put images on a screen: it draws the rows, and takes keys, text, and the mouse. The
// widgets for Fyne and Gio are thin layers over it.
//
// A toolkit tells it its size with Resize, and what a person does. When OnChange was called, and at most once for each frame of the screen, it
// calls Frame, and puts the image of each row whose version is another one where it belongs. All sizes are in pixels of the screen. But for
// what OnChange does, all is for one goroutine.
package view

import (
	"image"
	"strings"
	"time"
	"unicode"

	"github.com/go-text/typesetting/font"
	"github.com/midagedev/yeoul/go"
)

// Options are how it looks. What is zero has a default.
type Options struct {
	// Families are fonts to try first. The characters have to be of one width.
	Families []string
	// Fonts are the bytes of fonts that the app brings with it, for Families. A *bytes.Reader is one.
	Fonts []font.Resource
	// Size is that of the text, before it is multiplied with the scale of the screen. The default is 13.
	Size float32
	// LineHeight is 1 for lines as close as the font wants them. The default is 1.1.
	LineHeight float32
	Theme      *yeoul.Theme
	// OptionIsMeta has Option on a Mac act as Alt does elsewhere, instead of making other characters.
	OptionIsMeta bool
}

// View shows a terminal.
type View struct {
	// OnChange says that Frame has something to do. Any goroutine can call it, and often.
	OnChange func()

	terminal *yeoul.Terminal
	options  Options
	theme    yeoul.Theme
	scale    float32
	fonts    *fonts
	boxes    map[rune][]yeoul.Part
	palette  [259]uint32
	info     yeoul.Info
	lines    []line
	fresh    bool // All has to be drawn.
	waits    time.Time

	focused bool
	draft   string

	from, to         place // What is selected, both included, if `selects`.
	selects          bool
	anchorA, anchorB place // Where dragging began: a cell, a word or a line.
	drags            bool
	held             yeoul.MouseButton
	reported         [2]int
	rest             float32
	clicks           int
	clicked          time.Time
	clickedAt        place

	places  []yeoul.Place
	decoded map[uint32]*image.RGBA
}

type line struct {
	images  [2]*image.RGBA
	at      int
	version uint64
	on      extras
}

// extras is what is on a row but its text.
type extras struct {
	cursor   int // A column, or -1.
	shape    yeoul.CursorShape
	focused  bool
	from, to int
	draft    string
	pictures uint64
}

// place is a cell by the number of its row, so that it stays when output comes.
type place struct {
	row uint64
	col int
}

func (p place) before(other place) bool {
	return p.row < other.row || p.row == other.row && p.col < other.col
}

// New shows a terminal, and sets its OnChange.
func New(terminal *yeoul.Terminal, options Options) *View {
	if options.Size == 0 {
		options.Size = 13
	}
	if options.LineHeight == 0 {
		options.LineHeight = 1.1
	}
	if options.Theme == nil {
		options.Theme = &yeoul.DefaultTheme
	}
	v := &View{terminal: terminal, options: options, theme: *options.Theme, held: yeoul.NoButton, decoded: map[uint32]*image.RGBA{}}
	terminal.SetTheme(v.theme)
	v.setScale(1)
	terminal.OnChange = func() {
		if v.OnChange != nil {
			v.OnChange()
		}
	}
	return v
}

// Terminal is what it shows.
func (v *View) Terminal() *yeoul.Terminal { return v.terminal }

func (v *View) setScale(scale float32) {
	v.scale = scale
	v.fonts = newFonts(v.options.Fonts, v.options.Families, v.options.Size*scale, v.options.LineHeight)
	v.boxes = map[rune][]yeoul.Part{}
	v.fresh = true
	v.terminal.SetPictures(64<<20, v.fonts.width, v.fonts.height)
}

// SetSize changes the size of the text.
func (v *View) SetSize(size float32) {
	v.options.Size = min(max(size, 4), 200)
	v.setScale(v.scale)
	v.changed()
}

// SetTheme changes the colours.
func (v *View) SetTheme(theme yeoul.Theme) {
	v.theme = theme
	v.terminal.SetTheme(theme)
}

func (v *View) changed() {
	if v.OnChange != nil {
		v.OnChange()
	}
}

// CellSize is how many pixels a cell has.
func (v *View) CellSize() (width, height int) { return v.fonts.width, v.fonts.height }

// Resize has the terminal fill so many pixels, on a screen with `scale` pixels for each point.
func (v *View) Resize(width, height int, scale float32) {
	if scale > 0 && scale != v.scale {
		v.setScale(scale)
	}
	v.terminal.Resize(max(2, width/v.fonts.width), max(1, height/v.fonts.height))
}

// Frame draws what has changed since the last one. False says to call it again soon: a program is in the middle of drawing.
func (v *View) Frame() bool {
	now := time.Now()
	if !v.terminal.Look(!v.waits.IsZero() && now.Sub(v.waits) > time.Second) {
		if v.waits.IsZero() {
			v.waits = now
		}
		return false
	}
	v.waits = time.Time{}
	v.info = v.terminal.Info()
	if v.info.PaletteChanged || v.fresh {
		v.palette = v.terminal.Palette()
		v.fresh = true
	}
	if len(v.lines) != v.info.Rows {
		v.lines = make([]line, v.info.Rows)
		v.fresh = true
	}
	v.places = v.terminal.Pictures()
	v.forget()
	size := image.Rect(0, 0, v.info.Cols*v.fonts.width, v.fonts.height)
	var row yeoul.Row
	for at := range v.lines {
		if !v.terminal.Row(at, &row) {
			break
		}
		line, on := &v.lines[at], v.extras(at)
		if !v.fresh && !row.Changed && on == line.on && line.version > 0 && line.images[line.at].Rect == size {
			continue
		}
		// The toolkit may still have the last one.
		line.at ^= 1
		if line.images[line.at] == nil || line.images[line.at].Rect != size {
			line.images[line.at] = image.NewRGBA(size)
		}
		v.paint(line.images[line.at], at, &row, on)
		line.version++
		line.on = on
	}
	v.fresh = false
	v.terminal.Drawn()
	return true
}

// Rows is how many rows there are to show.
func (v *View) Rows() int { return len(v.lines) }

// Row is the image of a row. It stays as it is until the version is two higher.
func (v *View) Row(at int) (picture *image.RGBA, version uint64) {
	line := &v.lines[at]
	return line.images[line.at], line.version
}

// Background is the colour for what no row covers.
func (v *View) Background() uint32 { return v.palette[257] }

// Image is the whole view as one image.
func (v *View) Image() *image.RGBA {
	all := image.NewRGBA(image.Rect(0, 0, v.info.Cols*v.fonts.width, len(v.lines)*v.fonts.height))
	for at := range v.lines {
		if one, _ := v.Row(at); one != nil {
			copy(all.Pix[at*v.fonts.height*all.Stride:], one.Pix)
		}
	}
	return all
}

func (v *View) extras(at int) extras {
	on := extras{cursor: -1, pictures: v.picturesOn(at)}
	if at == v.info.CursorRow && (v.info.CursorVisible || v.draft != "") {
		on.cursor, on.shape, on.focused, on.draft = v.info.CursorCol, v.info.CursorShape, v.focused, v.draft
	}
	if row := v.top() + uint64(at); v.selects && row >= v.from.row && row <= v.to.row {
		on.to = v.info.Cols
		if row == v.from.row {
			on.from = v.from.col
		}
		if row == v.to.row {
			on.to = v.to.col + 1
		}
	}
	return on
}

// screen is the number of the first row of the screen, and top that of the first one in view.
func (v *View) screen() uint64 { return v.info.FirstRow + uint64(v.info.History) }
func (v *View) top() uint64    { return v.screen() - uint64(min(v.info.FrameOffset, v.info.History)) }

// Cursor is where the cursor is, for the windows of input methods.
func (v *View) Cursor() image.Rectangle {
	corner := image.Pt(v.info.CursorCol*v.fonts.width, v.info.CursorRow*v.fonts.height)
	return image.Rectangle{Min: corner, Max: corner.Add(image.Pt(v.fonts.width, v.fonts.height))}
}

// What a person types.

// typed is for what a person typed: then the newest output is what they want to see.
func (v *View) typed(data []byte) {
	if len(data) == 0 {
		return
	}
	v.Unselect()
	if v.terminal.Info().Offset > 0 {
		v.terminal.ScrollTo(0)
	}
	v.terminal.Send(data)
}

// Key is for each key that goes down, repeats or goes up. If it gives true the key is for the text that the toolkit makes of it: give that to
// Text. Otherwise there must be none.
func (v *View) Key(key yeoul.Key) (types bool) {
	key.OptionIsMeta = v.options.OptionIsMeta
	data, types := v.terminal.Encode(key)
	if key.Event == yeoul.KeyUp {
		v.terminal.Send(data)
	} else {
		v.typed(data)
	}
	return types
}

// Text is for text that was typed, or that an input method made.
func (v *View) Text(text string) {
	v.typed([]byte(strings.ReplaceAll(strings.ReplaceAll(text, "\r\n", "\r"), "\n", "\r")))
}

// Draft is what an input method is composing: it is shown at the cursor, and not sent.
func (v *View) Draft(text string) {
	if v.draft != text {
		v.draft = text
		v.changed()
	}
}

// Paste is for text from the clipboard.
func (v *View) Paste(text string) { v.typed(v.terminal.EncodePaste(text)) }

// Focus says whether it has the keyboard.
func (v *View) Focus(focused bool) {
	if v.focused != focused {
		v.focused = focused
		v.terminal.Send(v.terminal.EncodeFocus(focused))
		v.changed()
	}
}

// The mouse.

// cell is the one at a pixel, or the next one to it.
func (v *View) cell(x, y float32) (col, row int) {
	col, row = int(x)/v.fonts.width, int(y)/v.fonts.height
	return min(max(col, 0), max(v.info.Cols-1, 0)), min(max(row, 0), max(len(v.lines)-1, 0))
}

// Mouse is for a button that goes down or up, and for each move. It is for the program if that asked for the mouse and Shift isn't held, and
// else it selects: with two clicks words, and with three lines.
func (v *View) Mouse(event yeoul.MouseEvent, button yeoul.MouseButton, x, y float32, held yeoul.Modifiers) {
	col, row := v.cell(x, y)
	at := place{v.top() + uint64(row), col}
	switch {
	case event == yeoul.MouseDown && v.info.Mouse && held&yeoul.Shift == 0:
		v.Unselect()
		v.held, v.reported = button, [2]int{col, row}
		v.terminal.Send(v.terminal.EncodeMouse(event, button, col, row, held))
	case event == yeoul.MouseDown && button == yeoul.LeftButton:
		now := time.Now()
		if v.clicks < 3 && now.Sub(v.clicked) < 400*time.Millisecond && v.clickedAt == at {
			v.clicks++
		} else {
			v.clicks = 1
		}
		v.clicked, v.clickedAt, v.drags = now, at, true
		v.anchorA, v.anchorB = v.around(at)
		if v.clicks > 1 {
			v.selectFrom(v.anchorA, v.anchorB)
		} else {
			v.Unselect()
		}
	case event == yeoul.MouseMove && v.drags:
		from, to := v.around(at)
		if v.clicks == 1 && at == v.anchorA && !v.selects {
			return
		}
		if v.anchorA.before(from) {
			from = v.anchorA
		}
		if to.before(v.anchorB) {
			to = v.anchorB
		}
		v.selectFrom(from, to)
	case event == yeoul.MouseMove:
		if cell := [2]int{col, row}; v.reported != cell && v.info.Mouse {
			v.reported = cell
			v.terminal.Send(v.terminal.EncodeMouse(event, v.held, col, row, held))
		}
	case event == yeoul.MouseUp && v.drags:
		v.drags = false
	case event == yeoul.MouseUp && v.held != yeoul.NoButton:
		v.held = yeoul.NoButton
		v.terminal.Send(v.terminal.EncodeMouse(event, button, col, row, held))
	}
}

// Wheel turns the wheel by so many pixels, down if positive.
func (v *View) Wheel(pixels, x, y float32, held yeoul.Modifiers) {
	v.rest += pixels / float32(v.fonts.height)
	rows := int(v.rest)
	if rows == 0 {
		return
	}
	v.rest -= float32(rows)
	col, row := v.cell(x, y)
	v.terminal.Send(v.terminal.Wheel(rows, col, row, held))
}

// LinkAt is where the hyperlink at a pixel goes, or nothing. A program chose it: look at it before you open it.
func (v *View) LinkAt(x, y float32) string {
	col, row := v.cell(x, y)
	return v.terminal.LinkAt(int(int64(v.top()+uint64(row))-int64(v.screen())), col)
}

// Selecting.

// around is the cell, word or line at a place, by the number of clicks.
func (v *View) around(at place) (from, to place) {
	screen := v.screen()
	line := int(int64(at.row) - int64(screen))
	cells, ok := yeoul.Range{FromLine: line, FromCol: at.col, ToLine: line, ToCol: at.col}, true
	var row yeoul.Row
	switch {
	case v.clicks == 3:
		cells, ok = v.terminal.LineAt(line)
	case v.clicks == 2:
		cells, ok = v.terminal.WordAt(line, at.col)
	case v.terminal.Read(line, &row) && at.col < len(row.Cells):
		// No half of a wide character.
		if row.Cells[at.col]&yeoul.Continuation != 0 {
			cells.FromCol = max(at.col-1, 0)
		} else if row.Cells[at.col]&yeoul.Wide != 0 {
			cells.ToCol++
		}
	}
	if !ok {
		return at, at
	}
	return places(cells, screen)
}

func places(cells yeoul.Range, screen uint64) (from, to place) {
	return place{uint64(int64(screen) + int64(cells.FromLine)), cells.FromCol}, place{uint64(int64(screen) + int64(cells.ToLine)), cells.ToCol}
}

// Find selects the next place of a text and moves the view there: an older one unless told otherwise, and on from the other end after the
// last one. While more is typed the place stays, if it still is one. It gives false if there is none.
func (v *View) Find(text string, options yeoul.FindOptions) bool {
	screen := v.screen()
	var now *yeoul.Range
	if v.selects {
		line := func(at place) int { return int(int64(at.row) - int64(screen)) }
		now = &yeoul.Range{FromLine: line(v.from), FromCol: v.from.col, ToLine: line(v.to), ToCol: v.to.col}
	}
	found, ok := v.terminal.Find(text, options, now)
	if ok {
		v.terminal.Reveal(found.FromLine)
		v.selectFrom(places(found, screen))
	}
	return ok
}

func (v *View) selectFrom(from, to place) {
	if !v.selects || v.from != from || v.to != to {
		v.selects, v.from, v.to = true, from, to
		v.changed()
	}
}

// Unselect takes the selection back.
func (v *View) Unselect() {
	if v.selects {
		v.selects = false
		v.changed()
	}
}

// Selected is the text that is selected, or nothing.
func (v *View) Selected() string {
	if !v.selects {
		return ""
	}
	screen := int64(v.screen())
	return v.terminal.TextBetween(int(int64(v.from.row)-screen), v.from.col, int(int64(v.to.row)-screen), v.to.col)
}

// columnsOf is a guess that does for what input methods compose.
func columnsOf(character rune) int {
	if character >= 0x1100 && unicode.In(character, unicode.Hangul, unicode.Han, unicode.Hiragana, unicode.Katakana) || character >= 0xff01 && character <= 0xff60 {
		return 2
	}
	return 1
}
