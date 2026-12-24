package view

import (
	"image"
	"math"
	"strings"

	"github.com/midagedev/yeoul/go"
)

const underlines = yeoul.Underline | yeoul.DoubleUnderline | yeoul.CurlyUnderline | yeoul.DottedUnderline | yeoul.DashedUnderline

// fill fills a rectangle with a colour 0xRRGGBB.
func fill(to *image.RGBA, left, top, right, bottom int, rgb, alpha uint32) {
	left, top, right, bottom = max(left, 0), max(top, 0), min(right, to.Rect.Dx()), min(bottom, to.Rect.Dy())
	if left >= right || top >= bottom || alpha == 0 {
		return
	}
	red, green, blue := rgb>>16&0xff, rgb>>8&0xff, rgb&0xff
	if alpha < 255 {
		for y := top; y < bottom; y++ {
			for x := left; x < right; x++ {
				blend(to.Pix[y*to.Stride+x*4:], red, green, blue, alpha)
			}
		}
		return
	}
	first := to.Pix[top*to.Stride+left*4 : top*to.Stride+right*4]
	first[0], first[1], first[2], first[3] = byte(red), byte(green), byte(blue), 255
	for done := 4; done < len(first); done *= 2 {
		copy(first[done:], first[:done])
	}
	for y := top + 1; y < bottom; y++ {
		copy(to.Pix[y*to.Stride+left*4:], first)
	}
}

func (v *View) resolve(value, otherwise uint32) uint32 {
	switch value >> 24 {
	case 0:
		return otherwise
	case 1:
		return v.palette[value&0xff]
	}
	return value & 0xffffff
}

func (v *View) front(run yeoul.Run) uint32 {
	value := run.Foreground
	// Bold text in one of the first eight colours has always been bright.
	if run.Attributes&yeoul.Bold != 0 && value>>24 == 1 && value&0xff < 8 {
		value += 8
	}
	return v.resolve(value, v.palette[256])
}

func (v *View) paper(run yeoul.Run) uint32 {
	if run.Attributes&yeoul.Inverse != 0 {
		return v.front(run)
	}
	return v.resolve(run.Background, v.palette[257])
}

func (v *View) ink(run yeoul.Run) uint32 {
	ink := v.front(run)
	if run.Attributes&yeoul.Inverse != 0 {
		ink = v.resolve(run.Background, v.palette[257])
	}
	if run.Attributes&yeoul.Dim == 0 {
		return ink
	}
	return ink>>1&0x7f7f7f + v.paper(run)>>1&0x7f7f7f
}

// placeholder is a character of kitty that isn't drawn: the terminal has a part of a picture for its cell.
const placeholder = "\U0010eeee"

// text draws the characters of some columns.
func (v *View) text(to *image.RGBA, row *yeoul.Row, start, end int, ink, attributes uint32) {
	style := uint8(attributes & yeoul.Bold)
	if attributes&yeoul.Italic != 0 {
		style |= 2
	}
	f := v.fonts
	for col := start; col < end; col++ {
		cell := row.Cells[col]
		if cell == ' ' || cell&yeoul.Continuation != 0 {
			continue
		}
		key := glyphKey{character: cell.Rune(), style: style, columns: 1}
		if cell&yeoul.Wide != 0 {
			key.columns = 2
		}
		if cell&yeoul.Cluster != 0 {
			key.character, key.cluster = 0, row.Text(col)
			if strings.HasPrefix(key.cluster, placeholder) {
				continue
			}
		} else if string(key.character) == placeholder {
			continue
		} else if key.character >= 0x2500 {
			parts, known := v.boxes[key.character]
			if !known {
				if drawn, ok := v.terminal.Box(key.character, f.width, f.height, max(1, int(math.Round(float64(f.size)/14)))); ok {
					parts = append([]yeoul.Part{}, drawn...)
				}
				v.boxes[key.character] = parts
			}
			if parts != nil {
				for _, part := range parts {
					x := col * f.width
					fill(to, x+int(part.Left), int(part.Top), x+int(part.Right), int(part.Bottom), ink, part.Alpha)
				}
				continue
			}
		}
		f.glyph(key).draw(to, col*f.width, ink)
	}
}

