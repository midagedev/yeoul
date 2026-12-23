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

/** A picture that the host has apart from the output. It has the same `name` wherever it is shown. */
export interface Apart {
  name: string
  file: () => Promise<Blob>
}

/** What the bytes of a picture stand for, or null if they are the picture itself. */
export type Load = (place: Place) => Apart | null

interface Decoded {
  /** Null while it is decoded, and for one that can't be. */
  bitmap: ImageBitmap | null
  /** The file of one that came apart from the output. */
  file: Promise<Blob> | null
  failed: boolean
  gone: boolean
}

/** So many files are on their way at a time. One that is out of view before its turn is never asked for. */
const MOST_LOADING = 2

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
function toBlob(place: Place): Promise<Blob> {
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
  /** By their key, or the name of one apart, which another engine has too. The one that was used last comes last. */
  readonly #all = new Map<number | string, Decoded>()
  readonly #came: () => void
  #loading = 0
  load: Load | undefined

  /** `came` is called when a picture can be drawn that couldn't before. */
  constructor(came: () => void) {
    this.#came = came
  }

  /** Those that can be drawn, from the back to the front. The others are decoded from here on. */
  look(places: Place[]): Shown[] {
    const shown: Shown[] = []
    const needed = new Set<number | string>()
    for (const place of places) {
      const apart = this.load?.(place)
      const key = apart ? apart.name : place.key
      let it = this.#all.get(key)
      if (it) this.#all.delete(key)
      else {
        if (apart && this.#loading >= MOST_LOADING) continue
        it = { bitmap: null, file: null, failed: false, gone: false }
        this.#decode(place, it, apart)
      }
      this.#all.set(key, it)
      needed.add(key)
      if (it.bitmap) shown.push({ place, bitmap: it.bitmap })
    }
    this.#trim(needed)
    return shown
  }

  /** The picture as a file that a page can show. */
  file(place: Place): Promise<Blob> {
    const apart = this.load?.(place)
    if (!apart) return toBlob(place)
    const it = this.#all.get(apart.name)
    return it?.file && !it.failed ? it.file : apart.file()
  }

  /** Asks again for those that didn't come. */
  retry(): void {
    for (const [key, it] of this.#all) if (it.failed) this.#drop(key, it)
  }

  #decode(place: Place, it: Decoded, apart: Apart | null | undefined): void {
    const { width, height, format } = place
    if (width * height > MOST_PIXELS) return
    const longer = Math.max(width, height)
    const smaller: ImageBitmapOptions = {}
    if (longer > LONGEST) {
      smaller.resizeWidth = Math.max(1, Math.round((width * LONGEST) / longer))
      smaller.resizeHeight = Math.max(1, Math.round((height * LONGEST) / longer))
      smaller.resizeQuality = 'high'
    }
    let made: Promise<ImageBitmap>
    if (apart) {
      this.#loading++
      it.file = apart.file()
      made = it.file.then((file) => createImageBitmap(file, smaller))
    } else {
      // Both copy the bytes, which are the engine's, before this returns.
      made = createImageBitmap(format >= 2 ? new Blob([place.data.slice()], { type: TYPES[format] ?? '' }) : pixels(place), smaller)
    }
    const over = () => {
      if (!apart) return
      this.#loading--
      // The next one may begin.
      this.#came()
    }
    made.then(
      (bitmap) => {
        if (it.gone) bitmap.close()
        else {
          it.bitmap = bitmap
          if (!apart) this.#came()
        }
        over()
      },
      // It isn't what it says it is, or didn't come. Its place stays empty.
      () => {
        it.failed = true
        over()
      },
    )
  }

  #trim(needed: Set<number | string>): void {
    let pixels = 0
    for (const { bitmap } of this.#all.values()) pixels += bitmap ? bitmap.width * bitmap.height : 0
    for (const [key, it] of this.#all) {
      if (needed.has(key) || (pixels <= ROOM && this.#all.size <= 64)) continue
      pixels -= it.bitmap ? it.bitmap.width * it.bitmap.height : 0
      this.#drop(key, it)
    }
  }

  #drop(key: number | string, it: Decoded): void {
    it.gone = true
    it.bitmap?.close()
    this.#all.delete(key)
  }

  /** Forgets all, as with a new engine, which numbers its pictures anew. */
  clear(): void {
    for (const [key, it] of this.#all) this.#drop(key, it)
  }
}
