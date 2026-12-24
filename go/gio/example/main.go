// A shell in a window, or the program that is given.
package main

import (
	"log"
	"os"

	"gioui.org/app"
	"gioui.org/op"
	"gioui.org/unit"
	"github.com/midagedev/yeoul/go"
	yeoulgio "github.com/midagedev/yeoul/go/gio"
	"github.com/midagedev/yeoul/go/view"
)

func main() {
	go func() {
		if err := run(); err != nil {
			log.Fatal(err)
		}
		os.Exit(0)
	}()
	app.Main()
}

func run() error {
	window := new(app.Window)
	window.Option(app.Title("yeoul"), app.Size(unit.Dp(800), unit.Dp(500)))
	terminal := yeoul.New(80, 24, 10_000)
	defer terminal.Close()
	terminal.OnTitle = func(title string) { go window.Option(app.Title(title)) }
	widget := yeoulgio.New(terminal, view.Options{}, window.Invalidate)
	process, err := terminal.Start(yeoul.Command{Args: os.Args[1:]})
	if err != nil {
		return err
	}
	defer process.HangUp()
	go func() {
		process.Wait()
		os.Exit(0)
	}()
	var ops op.Ops
	for {
		switch e := window.Event().(type) {
		case app.DestroyEvent:
			return e.Err
		case app.FrameEvent:
			widget.Layout(app.NewContext(&ops, e))
			e.Frame(&ops)
		}
	}
}
