package yeoul

/*
#include "yeoul.h"
*/
import "C"

import "unsafe"

// PictureFormat is what the bytes of a picture are.
type PictureFormat uint32

const (
	RGB PictureFormat = iota
	RGBA
	PNG
	JPEG
	GIF
)

// Place is a place of a picture in view.
type Place struct {
	// Picture is its number, for [Terminal.Picture]. No other picture gets it.
	Picture       uint32
	Format        PictureFormat
	Width, Height int
	// Row counts from the top of the view.
	Row, Col, Rows, Cols int
	// Where the part shown is, and how large, in cells.
	X, Y, Across, Down float32
	// The part of the picture that is shown, in its pixels.
	SourceX, SourceY, SourceWidth, SourceHeight int
	// Z is below 0 for those behind the text.
	Z int
}

// SetPictures has the terminal keep up to so many bytes of pictures. Before that it knows none. Call SetCellSize too.
func (t *Terminal) SetPictures(limit, cellWidth, cellHeight int) {
	t.with(func() {
		C.yeoul_set_pictures(t.handle, C.uint32_t(max(limit, 0)), C.uint32_t(max(cellWidth, 0)), C.uint32_t(max(cellHeight, 0)))
	})
}

// Pictures lists the places of pictures in view, from the back to the front.
func (t *Terminal) Pictures() (places []Place) {
	t.with(func() {
		var out *C.yeoul_place
		count := int(C.yeoul_pictures(t.handle, &out))
		for _, p := range unsafe.Slice(out, count) {
			places = append(places, Place{
				Picture: uint32(p.picture), Format: PictureFormat(p.format), Width: int(p.width), Height: int(p.height),
				Row: int(p.row), Col: int(p.col), Rows: int(p.rows), Cols: int(p.cols), X: float32(p.x), Y: float32(p.y),
				Across: float32(p.across), Down: float32(p.down), SourceX: int(p.source_x), SourceY: int(p.source_y),
				SourceWidth: int(p.source_width), SourceHeight: int(p.source_height), Z: int(p.z),
			})
		}
	})
	return
}

// Picture gives the bytes of a picture, and nil if the terminal doesn't have it any more.
func (t *Terminal) Picture(number uint32) (data []byte) {
	t.with(func() {
		var out C.yeoul_text
		if C.yeoul_picture(t.handle, C.uint32_t(number), &out) != 0 {
			data = text(out)
		}
	})
	return
}
