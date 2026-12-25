package gio

import (
	"image"
	"runtime"
	"strings"
	"testing"

	"gioui.org/f32"
	"gioui.org/io/event"
	"gioui.org/io/input"
	"gioui.org/io/key"
	"gioui.org/io/pointer"
	"gioui.org/layout"
	"gioui.org/op"
	"gioui.org/unit"
	"github.com/midagedev/yeoul/go"
	"github.com/midagedev/yeoul/go/view"
)

type screen struct {
	terminal *yeoul.Terminal
	widget   *Terminal
	router   input.Router
	ops      op.Ops
	sent     string
}

func (s *screen) frame(events ...event.Event) string {
	s.sent = ""
	s.router.Queue(events...)
	for range 2 {
		s.ops.Reset()
		s.widget.Layout(layout.Context{Ops: &s.ops, Source: s.router.Source(), Metric: unit.Metric{PxPerDp: 1, PxPerSp: 1},
			Constraints: layout.Exact(image.Pt(400, 200))})
		s.router.Frame(&s.ops)
	}
	return s.sent
}

func show(t *testing.T) *screen {
	s := &screen{terminal: yeoul.New(80, 24, 100)}
	t.Cleanup(func() { s.terminal.Close() })
	s.terminal.OnData = func(data []byte) { s.sent += string(data) }
	s.widget = New(s.terminal, view.Options{}, nil)
	s.frame()
	return s
}

func TestItFits(t *testing.T) {
	s := show(t)
	width, height := s.widget.View().CellSize()
	if info := s.terminal.Info(); info.Cols != 400/width || info.Rows != 200/height {
		t.Fatal(info.Cols, info.Rows)
	}
}

func TestScreenReadersGetTheText(t *testing.T) {
	s := show(t)
	for _, line := range []string{"여울 reads", "more"} {
		s.terminal.Write([]byte(line + "\r\n"))
		s.frame()
		found := false
		for _, node := range s.router.AppendSemantics(nil) {
			found = found || strings.HasPrefix(node.Desc.Label, "terminal\n") && strings.Contains(node.Desc.Label, line)
		}
		if !found {
			t.Fatalf("%q isn't in what a screen reader gets", line)
		}
	}
}

func TestKeys(t *testing.T) {
	s := show(t)
	if got := s.frame(key.EditEvent{Text: "a"}, key.Event{Name: "A", State: key.Press}); got != "a" {
		t.Fatalf("%q", got)
	}
	if got := s.frame(key.Event{Name: "C", Modifiers: key.ModCtrl, State: key.Press}, key.Event{Name: key.NameTab, State: key.Press},
		key.Event{Name: key.NameUpArrow, State: key.Press}); got != "\x03\t\x1b[A" {
		t.Fatalf("%q", got)
	}
}

// What macOS does for a syllable: each step replaces what is composed, and then says what that is.
func TestKorean(t *testing.T) {
	s := show(t)
	at := 0
	for _, draft := range []string{"ㅎ", "하", "한"} {
		end := at
		if draft != "ㅎ" {
			end++
		}
		if got := s.frame(key.EditEvent{Range: key.Range{Start: at, End: end}, Text: draft}, key.CompositionEvent{Start: at, End: at + 1},
			key.SelectionEvent{Start: at + 1, End: at + 1}); got != "" {
			t.Fatalf("%q was sent while it was composed", got)
		}
	}
	// Enter commits it and then is a key.
	if got := s.frame(key.EditEvent{Range: key.Range{Start: 0, End: 1}, Text: "한"}, key.CompositionEvent(nothing),
		key.Event{Name: key.NameReturn, State: key.Press}); got != "한\r" {
		t.Fatalf("%q", got)
	}
}

func TestAKeyThatIsSentAsSuchHasNoText(t *testing.T) {
	s := show(t)
	s.terminal.Write([]byte("\x1b[>31u"))
	text, press := key.EditEvent{Text: "a"}, key.Event{Name: "A", State: key.Press}
	events := []event.Event{press, text}
	if runtime.GOOS == "darwin" {
		events = []event.Event{text, press}
	}
	if got := s.frame(events...); got != "\x1b[97;;97u" && got != "\x1b[97u" {
		t.Fatalf("%q", got)
	}
}

func TestTheMouse(t *testing.T) {
	s := show(t)
	s.terminal.Write([]byte("\x1b[?1002h\x1b[?1006h"))
	s.frame()
	width, _ := s.widget.View().CellSize()
	press := pointer.Event{Kind: pointer.Press, Buttons: pointer.ButtonPrimary, Position: f32.Pt(1, 1)}
	move := pointer.Event{Kind: pointer.Move, Buttons: pointer.ButtonPrimary, Position: f32.Pt(float32(width)+1, 1)}
	up := pointer.Event{Kind: pointer.Release, Position: f32.Pt(float32(width)+1, 1)}
	if got := s.frame(press, move, up); got != "\x1b[<0;1;1M\x1b[<32;2;1M\x1b[<0;2;1m" {
		t.Fatalf("%q", got)
	}
}
