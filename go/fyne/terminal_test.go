package fyne

import (
	"testing"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/driver/desktop"
	"fyne.io/fyne/v2/test"
	"github.com/midagedev/yeoul/go"
	"github.com/midagedev/yeoul/go/view"
)

func show(t *testing.T) (*yeoul.Terminal, *Terminal, fyne.Window, *string) {
	test.NewTempApp(t)
	terminal := yeoul.New(80, 24, 100)
	t.Cleanup(func() { terminal.Close() })
	sent := new(string)
	terminal.OnData = func(data []byte) { *sent += string(data) }
	widget := New(terminal, view.Options{})
	window := test.NewTempWindow(t, widget)
	window.SetPadded(false)
	window.Resize(fyne.NewSize(400, 200))
	window.Canvas().Focus(widget)
	return terminal, widget, window, sent
}

func TestItFitsAndDraws(t *testing.T) {
	terminal, widget, window, _ := show(t)
	width, height := widget.View().CellSize()
	if info := terminal.Info(); info.Cols != 400/width || info.Rows != 200/height {
		t.Fatal(info.Cols, info.Rows, width, height)
	}
	terminal.Write([]byte("\x1b[?25l\x1b[48;2;200;0;0m  "))
	widget.Refresh()
	picture := window.Canvas().Capture()
	if r, g, b, _ := picture.At(width, height/2).RGBA(); r>>8 != 200 || g != 0 || b != 0 {
		t.Fatal(r>>8, g>>8, b>>8)
	}
}

func TestKeys(t *testing.T) {
	terminal, widget, _, sent := show(t)
	widget.TypedKey(&fyne.KeyEvent{Name: fyne.KeyA})
	widget.TypedRune('a')
	widget.TypedShortcut(&desktop.CustomShortcut{KeyName: fyne.KeyD, Modifier: fyne.KeyModifierControl})
	widget.TypedRune('∂')
	widget.KeyUp(&fyne.KeyEvent{Name: fyne.KeyD})
	// Enter ends what an input method composes: the syllable comes after the key, and has to be sent before it.
	widget.KeyDown(&fyne.KeyEvent{Name: fyne.KeyReturn})
	widget.after = &yeoul.Key{Key: "Enter", Code: "Enter"}
	widget.TypedRune('울')
	widget.flush()
	if *sent != "a\x04울\r" {
		t.Fatalf("%q", *sent)
	}
	terminal.Write([]byte("\x1b[?1000h\x1b[?1006h"))
	widget.Refresh()
	*sent = ""
	widget.MouseDown(&desktop.MouseEvent{Button: desktop.MouseButtonPrimary})
	widget.MouseUp(&desktop.MouseEvent{Button: desktop.MouseButtonPrimary})
	if *sent != "\x1b[<0;1;1M\x1b[<0;1;1m" {
		t.Fatalf("%q", *sent)
	}
}
