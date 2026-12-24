// Turns pictures into characters, as a program would that draws in a terminal. Each cell has 2 by 4 samples, and gets the character
// whose own ink is the nearest to them, so that an edge follows the shape of a letter and not only its weight.

const SET = ' .\'`,:;-_~"^=+*!|/\\()[]{}<>?ilrcvxzsoeanutTLJYVXCFPSZ0OQ#%&8B@$MW'
const LEVELS = 4

/** What is said for cells without a shape, from the lightest to the heaviest. */
const RAMP = " .`':-~=+*czsxoeaSZXO0Q8%&#B@"
/** From linear light to what a screen is given. */
const GAMMA = Uint8Array.from({ length: 256 }, (_, it) => Math.min(255, Math.round(Math.pow(it / 255, 1 / 2.1) * 262)))

/** For each of the patterns of eight levels, a character. The ink of each is looked up by drawing it. */
export function matcher(font: string): Uint8Array {
  const canvas = document.createElement('canvas')
  const w = 24, h = 48 // prettier-ignore
  canvas.width = w
  canvas.height = h
  const pen = canvas.getContext('2d', { willReadFrequently: true })!
  pen.font = `40px ${font}`
  pen.textBaseline = 'middle'
  pen.textAlign = 'center'
  const inks = Array.from(SET, (char) => {
    pen.fillStyle = '#000'
    pen.fillRect(0, 0, w, h)
    pen.fillStyle = '#fff'
    pen.fillText(char, w / 2, h / 2 + 2)
    const { data } = pen.getImageData(0, 0, w, h)
    const ink = new Float32Array(8)
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) ink[Math.floor(y / 12) * 2 + Math.floor(x / 12)]! += data[(y * w + x) * 4]! / 255 / 144
    return ink
  })
  const most = Math.max(...inks.flatMap((ink) => [...ink]))
  for (const ink of inks) for (let i = 0; i < 8; i++) ink[i] = Math.min(1, ink[i]! / most / 0.85)
  const table = new Uint8Array(LEVELS ** 8)
  const want = new Float32Array(8)
  for (let code = 0; code < table.length; code++) {
    for (let i = 0, rest = code; i < 8; i++, rest = Math.floor(rest / LEVELS)) want[i] = (rest % LEVELS) / (LEVELS - 1)
    let best = 0, least = 1e9 // prettier-ignore
    for (let g = 0; g < inks.length; g++) {
      let off = 0
      const ink = inks[g]!
      for (let i = 0; i < 8; i++) off += (ink[i]! - want[i]!) ** 2
      if (off < least) (least = off), (best = g)
    }
    table[code] = SET.charCodeAt(best)
  }
  return table
}

/** Prints pictures of 2 `cols` by 4 `rows` pixels, RGBA from the bottom row up, as WebGL reads them. Only cells that changed are printed.
 * `scatter`, from 0 to 1, is how many cells have something else in them, for the moment between two scenes. */
export function printer(cols: number, rows: number, table: Uint8Array): (pixels: Uint8Array, scatter?: number) => Uint8Array {
  const out = new Uint8Array(cols * rows * 46 + 64)
  const shown = new Float64Array(cols * rows).fill(-1)
  let end = 0
  const text = (it: string) => {
    for (let i = 0; i < it.length; i++) out[end++] = it.charCodeAt(i)
  }
  const number = (it: number) => {
    if (it >= 100) out[end++] = 48 + Math.floor(it / 100)
    if (it >= 10) out[end++] = 48 + (Math.floor(it / 10) % 10)
    out[end++] = 48 + (it % 10)
  }
  const colour = (it: number) => {
    number((it >> 16) & 255), (out[end++] = 59), number((it >> 8) & 255), (out[end++] = 59), number(it & 255)
  }
  const light = new Float32Array(8)
  let round = 0
  return (pixels, scatter = 0) => {
    end = 0
    round++
    text('\x1b[?2026h')
    let front = -1, back = -1 // prettier-ignore
    for (let row = 0; row < rows; row++) {
      let next = -1
      for (let col = 0; col < cols; col++) {
        let red = 0, green = 0, blue = 0, most = 0, sum = 0, least = 1 // prettier-ignore
        for (let i = 0; i < 8; i++) {
          const at = ((rows * 4 - 1 - row * 4 - (i >> 1)) * cols * 2 + col * 2 + (i & 1)) * 4
          const r = GAMMA[pixels[at]!]!, g = GAMMA[pixels[at + 1]!]!, b = GAMMA[pixels[at + 2]!]! // prettier-ignore
          const it = (r * 0.3 + g * 0.55 + b * 0.15) / 255
          light[i] = it
          sum += it
          if (it > most) most = it
          if (it < least) least = it
          red += r
          green += g
          blue += b
        }
        // A bright cell has a heavy character. Within a cell the darker samples are darker still, for the shape.
        const weight = Math.min(1, 0.25 + most * 1.05)
        let code = 0
        for (let i = 7; i >= 0; i--) {
          const part = most > 0.2 ? Math.pow(light[i]! / most, 2.6) * weight : 0
          code = code * LEVELS + Math.round(part * (LEVELS - 1))
        }
        const flat = least > most * 0.72
        const lost = scatter > 0 && ((Math.imul(row * 7919 + col * 104729 + 13, 2654435761) >>> 8) & 1023) / 1023 < scatter
        const char = lost ? 33 + ((Math.imul(row * 31 + col * 17 + (round >> 1) * 7, 2654435761) >>> 9) % 90) : flat ? RAMP.charCodeAt(Math.min(RAMP.length - 1, Math.max(0, Math.floor((most - 0.2) * 1.3 * RAMP.length)))) : table[code]!
        // The character is brighter than the picture, as its ink doesn't fill the cell, and the ground is a dim copy.
        const mean = sum / 8
        const up = mean > 0.004 ? Math.min(1.6, (0.98 / Math.max(red, green, blue)) * 8 * 255) / 8 : 0 // prettier-ignore
        const q = (it: number) => Math.min(252, (Math.round(it) + 2) & 0x1fc)
        const a = lost ? (scatter > 0.8 ? 0x283c58 : 0x5078a0) : (q(red * up) << 16) | (q(green * up) << 8) | q(blue * up)
        const d = 0.17 / 8
        const b = (Math.min(252, (red * d) & 0x1fc) << 16) | (Math.min(252, (green * d) & 0x1fc) << 8) | Math.min(252, (blue * d) & 0x1fc)
        const cell = row * cols + col
        const all = (char === 32 ? 0 : a) * 2 ** 24 + b + char * 2 ** 48
        if (all === shown[cell]) continue
        shown[cell] = all
        if (next !== col) text(`\x1b[${row + 1};${col + 1}H`)
        next = col + 1
        const same = char === 32 || a === front
        if (!same && b !== back) text('\x1b[38;2;'), colour(a), text(';48;2;'), colour(b), text('m')
        else if (!same) text('\x1b[38;2;'), colour(a), text('m')
        else if (b !== back) text('\x1b[48;2;'), colour(b), text('m')
        if (!same) front = a
        back = b
        out[end++] = char
      }
    }
    text('\x1b[0m\x1b[?2026l')
    return out.subarray(0, end)
  }
}
