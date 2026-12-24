package charm

import (
	"fmt"
	"image/color"
	"io"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"

	tea "charm.land/bubbletea/v2"
	uv "github.com/charmbracelet/ultraviolet"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/vt"
	"github.com/midagedev/yeoul/go"
)

// asks asks everything that Bubble Tea can, and keeps the answers.
type asks struct {
	mutex   *sync.Mutex
	answers map[string]string
}

func (m asks) Init() tea.Cmd {
	return tea.Batch(tea.RequestBackgroundColor, tea.RequestForegroundColor, tea.RequestCursorColor, tea.RequestCursorPosition, tea.RequestTerminalVersion,
		tea.RequestImageSupport, tea.RequestNotificationSupport, tea.RequestProgramStatusSupport, tea.RequestCapability("RGB"), tea.RequestCapability("Tc"))
}

func (m asks) Update(msg tea.Msg) (tea.Model, tea.Cmd) {
	m.mutex.Lock()
	m.answers[fmt.Sprintf("%T", msg)] += fmt.Sprintf("%+v ", msg)
	m.mutex.Unlock()
	return m, nil
}

func (m asks) View() tea.View {
	view := tea.NewView("여울")
	view.AltScreen, view.ReportFocus, view.MouseMode = true, true, tea.MouseModeAllMotion
	view.KeyboardEnhancements = tea.KeyboardEnhancements{ReportEventTypes: true, ReportAlternateKeys: true, ReportAllKeysAsEscapeCodes: true, ReportAssociatedText: true}
	return view
}

func TestWhatBubbleTeaAsks(t *testing.T) {
	terminal := yeoul.New(80, 24, 0)
	defer terminal.Close()
	terminal.SetTheme(yeoul.DefaultTheme)
	terminal.SetPictures(1<<20, 9, 18)
	m := asks{&sync.Mutex{}, map[string]string{}}
	program := NewProgram(terminal, m)
	go func() {
		time.Sleep(time.Second)
		for _, key := range []yeoul.Key{{Key: "A", Code: "KeyA", Modifiers: yeoul.Shift}, {Key: "Enter", Code: "Enter", Modifiers: yeoul.Shift},
			{Key: "i", Code: "KeyI", Modifiers: yeoul.Ctrl}, {Key: "a", Code: "KeyA", Event: yeoul.KeyUp}} {
			data, _ := terminal.Encode(key)
			terminal.Send(data)
		}
		terminal.Send(terminal.EncodeMouse(yeoul.MouseDown, yeoul.LeftButton, 4, 2, yeoul.Ctrl))
		terminal.Send(terminal.EncodeFocus(false))
		terminal.Send(terminal.EncodePaste("한 줄\n두 줄"))
		terminal.Resize(70, 20)
		time.Sleep(200 * time.Millisecond)
		program.Quit()
	}()
	if _, err := program.Run(); err != nil {
		t.Fatal(err)
	}
	for kind, want := range map[string]string{
		"tea.BackgroundColorMsg": "#101214 ", "tea.ForegroundColorMsg": "#d8dbe2 ", "tea.CursorColorMsg": "#e8eaf0 ",
		"tea.ModeReportMsg": "{Mode:2026 Value:2} {Mode:2027 Value:2} ", "tea.KeyboardEnhancementsMsg": "{Flags:31} ",
		// A terminal that knows Kitty's graphics gets Sixel all the same: Bubble Tea has a list of names.
		"tea.ImageSupportMsg": "{Protocol:Sixel CellWidth:9 CellHeight:18} ",
		"tea.KeyReleaseMsg":   "a ", "tea.MouseClickMsg": "ctrl+left ", "tea.BlurMsg": "{} ", "tea.PasteMsg": "한 줄\r두 줄 ",
		"tea.WindowSizeMsg": "{Width:80 Height:24} {Width:70 Height:20} ",
	} {
		if got := m.answers[kind]; got != want {
			t.Errorf("%s: %q", kind, got)
		}
	}
	// The report of a cursor in the first row is also F3, so there is one more.
	if got := m.answers["tea.KeyPressMsg"]; !strings.HasSuffix(got, "A shift+enter ctrl+i ") {
		t.Errorf("%q", got)
	}
	if got := m.answers["tea.TerminalVersionMsg"]; !strings.Contains(got, "yeoul") {
		t.Errorf("%q", got)
	}
	if got := m.answers["tea.CapabilityMsg"]; !strings.Contains(got, "RGB=8/8/8") || !strings.Contains(got, "Tc") {
		t.Errorf("%q", got)
	}
}

