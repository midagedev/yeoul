package yeoul

import (
	"strings"
	"testing"
)

func TestTheScreen(t *testing.T) {
	terminal := New(20, 3, 100)
	defer terminal.Close()
	var sent, title string
	bells := 0
	terminal.OnData = func(data []byte) { sent += string(data) }
	terminal.OnTitle = func(to string) { title = to }
	terminal.OnBell = func() { bells++ }
	terminal.Write([]byte("\x1b]2;여울\x07\x1b[1;31mred\x1b[0m 여울 e\u0301\x1b[c\x07"))
	if terminal.Text() != "red 여울 e\u0301\n\n\n" || title != "여울" || !strings.HasPrefix(sent, "\x1b[?") || bells != 1 {
		t.Fatalf("%q %q %q %d", terminal.Text(), title, sent, bells)
	}
	var row Row
	if !terminal.Look(false) || !terminal.Row(0, &row) || !row.Changed || row.Cells[4]&Wide == 0 || row.Cells[5]&Continuation == 0 {
		t.Fatalf("%+v", row)
	}
	if run := row.Runs[0]; run.End != 3 || run.Foreground != 1<<24|1 || run.Attributes != Bold {
		t.Fatalf("%+v", run)
	}
	terminal.Drawn()
	terminal.Look(false)
	if terminal.Row(0, &row); row.Changed || terminal.Row(3, &row) || terminal.Row(-1, &row) {
		t.Fatal("rows")
	}
	if got := terminal.TextBetween(0, 0, 0, 7); got != "red 여울" {
		t.Fatalf("%q", got)
	}
}

func TestKeysAndPaste(t *testing.T) {
	terminal := New(20, 3, 0)
	defer terminal.Close()
	if data, types := terminal.Encode(Key{Key: "ArrowUp", Code: "ArrowUp", Modifiers: Ctrl}); string(data) != "\x1b[1;5A" || types {
		t.Fatalf("%q", data)
	}
	if data, types := terminal.Encode(Key{Key: "a", Code: "KeyA"}); len(data) != 0 || !types {
		t.Fatalf("%q", data)
	}
	terminal.Write([]byte("\x1b[?2004h\x1b[?1000h\x1b[?1006h"))
	if data := terminal.EncodePaste("a\nb"); string(data) != "\x1b[200~a\rb\x1b[201~" {
		t.Fatalf("%q", data)
	}
	if data := terminal.EncodeMouse(MouseDown, LeftButton, 2, 1, 0); string(data) != "\x1b[<0;3;2M" || !terminal.Info().Mouse {
		t.Fatalf("%q", data)
	}
}

func TestAClosedOneDoesNothing(t *testing.T) {
	terminal := New(20, 3, 0)
	terminal.Close()
	terminal.Close()
	terminal.Write([]byte("a"))
	terminal.Resize(10, 10)
	if terminal.Text() != "" || terminal.Look(true) {
		t.Fatal("it did something")
	}
}

func BenchmarkWrite(b *testing.B) {
	terminal := New(120, 40, 10_000)
	defer terminal.Close()
	chunk := []byte(strings.Repeat("The quick brown fox jumps over the lazy dog 0123456789 again\r\n", 1040))
	b.SetBytes(int64(len(chunk)))
	for b.Loop() {
		terminal.Write(chunk)
	}
}

// Go moves a stack that gets too small, and ends the program if it finds a pointer there that can't be one, such as 1 for an empty list.
func TestEmptyListsAreNoPointers(t *testing.T) {
	terminal := New(300, 2, 0)
	defer terminal.Close()
	terminal.Write([]byte("no marks"))
	terminal.Look(true)
	for _, use := range []func(){
		func() { terminal.Row(0, new(Row)) },
		func() { terminal.Read(1, new(Row)) },
		func() { terminal.EncodeFocus(true) },
		func() {
			if parts, ok := terminal.Box(0x2800, 8, 16, 1); !ok || len(parts) != 0 { // A braille pattern without dots.
				t.Error(parts, ok)
			}
		},
	} {
		// At some depth the stack is too small just there.
		for depth := range 1500 {
			done := make(chan bool)
			go func() { defer close(done); at(depth, use) }()
			<-done
		}
	}
}

//go:noinline
func at(depth int, use func()) int {
	if depth == 0 {
		use()
		return 0
	}
	return at(depth-1, use) + 1
}
