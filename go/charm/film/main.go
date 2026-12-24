// film PROGRAM OUT SECONDS [ACTION...] runs a program in the view, plays the mouse, and writes the frames, 20 a second, as OUT/0001.png and so
// on. An action is a time in seconds, what to do, and a cell: 1.5,down,20,5 or 2,move,40,9 or 3,up,40,9. The mouse goes from one to the next.
package main

import (
	"fmt"
	"image"
	"image/color"
	"image/draw"
	"image/png"
	"log"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/midagedev/yeoul/go"
	"github.com/midagedev/yeoul/go/view"
)

type action struct {
	time, x, y float64
	what       string
}

func main() {
	program, out := os.Args[1], os.Args[2]
	seconds, _ := strconv.ParseFloat(os.Args[3], 64)
	var actions []action
	for _, text := range os.Args[4:] {
		parts := strings.Split(text, ",")
		one := action{what: parts[1]}
		one.time, _ = strconv.ParseFloat(parts[0], 64)
		one.x, _ = strconv.ParseFloat(parts[2], 64)
		one.y, _ = strconv.ParseFloat(parts[3], 64)
		actions = append(actions, one)
	}
	if err := os.MkdirAll(out, 0o755); err != nil {
		log.Fatal(err)
	}
	const cols, rows = 92, 28
	terminal := yeoul.New(cols, rows, 0)
	v := view.New(terminal, view.Options{LineHeight: 1})
	v.Resize(1, 1, 2)
	width, height := v.CellSize()
	process, err := terminal.Start(yeoul.Command{Args: []string{program}, Dir: "/"})
	if err != nil {
		log.Fatal(err)
	}
	v.Resize(cols*width, rows*height, 2)
	v.Focus(true)
	start, next := time.Now(), 0
	x, y, button := 80.0, 24.0, yeoul.NoButton
	fromX, fromY, fromTime := x, y, 0.0
	var all sync.WaitGroup
	for frame := 1; float64(frame) <= seconds*20; frame++ {
		now := float64(frame) / 20
		time.Sleep(time.Until(start.Add(time.Duration(now * float64(time.Second)))))
		if next < len(actions) {
			to := actions[next]
			part := min(1, max(0, (now-fromTime)/(to.time-fromTime)))
			part = part * part * (3 - 2*part)
			x, y = fromX+(to.x-fromX)*part, fromY+(to.y-fromY)*part
			px, py := float32((x+0.5)*float64(width)), float32((y+0.5)*float64(height))
			v.Mouse(yeoul.MouseMove, button, px, py, 0)
			if part == 1 {
				switch to.what {
				case "down":
					button = yeoul.LeftButton
					v.Mouse(yeoul.MouseDown, button, px, py, 0)
				case "up":
					v.Mouse(yeoul.MouseUp, button, px, py, 0)
					button = yeoul.NoButton
				}
				fromX, fromY, fromTime = x, y, now
				next++
			}
		}
		v.Frame()
		picture := v.Image()
		if len(actions) > 0 {
			pointer(picture, int((x+0.5)*float64(width)), int((y+0.5)*float64(height)))
		}
		all.Add(1)
		go func() {
			defer all.Done()
			file, err := os.Create(filepath.Join(out, fmt.Sprintf("%04d.png", frame)))
			if err != nil {
				log.Fatal(err)
			}
			defer file.Close()
			(&png.Encoder{CompressionLevel: png.BestSpeed}).Encode(file, picture)
		}()
	}
	process.HangUp()
	all.Wait()
}

// pointer draws an arrow, as the system would.
func pointer(on *image.RGBA, x, y int) {
	shape := []string{
		"#", "##", "#.#", "#..#", "#...#", "#....#", "#.....#", "#......#", "#.......#", "#........#", "#.....#####", "#..#..#", "#.# #..#", "##  #..#", "#    #..#", "     #..#", "      ##",
	}
	for row, line := range shape {
		for col, pixel := range line {
			if pixel != ' ' {
				ink := color.Black
				if pixel == '.' {
					ink = color.White
				}
				draw.Draw(on, image.Rect(x+col*2, y+row*2, x+col*2+2, y+row*2+2), image.NewUniform(ink), image.Point{}, draw.Src)
			}
		}
	}
}