// TestTheExamples runs programs in a folder, and compares their screens with those in Charm's emulator, which gets the same bytes.
func TestTheExamples(t *testing.T) {
	folder := os.Getenv("YEOUL_PROGRAMS")
	if folder == "" {
		t.Skip("no programs: see programs.sh")
	}
	programs, _ := filepath.Glob(filepath.Join(folder, "*"))
	if len(programs) < 60 {
		t.Fatalf("only %d programs in %s", len(programs), folder)
	}
	for _, path := range programs {
		t.Run(filepath.Base(path), func(t *testing.T) {
			t.Parallel()
			terminal := yeoul.New(80, 24, 0)
			defer terminal.Close()
			terminal.SetTheme(yeoul.DefaultTheme)
			theirs := vt.NewEmulator(80, 24)
			go func() { // It waits until somebody reads its answers.
				bytes := make([]byte, 4096)
				for {
					if _, err := theirs.Read(bytes); err != nil {
						return
					}
				}
			}()
			defer theirs.Close()
			var gate sync.Mutex
			process, err := yeoul.StartProcess(yeoul.Command{Args: []string{path}, Dir: "/", Env: []string{"HOME=/var/empty"}}, 80, 24, both{&gate, terminal, theirs})
			if err != nil {
				t.Fatal(err)
			}
			terminal.OnData = func(data []byte) { process.Write(data) }
			compare := func(when string) {
				// The same bytes for both: stop in between two writes.
				gate.Lock()
				defer gate.Unlock()
				ours, other := cells(terminal), theirCells(theirs)
				for row := range ours {
					for col := range ours[row] {
						if ours[row][col] != other[row][col] {
							t.Errorf("%s, row %d, column %d: %q, but %q in theirs\n%s\n%s", when, row, col, ours[row][col], other[row][col],
								strings.Join(ours[row], ""), strings.Join(other[row], ""))
							break
						}
					}
				}
			}
			time.Sleep(1500 * time.Millisecond)
			compare("start")
			for _, event := range []yeoul.MouseEvent{yeoul.MouseMove, yeoul.MouseDown, yeoul.MouseUp} {
				process.Write(terminal.EncodeMouse(event, yeoul.LeftButton, 30, 10, 0))
			}
			time.Sleep(200 * time.Millisecond)
			compare("after a click")
			process.Write([]byte("j\x1b[B\r"))
			time.Sleep(500 * time.Millisecond)
			compare("after keys")
			process.HangUp()
			process.Wait()
		})
	}
}

// cells has the text of each cell, with its attributes and colours.
func cells(terminal *yeoul.Terminal) (all [][]string) {
	var row yeoul.Row
	for at := 0; terminal.Read(at, &row); at++ {
		line := []string{}
		run := 0
		for col := range row.Cells {
			for int(row.Runs[run].End) <= col {
				run++
			}
			if row.Cells[col]&yeoul.Continuation != 0 {
				line = append(line, "")
				continue
			}
			line = append(line, row.Text(col)+look(row.Runs[run]))
		}
		all = append(all, line)
	}
	return
}

func look(run yeoul.Run) string {
	color := func(value uint32) string {
		switch value >> 24 {
		case 0:
			return "-"
		case 1:
			return fmt.Sprint(value & 0xff)
		}
		return fmt.Sprintf("#%06x", value&0xffffff)
	}
	// Bits that both have.
	names := []struct {
		bit  uint32
		name string
	}{{yeoul.Bold, "b"}, {yeoul.Dim, "d"}, {yeoul.Italic, "i"}, {yeoul.Inverse, "r"}, {yeoul.Strikethrough, "s"}, {yeoul.Blink, "k"}, {yeoul.Hidden, "h"}}
	marks := ""
	for _, one := range names {
		if run.Attributes&one.bit != 0 {
			marks += one.name
		}
	}
	if run.Attributes&(yeoul.Underline|yeoul.DoubleUnderline|yeoul.CurlyUnderline|yeoul.DottedUnderline|yeoul.DashedUnderline) != 0 {
		marks += "u"
	}
	if marks == "" && run.Foreground == 0 && run.Background == 0 {
		return ""
	}
	return "‹" + marks + " " + color(run.Foreground) + " " + color(run.Background) + "›"
}

func theirCells(emulator *vt.Emulator) (all [][]string) {
	value := func(c color.Color) uint32 {
		switch c := c.(type) {
		case nil:
			return 0
		case ansi.BasicColor:
			return 1<<24 | uint32(c)
		case ansi.IndexedColor:
			return 1<<24 | uint32(c)
		}
		r, g, b, _ := c.RGBA()
		return 2<<24 | r>>8<<16 | g>>8<<8 | b>>8
	}
	bits := map[uint8]uint32{uv.AttrBold: yeoul.Bold, uv.AttrFaint: yeoul.Dim, uv.AttrItalic: yeoul.Italic, uv.AttrReverse: yeoul.Inverse,
		uv.AttrStrikethrough: yeoul.Strikethrough, uv.AttrBlink: yeoul.Blink, uv.AttrConceal: yeoul.Hidden}
	for y := range emulator.Height() {
		line := make([]string, emulator.Width())
		for x := range line {
			cell := emulator.CellAt(x, y)
			if cell == nil {
				line[x] = " "
				continue
			}
			run := yeoul.Run{Foreground: value(cell.Style.Fg), Background: value(cell.Style.Bg)}
			for theirs, ours := range bits {
				if cell.Style.Attrs&theirs != 0 {
					run.Attributes |= ours
				}
			}
			if cell.Style.Underline != 0 {
				run.Attributes |= yeoul.Underline
			}
			content := cell.Content
			if content == "" && cell.Width == 1 {
				content = " "
			}
			line[x] = content + look(run)
		}
		all = append(all, line)
	}
	return
}

type both struct {
	gate         *sync.Mutex
	ours, theirs io.Writer
}

func (w both) Write(data []byte) (int, error) {
	w.gate.Lock()
	defer w.gate.Unlock()
	w.theirs.Write(data)
	return w.ours.Write(data)
}
