// The pictures that programs show (kitty's protocol, sixel, iTerm2's files). The engine knows where they are and has their
// bytes; the browser decodes them, which takes a while, so a picture is drawn some frames after its place is known.

import type { Place } from './engine'

/** A picture whose header says more pixels isn't decoded. */
const MOST_PIXELS = 40_000_000
/** Longer sides are made this small, which is more than a screen of a phone has. */
const LONGEST = 2048
/** The most pixels that decoded pictures have together, at 4 bytes each. */
const ROOM = 24_000_000

/** A picture to draw, and where. */
export interface Shown {
  place: Place
  bitmap: ImageBitmap
}

interface Decoded {
  /** Null while it is decoded, and for one that can't be. */
  bitmap: ImageBitmap | null
  gone: boolean
}

const TYPES = ['', '', 'image/png', 'image/jpeg', 'image/gif']

/** Its pixels, for those that are no file. */
function pixels({ format, width, height, data }: Place): ImageData {
  const out = new ImageData(width, height)
  if (format === 1) out.data.set(data.subarray(0, out.data.length))
  else {
    for (let from = 0, to = 0; to < out.data.length; from += 3, to += 4) {
      out.data[to] = data[from]!
      out.data[to + 1] = data[from + 1]!
      out.data[to + 2] = data[from + 2]!
      out.data[to + 3] = 255
    }
  }
  return out
}

/** The picture as a file that a page can show. It copies the bytes before it returns. */
export function toBlob(place: Place): Promise<Blob> {
  if (place.format >= 2) return Promise.resolve(new Blob([place.data.slice()], { type: TYPES[place.format] ?? '' }))
  const canvas = document.createElement('canvas')
  canvas.width = place.width
  canvas.height = place.height
  canvas.getContext('2d')!.putImageData(pixels(place), 0, 0)
  return new Promise((done, failed) => {
    canvas.toBlob((blob) => (blob ? done(blob) : failed(new Error('the picture is too large'))), 'image/png')
  })
}

export class Pictures {
  /** The one that was used last comes last. */
  readonly #all = new Map<number, Decoded>()
  readonly #came: () => void

  /** `came` is called when a picture can be drawn that couldn't before. */
  constructor(came: () => void) {
    this.#came = came
  }

  /** Those that can be drawn, from the back to the front. The others are decoded from here on. */
  look(places: Place[]): Shown[] {
    const shown: Shown[] = []
    for (const place of places) {
      let it = this.#all.get(place.key)
      if (it) this.#all.delete(place.key)
      else this.#decode(place, (it = { bitmap: null, gone: false }))
      this.#all.set(place.key, it)
      if (it.bitmap) shown.push({ place, bitmap: it.bitmap })
    }
    this.#trim(new Set(places.map((place) => place.key)))
    return shown
  }

  #decode(place: Place, it: Decoded): void {
    const { width, height, format } = place
    if (width * height > MOST_PIXELS) return
    const longer = Math.max(width, height)
    const smaller: ImageBitmapOptions = {}
    if (longer > LONGEST) {
      smaller.resizeWidth = Math.max(1, Math.round((width * LONGEST) / longer))
      smaller.resizeHeight = Math.max(1, Math.round((height * LONGEST) / longer))
      smaller.resizeQuality = 'high'
    }
    // Both copy the bytes, which are the engine's, before this returns.
    const from = format >= 2 ? new Blob([place.data.slice()], { type: TYPES[format] ?? '' }) : pixels(place)
    createImageBitmap(from, smaller).then(
      (bitmap) => {
        if (it.gone) return bitmap.close()
        it.bitmap = bitmap
        this.#came()
      },
      // It isn't what it says it is. Its place stays empty.
      () => {},
    )
  }

  #trim(needed: Set<number>): void {
    let pixels = 0
    for (const { bitmap } of this.#all.values()) pixels += bitmap ? bitmap.width * bitmap.height : 0
    for (const [key, it] of this.#all) {
      if (needed.has(key) || (pixels <= ROOM && this.#all.size <= 64)) continue
      pixels -= it.bitmap ? it.bitmap.width * it.bitmap.height : 0
      this.#drop(key, it)
    }
  }

  #drop(key: number, it: Decoded): void {
    it.gone = true
    it.bitmap?.close()
    this.#all.delete(key)
  }

  /** Forgets all, as with a new engine, which numbers its pictures anew. */
  clear(): void {
    for (const [key, it] of this.#all) this.#drop(key, it)
  }
}
