package view

import (
	"bytes"
	"image"
	"image/color"
	"image/draw"
	"io"
	"log"
	"math"
	"unicode"

	"github.com/go-text/render"
	"github.com/go-text/typesetting/di"
	"github.com/go-text/typesetting/font"
	"github.com/go-text/typesetting/fontscan"
	"github.com/go-text/typesetting/language"
	"github.com/go-text/typesetting/shaping"
	"golang.org/x/image/font/gofont/gomono"
	"golang.org/x/image/math/fixed"
)

// families are tried in this order after those that the app wants. Each system has some of them.
var families = []string{
	"Menlo", "Cascadia Mono", "Consolas", "DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono", fontscan.Monospace, "Go Mono",
	"Apple SD Gothic Neo", "Hiragino Sans", "PingFang SC", "Malgun Gothic", "Yu Gothic", "Microsoft YaHei",
	"Noto Sans Mono CJK KR", "Noto Sans CJK KR", "Noto Sans CJK JP", "NanumGothicCoding", "NanumGothic",
	"Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", "Apple Symbols", "Segoe UI Symbol",
}

// fonts finds and draws characters. A cell is where the grid says it is, whatever the advance of the font that has the character.
type fonts struct {
	found                   *fontscan.FontMap
	shaper                  shaping.HarfbuzzShaper
	families                []string
	size                    float32 // In pixels.
	width, height, baseline int
	glyphs                  map[glyphKey]glyph
}

type glyphKey struct {
	character rune
	cluster   string
	style     uint8 // Bit 0 is bold, bit 1 is italic.
	columns   uint8
}

// glyph is drawn from so many pixels to the left of its cell on.
type glyph struct {
	left   int
	mask   *image.Alpha
	colors *image.RGBA // If it has its own colours.
}

func newFonts(own []font.Resource, wanted []string, size, lineHeight float32) *fonts {
	f := &fonts{size: size, glyphs: map[glyphKey]glyph{}, found: fontscan.NewFontMap(log.New(io.Discard, "", 0))}
	for at, one := range own {
		if faces, err := font.ParseTTC(one); err == nil {
			for index, face := range faces {
				f.found.AddFace(face, fontscan.Location{File: "own", Index: uint16(at), Instance: uint16(index)}, face.Describe())
			}
		}
	}
	// The first time that an app does it it looks through all fonts of the system. If that fails there is still the next one.
	f.found.UseSystemFonts("")
	f.found.AddFont(bytes.NewReader(gomono.TTF), "gomono", "Go Mono")
	f.families = append(append([]string{}, wanted...), families...)
	run := f.shape("M", f.face('M', 0), size)
	f.width = max(1, int(math.Round(float64(run.Advance)/64)))
	ascent, descent := float64(run.LineBounds.Ascent)/64, float64(-run.LineBounds.Descent)/64
	f.height = max(1, int(math.Ceil((ascent+descent)*float64(lineHeight))))
	f.baseline = int(math.Round((float64(f.height)-ascent-descent)/2 + ascent))
	return f
}

func (f *fonts) face(character rune, style uint8) *font.Face {
	aspect := font.Aspect{Style: font.StyleNormal, Weight: font.WeightNormal, Stretch: font.StretchNormal}
	if style&1 != 0 {
		aspect.Weight = font.WeightBold
	}
	if style&2 != 0 {
		aspect.Style = font.StyleItalic
	}
	f.found.SetQuery(fontscan.Query{Families: f.families, Aspect: aspect})
	f.found.SetScript(language.LookupScript(character))
	return f.found.ResolveFace(character)
}

func (f *fonts) shape(text string, face *font.Face, size float32) shaping.Output {
	runes := []rune(text)
	return f.shaper.Shape(shaping.Input{
		Text: runes, RunEnd: len(runes), Direction: di.DirectionLTR, Face: face, Size: fixed.Int26_6(size * 64),
		Script: language.LookupScript(runes[0]), Language: language.NewLanguage("en"),
	})
}

// glyph draws a character, or takes it from those that were drawn.
func (f *fonts) glyph(key glyphKey) glyph {
	if one, ok := f.glyphs[key]; ok {
		return one
	}
	// A program can print very many.
	if len(f.glyphs) > 20_000 {
		clear(f.glyphs)
	}
	text, first := key.cluster, key.character
	if text == "" {
		text = string(key.character)
	} else {
		first = []rune(text)[0]
	}
	face := f.face(first, key.style)
	if face == nil {
		return glyph{}
	}
	room := float32(int(key.columns) * f.width)
	size := f.size
	run := f.shape(text, face, size)
	// Another font's advance is a different one.
	if wide := float32(run.Advance) / 64; wide > room*1.05 {
		size *= room / wide
		run = f.shape(text, face, size)
	}
	left := f.width / 2
	at := left + int(math.Round(float64(room-float32(run.Advance)/64)/2))
	picture := image.NewRGBA(image.Rect(0, 0, int(room)+2*left, f.height))
	painter := render.Renderer{FontSize: size, PixScale: 1, Color: color.White}
	painter.DrawShapedRunAt(run, picture, at, f.baseline)
	one := glyph{left: left}
	for _, part := range run.Glyphs {
		if _, outline := face.GlyphData(part.GlyphID).(font.GlyphOutline); !outline && !unicode.IsSpace(first) {
			one.colors = picture
		}
	}
	if one.colors == nil {
		one.mask = image.NewAlpha(picture.Rect)
		for at := range one.mask.Pix {
			one.mask.Pix[at] = picture.Pix[at*4+3]
		}
	}
	f.glyphs[key] = one
	return one
}

// draw puts a glyph onto a picture that has nothing transparent.
func (g glyph) draw(to *image.RGBA, x int, ink uint32) {
	x -= g.left
	if g.colors != nil {
		draw.Draw(to, g.colors.Rect.Add(image.Pt(x, 0)), g.colors, image.Point{}, draw.Over)
		return
	}
	if g.mask == nil {
		return
	}
	red, green, blue := ink>>16&0xff, ink>>8&0xff, ink&0xff
	from, end := max(0, -x), min(g.mask.Rect.Dx(), to.Rect.Dx()-x)
	for y := range min(g.mask.Rect.Dy(), to.Rect.Dy()) {
		line := g.mask.Pix[y*g.mask.Stride:]
		for col := from; col < end; col++ {
			if alpha := uint32(line[col]); alpha != 0 {
				blend(to.Pix[y*to.Stride+(x+col)*4:], red, green, blue, alpha)
			}
		}
	}
}

func blend(pixel []byte, red, green, blue, alpha uint32) {
	_ = pixel[3]
	rest := 255 - alpha
	pixel[0] = byte((red*alpha + uint32(pixel[0])*rest + 127) / 255)
	pixel[1] = byte((green*alpha + uint32(pixel[1])*rest + 127) / 255)
	pixel[2] = byte((blue*alpha + uint32(pixel[2])*rest + 127) / 255)
}
