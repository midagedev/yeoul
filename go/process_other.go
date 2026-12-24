//go:build !darwin && !linux

package yeoul

import (
	"errors"
	"io"
)

// Process is a program on a terminal of this machine. On macOS and Linux: here there is none yet.
type Process struct{}

// Start gives [errors.ErrUnsupported] here.
func (t *Terminal) Start(Command) (*Process, error) { return nil, errors.ErrUnsupported }

// StartProcess gives [errors.ErrUnsupported] here.
func StartProcess(Command, int, int, io.Writer) (*Process, error) { return nil, errors.ErrUnsupported }

// Write gives it input.
func (p *Process) Write([]byte) (int, error) { return 0, io.ErrClosedPipe }

// Resize tells it the size of its terminal.
func (p *Process) Resize(cols, rows int) {}

// HangUp tells it that its terminal is gone, as when a window closes.
func (p *Process) HangUp() {}

// Wait waits for its end.
func (p *Process) Wait() int { return 0 }
