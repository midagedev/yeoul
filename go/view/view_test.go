package view

import (
	"bytes"
	"fmt"
	"image/png"
	"os"
	"path/filepath"
	"testing"

	"github.com/midagedev/yeoul/go"
)

func show(t *testing.T, cols, rows int) (*yeoul.Terminal, *View, *string) {
	terminal := yeoul.New(cols, rows, 100)
	t.Cleanup(func() { terminal.Close() })
	sent := new(string)
	terminal.OnData = func(data []byte) { *sent += string(data) }
	v := New(terminal, Options{LineHeight: 1})
	v.Resize(1, 1, 2)
	width, height := v.CellSize()
	v.Resize(cols*width, rows*height, 2)
	return terminal, v, sent
}

func save(t *testing.T, v *View, name string) {
	if folder := os.Getenv("YEOUL_SHOTS"); folder != "" {
		file, err := os.Create(filepath.Join(folder, "go-"+name+".png"))
		if err != nil {
			t.Fatal(err)
		}
		defer file.Close()
		png.Encode(file, v.Image())
	}
}

func count(v *View, rgb uint32) (count int) {
	all := v.Image()
	for at := 0; at < len(all.Pix); at += 4 {
		if uint32(all.Pix[at])<<16|uint32(all.Pix[at+1])<<8|uint32(all.Pix[at+2]) == rgb {
			count++
		}
	}
	return
}

func TestTheScene(t *testing.T) {
	terminal, v, _ := show(t, 80, 24)
	scene, err := os.ReadFile("../../docs/scene/scene.ansi")
	if err != nil {
		t.Skip(err)
	}
	terminal.Write(scene)
	if !v.Frame() || v.Rows() != 24 {
		t.Fatal(v.Rows())
	}
	save(t, v, "scene")
}

func TestBlocksFillTheirCells(t *testing.T) {
	terminal, v, _ := show(t, 4, 2)
	terminal.Write([]byte("\x1b[?25l\x1b[38;2;0;220;0;48;2;200;0;0m▀▀▀▀\r\n▄▄▄▄"))
	v.Frame()
	all, upper, lower := v.Image(), count(v, 0x00dc00), count(v, 0xc80000)
	if upper+lower != all.Rect.Dx()*all.Rect.Dy() || max(upper-lower, lower-upper) > 2*all.Rect.Dx() {
		t.Fatal(upper, lower, all.Rect)
	}
}

func TestOnlyWhatChangedIsDrawn(t *testing.T) {
	terminal, v, _ := show(t, 20, 4)
	v.Frame()
	terminal.Write([]byte("\x1b[2;1Hnew"))
	v.Frame()
	for at, want := range []uint64{2, 2, 1, 1} { // The cursor left the first one.
		if _, version := v.Row(at); version != want {
			t.Fatal(at, version)
		}
	}
	// A frame that isn't complete stays away.
	terminal.Write([]byte("\x1b[?2026hhalf"))
	if v.Frame() {
		t.Fatal("it drew half a frame")
	}
}

func TestSelecting(t *testing.T) {
	terminal, v, _ := show(t, 20, 3)
	terminal.Write([]byte("one 여울 two\r\nmore"))
	v.Frame()
	width, height := v.CellSize()
	at := func(event yeoul.MouseEvent, col, row int) {
		v.Mouse(event, yeoul.LeftButton, float32(col*width+1), float32(row*height+1), 0)
	}
	at(yeoul.MouseDown, 1, 0)
	at(yeoul.MouseMove, 1, 1)
	at(yeoul.MouseUp, 1, 1)
	if v.Selected() != "ne 여울 two\nmo" {
		t.Fatalf("%q", v.Selected())
	}
	v.Frame()
	save(t, v, "selection")
	paper := yeoul.DefaultTheme.Background
	selected := v.Image()
	v.Unselect()
	v.Frame()
	if plain := v.Image(); count(v, paper) < plain.Rect.Dx()*plain.Rect.Dy()/2 || bytes.Equal(plain.Pix, selected.Pix) {
		t.Fatal("no selection to see")
	}
	at(yeoul.MouseDown, 5, 0)
	at(yeoul.MouseUp, 5, 0)
	at(yeoul.MouseDown, 5, 0)
	if v.Selected() != "여울" {
		t.Fatalf("%q", v.Selected())
	}
	v.Text("x")
	if v.Selected() != "" {
		t.Fatal("still selected")
	}
}

