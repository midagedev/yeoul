// Package charm has the tests of yeoul with the libraries of Charm: what Bubble Tea asks a terminal, and whether its programs look the same here
// as in Charm's own emulator.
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
	reader, writer, _ := os.Pipe()
	defer reader.Close()
	defer writer.Close()
	terminal.OnData = func(data []byte) { writer.Write(data); t.Logf("answer %q", data) }
	m := asks{&sync.Mutex{}, map[string]string{}}
	program := tea.NewProgram(m, tea.WithInput(reader), tea.WithOutput(tee{t, terminal}), tea.WithWindowSize(80, 24), tea.WithEnvironment([]string{"TERM=xterm-256color", "COLORTERM=truecolor"}), tea.WithoutSignals())
	go func() {
		time.Sleep(time.Second)
		for _, key := range []yeoul.Key{{Key: "A", Code: "KeyA", Modifiers: yeoul.Shift}, {Key: "Enter", Code: "Enter", Modifiers: yeoul.Shift}, {Key: "i", Code: "KeyI", Modifiers: yeoul.Ctrl}, {Key: "a", Code: "KeyA", Event: yeoul.KeyUp}} {
			data, _ := terminal.Encode(key)
			writer.Write(data)
		}
		writer.Write(terminal.EncodeMouse(yeoul.MouseDown, yeoul.LeftButton, 4, 2, yeoul.Ctrl))
		writer.Write(terminal.EncodeFocus(false))
		writer.Write(terminal.EncodePaste("한 줄\n두 줄"))
		time.Sleep(time.Second)
		program.Quit()
	}()
	if _, err := program.Run(); err != nil {
		t.Fatal(err)
	}
	for kind, answer := range m.answers {
		t.Logf("%s: %s", kind, answer)
	}
}

type tee struct {
	t        *testing.T
	terminal *yeoul.Terminal
}

func (w tee) Write(data []byte) (int, error) {
	w.t.Logf("program %q", data)
	return w.terminal.Write(data)
}

// TestTheExamples runs programs in a folder, and compares their screens with those in Charm's emulator, which gets the same bytes.
func TestTheExamples(t *testing.T) {
	programs, _ := filepath.Glob(os.Getenv("YEOUL_PROGRAMS") + "/*")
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
