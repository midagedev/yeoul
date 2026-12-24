package view

import (
	"bytes"
	"hash/maphash"
	"image"
	"image/draw"
	_ "image/gif" // Programs send these.
	_ "image/jpeg"
	_ "image/png"

	"github.com/midagedev/yeoul/go"
	scaled "golang.org/x/image/draw"
)

var seed = maphash.MakeSeed()

// picturesOn is another number if other pictures are on a row.
func (v *View) picturesOn(at int) (sum uint64) {
	for _, place := range v.places {
		if at >= place.Row && at < place.Row+place.Rows {
			sum = sum*31 + maphash.Comparable(seed, place)
		}
	}
	return
}

// forget drops the pictures that aren't in view.
func (v *View) forget() {
	for number := range v.decoded {
		used := false
		for _, place := range v.places {
			used = used || place.Picture == number
		}
		if !used {
			delete(v.decoded, number)
		}
	}
}

func (v *View) picture(place yeoul.Place) *image.RGBA {
	if one, known := v.decoded[place.Picture]; known {
		return one
	}
	data := v.terminal.Picture(place.Picture)
	bounds := image.Rect(0, 0, place.Width, place.Height)
	one := image.NewRGBA(bounds)
	switch pixels := place.Width * place.Height; {
	case place.Format == yeoul.RGB && len(data) >= pixels*3:
		for at := range pixels {
			copy(one.Pix[at*4:], data[at*3:at*3+3])
			one.Pix[at*4+3] = 255
		}
	case place.Format == yeoul.RGBA && len(data) >= pixels*4:
		draw.Draw(one, bounds, &image.NRGBA{Pix: data, Stride: place.Width * 4, Rect: bounds}, image.Point{}, draw.Src)
	default:
		// The engine knows the size from the header, and has a limit for it.
		config, _, err := image.DecodeConfig(bytes.NewReader(data))
		if err != nil || config.Width != place.Width || config.Height != place.Height {
			one = nil
			break
		}
		if other, _, err := image.Decode(bytes.NewReader(data)); err == nil {
			draw.Draw(one, bounds, other, other.Bounds().Min, draw.Src)
		}
	}
	v.decoded[place.Picture] = one
	return one
}

// pictures draws those on a row, either behind or before its text.
func (v *View) pictures(to *image.RGBA, at int, behind bool) {
	for _, place := range v.places {
		if (place.Z < 0) != behind || at < place.Row || at >= place.Row+place.Rows {
			continue
		}
		one := v.picture(place)
		if one == nil {
			continue
		}
		width, height := float32(v.fonts.width), float32(v.fonts.height)
		left, top := (float32(place.Col)+place.X)*width, (float32(place.Row-at)+place.Y)*height
		target := image.Rect(int(left+0.5), int(top+0.5), int(left+place.Across*width+0.5), int(top+place.Down*height+0.5))
		source := image.Rect(place.SourceX, place.SourceY, place.SourceX+place.SourceWidth, place.SourceY+place.SourceHeight).Intersect(one.Rect)
		if target.Size() == source.Size() {
			draw.Draw(to, target, one, source.Min, draw.Over)
		} else {
			scaled.ApproxBiLinear.Scale(to, target, one, source, draw.Over, nil)
		}
	}
}
