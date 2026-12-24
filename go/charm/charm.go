// Package charm runs Bubble Tea programs in a yeoul terminal of the same process: a program for the terminal becomes one with a window, without
// a pseudoterminal, also on Windows.
package charm

import (
	"io"
	"sync"

	tea "charm.land/bubbletea/v2"
	"github.com/charmbracelet/colorprofile"
	"github.com/midagedev/yeoul/go"
)

// NewProgram makes a program that shows itself in a terminal, and gets the keys and the mouse from there. It sets OnData and OnResize. Run it on
// a goroutine of its own.
func NewProgram(terminal *yeoul.Terminal, model tea.Model, options ...tea.ProgramOption) *tea.Program {
	in := &input{}
	in.more.L = &in.mutex
	info := terminal.Info()
	program := tea.NewProgram(model, append([]tea.ProgramOption{
		tea.WithInput(in), tea.WithOutput(terminal), tea.WithWindowSize(info.Cols, info.Rows), tea.WithColorProfile(colorprofile.TrueColor),
		tea.WithEnvironment([]string{"TERM=xterm-256color", "COLORTERM=truecolor"}), tea.WithoutSignalHandler(),
	}, options...)...)
	terminal.OnData = in.add
	terminal.OnResize = func(cols, rows int) { go program.Send(tea.WindowSizeMsg{Width: cols, Height: rows}) }
	go func() {
		program.Wait()
		in.end()
	}()
	return program
}

// input keeps what was typed until the program reads it, so that nobody waits for the program.
type input struct {
	mutex sync.Mutex
	more  sync.Cond
	data  []byte
	ended bool
}

func (in *input) add(data []byte) {
	in.mutex.Lock()
	defer in.mutex.Unlock()
	in.data = append(in.data, data...)
	in.more.Signal()
}

func (in *input) end() {
	in.mutex.Lock()
	defer in.mutex.Unlock()
	in.ended = true
	in.more.Broadcast()
}

// Read is for the program.
func (in *input) Read(to []byte) (int, error) {
	in.mutex.Lock()
	defer in.mutex.Unlock()
	for len(in.data) == 0 && !in.ended {
		in.more.Wait()
	}
	if len(in.data) == 0 {
		return 0, io.EOF
	}
	count := copy(to, in.data)
	in.data = append(in.data[:0], in.data[count:]...)
	return count, nil
}
