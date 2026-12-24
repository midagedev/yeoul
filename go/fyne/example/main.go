// A shell in a window, or the program that is given.
package main

import (
	"log"
	"os"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/app"
	"github.com/midagedev/yeoul/go"
	yeoulfyne "github.com/midagedev/yeoul/go/fyne"
	"github.com/midagedev/yeoul/go/view"
)

func main() {
	window := app.New().NewWindow("yeoul")
	terminal := yeoul.New(80, 24, 10_000)
	defer terminal.Close()
	terminal.OnTitle = func(title string) { fyne.Do(func() { window.SetTitle(title) }) }
	widget := yeoulfyne.New(terminal, view.Options{})
	window.SetPadded(false)
	window.SetContent(widget)
	window.Resize(fyne.NewSize(800, 500))
	process, err := terminal.Start(yeoul.Command{Args: os.Args[1:]})
	if err != nil {
		log.Fatal(err)
	}
	go func() {
		process.Wait()
		fyne.Do(window.Close)
	}()
	window.Canvas().Focus(widget)
	window.ShowAndRun()
	process.HangUp()
}
