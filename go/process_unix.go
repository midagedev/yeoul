//go:build darwin || linux

package yeoul

/*
#include <stdlib.h>
#include "yeoul.h"
*/
import "C"

import (
	"fmt"
	"io"
	"sync"
	"syscall"
	"unsafe"
)

// Process is a program on a terminal of this machine. On macOS and Linux.
type Process struct {
	mutex  sync.RWMutex
	pty    *C.yeoul_pty
	done   chan struct{}
	status int
}

func list(texts []string) (**C.char, func()) {
	all := make([]*C.char, len(texts)+1)
	for at, one := range texts {
		all[at] = C.CString(one)
	}
	memory := C.malloc(C.size_t(len(all)) * C.size_t(unsafe.Sizeof(all[0])))
	copy(unsafe.Slice((**C.char)(memory), len(all)), all)
	return (**C.char)(memory), func() {
		for _, one := range all {
			C.free(unsafe.Pointer(one))
		}
		C.free(memory)
	}
}

// Start starts a program in this terminal: it shows what the program prints, and gives it what is typed. It sets OnData and OnResize.
func (t *Terminal) Start(command Command) (*Process, error) {
	info := t.Info()
	var process *Process
	ready := make(chan struct{})
	t.OnData = func(data []byte) {
		<-ready
		process.Write(data)
	}
	started, err := StartProcess(command, info.Cols, info.Rows, t)
	if err != nil {
		t.OnData = nil
		return nil, err
	}
	process, t.OnResize = started, started.Resize
	close(ready)
	return process, nil
}

// StartProcess starts a program on a terminal of such a size. What it prints goes to output, from one goroutine.
func StartProcess(command Command, cols, rows int, output io.Writer) (*Process, error) {
	args, freeArgs := list(command.Args)
	defer freeArgs()
	env, freeEnv := list(command.Env)
	defer freeEnv()
	var dir *C.char
	if command.Dir != "" {
		dir = C.CString(command.Dir)
		defer C.free(unsafe.Pointer(dir))
	}
	var number C.int32_t
	pty := C.yeoul_pty_new(args, env, dir, size(cols), size(rows), &number)
	if pty == nil {
		return nil, fmt.Errorf("can't start %q: %w", command.Args, syscall.Errno(number))
	}
	p := &Process{pty: pty, done: make(chan struct{})}
	go p.run(output)
	return p, nil
}

func (p *Process) run(to io.Writer) {
	bytes := make([]byte, 1<<16)
	for {
		count := int(C.yeoul_pty_read(p.pty, (*C.uint8_t)(unsafe.Pointer(&bytes[0])), C.size_t(len(bytes))))
		if count == 0 {
			break
		}
		to.Write(bytes[:count])
	}
	status := int(C.yeoul_pty_wait(p.pty))
	p.mutex.Lock()
	C.yeoul_pty_free(p.pty)
	p.pty, p.status = nil, status
	p.mutex.Unlock()
	close(p.done)
}

// with runs do unless the program has ended.
func (p *Process) with(do func()) bool {
	p.mutex.RLock()
	defer p.mutex.RUnlock()
	if p.pty != nil {
		do()
	}
	return p.pty != nil
}

// Write gives it input. It returns at once.
func (p *Process) Write(data []byte) (int, error) {
	if len(data) > 0 && !p.with(func() { C.yeoul_pty_write(p.pty, (*C.uint8_t)(unsafe.Pointer(&data[0])), C.size_t(len(data))) }) {
		return 0, io.ErrClosedPipe
	}
	return len(data), nil
}

// Resize tells it the size of its terminal.
func (p *Process) Resize(cols, rows int) {
	p.with(func() { C.yeoul_pty_resize(p.pty, size(cols), size(rows)) })
}

// HangUp tells it that its terminal is gone, as when a window closes.
func (p *Process) HangUp() { p.with(func() { C.yeoul_pty_hang_up(p.pty) }) }

// Wait waits for its end, and gives its status, or 128 and the number of the signal that ended it.
func (p *Process) Wait() int {
	<-p.done
	return p.status
}