// decorate draws the lines of some columns.
func (v *View) decorate(to *image.RGBA, start, end int, run yeoul.Run, ink uint32) {
	if run.Attributes&(underlines|yeoul.Strikethrough|yeoul.Overline) == 0 {
		return
	}
	f := v.fonts
	thick := max(1, int(math.Round(float64(f.height)/16)))
	left, right := start*f.width, end*f.width
	if run.Attributes&yeoul.Strikethrough != 0 {
		y := f.baseline - int(math.Round(float64(f.height)*0.22))
		fill(to, left, y, right, y+thick, ink, 255)
	}
	if run.Attributes&yeoul.Overline != 0 {
		fill(to, left, 0, right, thick, ink, 255)
	}
	color := v.resolve(run.Underline, ink)
	y := min(f.baseline+thick+thick/2, f.height-thick)
	switch {
	case run.Attributes&yeoul.CurlyUnderline != 0:
		middle, high := float64(min(y+thick/2, f.height-2*thick)), float64(thick)
		for x := left; x < right; x++ {
			center := middle - high*math.Sin(float64(x)/float64(f.width)*2*math.Pi)
			top, bottom := center-float64(thick)/2, center+float64(thick)/2
			for pixel := int(math.Floor(top)); float64(pixel) < bottom; pixel++ {
				cover := math.Min(bottom, float64(pixel+1)) - math.Max(top, float64(pixel))
				fill(to, x, pixel, x+1, pixel+1, color, uint32(cover*255))
			}
		}
	case run.Attributes&(yeoul.DottedUnderline|yeoul.DashedUnderline) != 0:
		step := thick
		if run.Attributes&yeoul.DashedUnderline != 0 {
			step = 3 * thick
		}
		for x := left; x < right; x += 2 * step {
			fill(to, x, y, min(x+step, right), y+thick, color, 255)
		}
	case run.Attributes&underlines != 0:
		fill(to, left, y, right, y+thick, color, 255)
		if run.Attributes&yeoul.DoubleUnderline != 0 {
			fill(to, left, y-2*thick, right, y-thick, color, 255)
		}
	}
}

// paint draws a row with all that is on it.
func (v *View) paint(to *image.RGBA, at int, row *yeoul.Row, on extras) {
	f := v.fonts
	fill(to, 0, 0, to.Rect.Dx(), to.Rect.Dy(), v.palette[257], 255)
	v.pictures(to, at, true)
	start := 0
	for _, run := range row.Runs {
		if paper := v.paper(run); paper != v.palette[257] {
			fill(to, start*f.width, 0, int(run.End)*f.width, f.height, paper, 255)
		}
		start = int(run.End)
	}
	start = 0
	for _, run := range row.Runs {
		ink := v.ink(run)
		if run.Attributes&yeoul.Hidden == 0 {
			v.text(to, row, start, int(run.End), ink, run.Attributes)
		}
		v.decorate(to, start, int(run.End), run, ink)
		start = int(run.End)
	}
	v.pictures(to, at, false)
	if on.to > on.from {
		fill(to, on.from*f.width, 0, on.to*f.width, f.height, v.theme.Selection, 0x8c)
	}
	if on.draft != "" {
		v.draw(to, on.draft, on.cursor)
	} else if on.cursor >= 0 {
		v.cursor(to, row, on)
	}
}

func (v *View) cursor(to *image.RGBA, row *yeoul.Row, on extras) {
	f := v.fonts
	end := on.cursor + 1
	if on.cursor < len(row.Cells) && row.Cells[on.cursor]&yeoul.Wide != 0 {
		end++
	}
	left, right, thin, color := on.cursor*f.width, end*f.width, max(1, int(math.Round(float64(v.scale)*1.5))), v.palette[258]
	switch {
	case !on.focused:
		line := max(1, int(v.scale))
		fill(to, left, 0, right, line, color, 255)
		fill(to, left, f.height-line, right, f.height, color, 255)
		fill(to, left, 0, left+line, f.height, color, 255)
		fill(to, right-line, 0, right, f.height, color, 255)
	case on.shape == yeoul.CursorUnderline:
		fill(to, left, f.height-thin, right, f.height, color, 255)
	case on.shape == yeoul.CursorBar:
		fill(to, left, 0, left+thin, f.height, color, 255)
	default:
		fill(to, left, 0, right, f.height, color, 255)
		if on.cursor < len(row.Cells) {
			at := 0
			for at+1 < len(row.Runs) && int(row.Runs[at].End) <= on.cursor {
				at++
			}
			v.text(to, row, on.cursor, on.cursor+1, v.palette[257], row.Runs[at].Attributes)
		}
	}
}

// draw shows what an input method is composing, over the cells from a column on.
func (v *View) draw(to *image.RGBA, draft string, col int) {
	f := v.fonts
	for _, character := range draft {
		columns := columnsOf(character)
		if (col+columns)*f.width > to.Rect.Dx() {
			break
		}
		fill(to, col*f.width, 0, (col+columns)*f.width, f.height, v.palette[257], 255)
		f.glyph(glyphKey{character: character, columns: uint8(columns)}).draw(to, col*f.width, v.palette[256])
		fill(to, col*f.width, f.height-max(1, int(v.scale)), (col+columns)*f.width, f.height, v.palette[256], 255)
		col += columns
	}
	fill(to, col*f.width, 0, col*f.width+max(1, int(math.Round(float64(v.scale)*1.5))), f.height, v.palette[258], 255)
}