func TestTheMouseOfAProgram(t *testing.T) {
	terminal, v, sent := show(t, 20, 5)
	terminal.Write([]byte("\x1b[?1002h\x1b[?1006h"))
	v.Frame()
	width, height := v.CellSize()
	x, y := float32(2*width+1), float32(height+1)
	v.Mouse(yeoul.MouseDown, yeoul.LeftButton, x, y, 0)
	v.Mouse(yeoul.MouseMove, yeoul.LeftButton, x+1, y, 0)
	v.Mouse(yeoul.MouseMove, yeoul.LeftButton, x+float32(width), y, 0)
	v.Mouse(yeoul.MouseUp, yeoul.LeftButton, x+float32(width), y, 0)
	v.Wheel(float32(height), x, y, 0)
	if want := "\x1b[<0;3;2M\x1b[<32;4;2M\x1b[<0;4;2m\x1b[<65;3;2M"; *sent != want {
		t.Fatalf("%q", *sent)
	}
}

func TestAPicture(t *testing.T) {
	terminal, v, _ := show(t, 10, 5)
	// Two pixels, blue and green, over 2 columns and 2 rows.
	terminal.Write([]byte("\x1b[?25l\x1b[2;2H\x1b_Ga=T,f=24,s=2,v=1,c=2,r=2;AAD/AP8A\x1b\\"))
	v.Frame()
	save(t, v, "picture")
	if width, height := v.CellSize(); count(v, 0x0000ff) < width*height/2 || count(v, 0x00ff00) < width*height/2 {
		t.Fatal(count(v, 0x0000ff), count(v, 0x00ff00))
	}
}

func TestFinding(t *testing.T) {
	terminal, v, _ := show(t, 20, 5)
	for at := range 100 {
		fmt.Fprintf(terminal, "line %d\r\n", at)
	}
	v.Frame()
	if !v.Find("LINE 9", yeoul.FindOptions{}) || v.Selected() != "line 9" || terminal.Info().Offset != 0 {
		t.Fatalf("%q %d", v.Selected(), terminal.Info().Offset)
	}
	// The oldest one that begins so, which is far above.
	for range 10 {
		v.Find("line 9", yeoul.FindOptions{})
	}
	if offset := terminal.Info().Offset; offset < 50 {
		t.Fatal(offset)
	}
	if v.Find("LINE", yeoul.FindOptions{MatchCase: true}) || v.Find("nothing", yeoul.FindOptions{}) || !v.Find("line 9", yeoul.FindOptions{Forwards: true}) {
		t.Fatal(v.Selected())
	}
}

func TestWhatIsComposed(t *testing.T) {
	_, v, sent := show(t, 10, 2)
	v.Focus(true)
	v.Draft("하")
	v.Frame()
	save(t, v, "draft")
	if *sent != "" || count(v, 0xd8dbe2) == 0 {
		t.Fatalf("%q", *sent)
	}
	v.Draft("")
	v.Text("한\n")
	if *sent != "한\r" {
		t.Fatalf("%q", *sent)
	}
}

func BenchmarkFrame(b *testing.B) {
	terminal := yeoul.New(120, 40, 0)
	defer terminal.Close()
	v := New(terminal, Options{})
	v.Resize(1, 1, 2)
	width, height := v.CellSize()
	v.Resize(120*width, 40*height, 2)
	for b.Loop() {
		terminal.Write([]byte("\x1b[H\x1b[31mThe quick\x1b[0m brown fox jumps over the lazy dog. 여울은 빠르게 흐르는 물입니다 ▀▀▀▀\r\n"))
		v.fresh = true
		v.Frame()
	}
}

// Programs can place a picture with characters, which nobody should see where the picture is transparent.
func TestThePlaceholdersOfAPictureAreNotDrawn(t *testing.T) {
	terminal, v, _ := show(t, 6, 3)
	terminal.Write([]byte("\x1b[?25l\x1b_Ga=T,U=1,q=2,i=1,f=32,s=1,v=1,c=2,r=1;AAAAAA==\x1b\\\x1b[31m\U0010eeee\u0305\u0305\U0010eeee\x1b[m"))
	v.Frame()
	all := v.Image()
	if paper := count(v, v.Background()); paper != all.Rect.Dx()*all.Rect.Dy() {
		t.Fatal(paper, all.Rect)
	}
}
