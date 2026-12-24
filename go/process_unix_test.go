//go:build darwin || linux

package yeoul

import (
	"strings"
	"testing"
)

func TestAProgram(t *testing.T) {
	terminal := New(40, 5, 0)
	defer terminal.Close()
	process, err := terminal.Start(Command{Args: []string{"/bin/sh", "-c", `stty size; read line; echo "got $line $WHAT"; exit 3`}, Env: []string{"WHAT=물"}, Dir: "/"})
	if err != nil {
		t.Fatal(err)
	}
	process.Write([]byte("여울\r"))
	if status := process.Wait(); status != 3 {
		t.Fatal(status)
	}
	if text := terminal.Text(); !strings.Contains(text, "5 40") || !strings.Contains(text, "got 여울 물") {
		t.Fatalf("%q", text)
	}
	if _, err := process.Write([]byte("late")); err == nil {
		t.Fatal("it took input after its end")
	}
	if _, err := terminal.Start(Command{Args: []string{"/nowhere/nothing"}}); err == nil {
		t.Fatal("it started nothing")
	}
}
