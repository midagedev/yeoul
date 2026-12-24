// The Sun, the Moon and the Five Peaks, the screen behind the throne of Joseon's kings, as output of a program. Each cell is the
// upper half of a block, so it is two pixels. What doesn't move is painted once, and a frame has only the cells that changed.

/** Where something touched the water, as a cell, and when, in seconds. */
export type Touch = { col: number; row: number; at: number }
type Colour = readonly [number, number, number]

const hex = (text: string): Colour => [0, 2, 4].map((at) => parseInt(text.slice(at, at + 2), 16)) as unknown as Colour
const SKY = [hex('0b2a55'), hex('1d5583'), hex('5fa3a8'), hex('e6d9a8')]
const SUN = hex('e5432b'), MOON = hex('fbf6e6'), AZURE = hex('123f86'), JADE = hex('1f8a6a'), LICHEN = hex('b9c77a') // prettier-ignore
const LINE = hex('dff0c8'), TRUNK = hex('b93a26'), NEEDLES = hex('0f5a45'), TIPS = hex('5fb37a'), FOAM = hex('fffdf2') // prettier-ignore
const SEA = [hex('0a2f66'), hex('14529a'), hex('2f86c0'), hex('8fd0dc')]
/** What the water ends in, at the bottom. The page goes on with it. */
export const DEEP = hex('0a2350')

const clamp = (it: number, low = 0, high = 1) => Math.max(low, Math.min(high, it))
const smooth = (low: number, high: number, it: number) => {
  const at = clamp((it - low) / (high - low))
  return at * at * (3 - 2 * at)
}
const mix = (a: Colour, b: Colour, at: number): Colour => [a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at, a[2] + (b[2] - a[2]) * at]
const among = (all: readonly Colour[], at: number) => {
  const place = clamp(at, 0, 0.9999) * (all.length - 1)
  return mix(all[Math.floor(place)]!, all[Math.floor(place) + 1]!, place % 1)
}
const random = (seed: number) => {
  const it = Math.sin(seed * 127.1 + 311.7) * 43758.5453
  return it - Math.floor(it)
}

/** Lengths are in heights of the picture, from its middle to the right and from its top down. */
const SHORE = 0.67
type Peak = { x: number; top: number; wide: number; seed: number }
const PEAKS: Peak[] = [
  { x: -0.93, top: 0.27, wide: 0.27, seed: 1 }, { x: 0.93, top: 0.27, wide: 0.27, seed: 2 },
  { x: -0.47, top: 0.2, wide: 0.26, seed: 3 }, { x: 0.47, top: 0.2, wide: 0.26, seed: 4 },
  { x: 0, top: 0.07, wide: 0.31, seed: 5 },
] // prettier-ignore
const FALLS = [-0.235, 0.235]

/** All that stays, in pixels: `wide` by `high`, three numbers each. */
function still(wide: number, high: number, squeeze: number): Float32Array {
  const out = new Float32Array(wide * high * 3)
  const put = (at: number, colour: Colour, much: number) => {
    for (let i = 0; i < 3; i++) out[at * 3 + i]! += (colour[i]! - out[at * 3 + i]!) * much
  }
  const each = (left: number, top: number, right: number, bottom: number, paint: (x: number, y: number, at: number) => void) => {
    const from = Math.max(0, Math.floor(left * squeeze * high + wide / 2)), to = Math.min(wide, Math.ceil(right * squeeze * high + wide / 2)) // prettier-ignore
    for (let py = Math.max(0, Math.floor(top * high)); py < Math.min(high, Math.ceil(bottom * high)); py++)
      for (let px = from; px < to; px++) paint((px + 0.5 - wide / 2) / high / squeeze, (py + 0.5) / high, py * wide + px)
  }
  const pixel = 1 / high
  const far = wide / high / 2 / squeeze + 0.1
  each(-far, 0, far, 1, (_, y, at) => put(at, among(SKY, y / SHORE), 1))
  const disc = (x0: number, y0: number, size: number, colour: Colour) =>
    each(x0 - size * 3, y0 - size * 3, x0 + size * 3, y0 + size * 3, (x, y, at) => {
      const away = Math.hypot((x - x0) * squeeze, y - y0)
      put(at, colour, 0.28 * Math.exp(-Math.max(0, away - size) / size / 0.55))
      put(at, colour, smooth(size + pixel, size - pixel, away))
    })
  disc(0.7, 0.13, 0.062, SUN)
  disc(-0.7, 0.13, 0.062, MOON)

  // A mound: its edge is light, then azure, and it turns green and then pale further down, as mineral colours were laid.
  const mound = (x0: number, top: number, half: number, deep: number, power: number, seed: number) =>
    each(x0 - half, top - 0.02, x0 + half, Math.min(SHORE + 0.05, top + deep), (x, y, at) => {
      const side = (x - x0) / half
      const rough = 0.07 * Math.sin(side * 9 + seed * 5) + 0.035 * Math.sin(side * 21 + seed * 11)
      const edge = top + deep * Math.pow(Math.abs(side), power) * (1 + rough)
      const inside = y - edge
      if (inside < -pixel) return
      const down = inside / (deep * 0.62)
      let colour = down < 0.42 ? mix(AZURE, JADE, smooth(0.02, 0.42, down)) : mix(JADE, LICHEN, smooth(0.42, 1.15, down))
      // The folds of the rock, that run down from the edge.
      const fold = Math.sin((x - x0) * 95 + 5 * Math.sin(y * 24 + seed)) * 0.5 + 0.5
      colour = mix(colour, AZURE, 0.24 * fold * smooth(1, 0.15, down))
      if (side > 0) colour = mix(colour, SEA[0]!, 0.26 * smooth(0, 0.8, side))
      put(at, colour, smooth(-pixel, pixel * 0.4, inside))
      put(at, LINE, 0.75 * smooth(pixel * 2.6, pixel * 0.6, inside) * smooth(-pixel, 0, inside))
    })
  for (const { x, top, wide: half, seed } of PEAKS) {
    mound(x, top, half * 1.25, SHORE + 0.12 - top, 1.18, seed)
    // Smaller ones before it, from the back to the front.
    for (let row = 0; row < 5; row++) {
      const y = top + (SHORE - top) * (0.24 + row * 0.155)
      const reach = half * (0.18 + row * 0.19)
      for (let i = 0; i <= row + 1; i++) {
        const shake = random(seed * 100 + row * 10 + i)
        const place = x + reach * ((i / (row + 1)) * 2 - 1) * (0.85 + shake * 0.2)
        mound(place, y + shake * 0.04, 0.05 + 0.022 * shake + row * 0.008, 0.15 + shake * 0.05, 1.6, seed + row * 3 + i)
      }
    }
  }
  // The gorges for the falls.
  for (const x0 of FALLS)
    each(x0 - 0.08, 0.36, x0 + 0.08, SHORE + 0.03, (x, y, at) => put(at, SEA[0]!, 0.85 * smooth(0.055, 0.03, Math.abs(x - x0 - bend(y))) * smooth(0.36, 0.42, y)))

  // Pines at the sides, with their red trunks.
  const edge = Math.min(1.42, wide / high / 2 / squeeze - 0.09)
  for (const side of [-1, 1]) {
    for (const [away, foot, tall] of [[0, 0.78, 0.55], [0.17, 0.74, 0.36]] as const) {
      const base = side * (edge - away)
      const trunk = (y: number) => base + side * (0.03 * Math.sin((foot - y) * 14) - (foot - y) * 0.09)
      each(base - 0.25, foot - tall, base + 0.25, foot, (x, y, at) => {
        const thick = 0.006 + 0.016 * ((y - foot + tall) / tall)
        const over = (x - trunk(y)) * squeeze
        put(at, mix(TRUNK, SUN, smooth(0, -thick, over) * 0.6), smooth(thick + pixel, thick - pixel, Math.abs(over)))
      })
      for (let i = 0; i < 9; i++) {
        const y0 = foot - tall + (i * tall * 0.66) / 9
        const x0 = trunk(y0) + (i % 2 ? 1 : -1) * (0.012 + i * 0.0085)
        const size = 0.042 + 0.004 * i
        each(x0 - size * 2, y0 - size, x0 + size * 2, y0 + size, (x, y, at) => {
          const a = (x - x0) / size / 1.5, b = (y - y0) / size / 0.62 // prettier-ignore
          const round = Math.hypot(a, b) * (1 + 0.1 * Math.sin(Math.atan2(b, a) * 9 + i))
          const spike = 0.5 + 0.5 * Math.sin(Math.atan2(b + 0.8, a) * 30)
          put(at, mix(NEEDLES, TIPS, smooth(0.35, -0.9, b) * (0.45 + 0.55 * spike)), smooth(1.04, 0.94, round))
        })
      }
    }
  }
  return out
}
const bend = (y: number) => 0.012 * Math.sin(y * 20)

/** A program that paints. `frame` gives what it prints; the first one is all of the picture. */
export function peaks(cols: number, rows: number): (seconds: number, touches?: Touch[]) => Uint8Array {
  const wide = cols, high = rows * 2 // prettier-ignore
  const squeeze = Math.min(1, wide / high / 1.9)
  // Twice as fine, and then four into one, for smooth edges.
  const fine = still(wide * 2, high * 2, squeeze)
  const base = new Float32Array(wide * high * 3)
  for (let y = 0; y < high; y++)
    for (let x = 0; x < wide; x++)
      for (let i = 0; i < 3; i++) {
        const at = ((y * 2) * wide * 2 + x * 2) * 3 + i, below = at + wide * 6 // prettier-ignore
        base[(y * wide + x) * 3 + i] = (fine[at]! + fine[at + 3]! + fine[below]! + fine[below + 3]!) / 4
      }
  const now = new Int32Array(wide * high), shown = new Int32Array(wide * high).fill(-1) // prettier-ignore
  const shore = Math.floor(high * (SHORE - 0.035))
  const out = new Uint8Array(cols * rows * 48 + 64)

  // Rows of scales, larger to the front. A row's top is where its foam is.
  const waves: { top: number; size: number }[] = []
  for (let top = SHORE - 0.012, size = 0.036; top < 1.08; top += size * 0.52, size *= 1.105) waves.push({ top, size })

  const pack = (r: number, g: number, b: number) => ((r + 2) & 0x1fc) << 16 | ((g + 2) & 0x1fc) << 8 | ((b + 2) & 0x1fc) // prettier-ignore
  for (let at = 0; at < now.length; at++) now[at] = safe(base[at * 3]!, base[at * 3 + 1]!, base[at * 3 + 2]!)
  function safe(r: number, g: number, b: number): number {
    return pack(clamp(r, 0, 252), clamp(g, 0, 252), clamp(b, 0, 252))
  }

  function sea(seconds: number, touches: Touch[]): void {
    const rings = touches.map(({ col, row, at }) => {
      const age = seconds - at
      return { x: (col - wide / 2) / high, y: (row * 2) / high, size: age * 0.42, strong: 0.05 * Math.exp(-age * 1.9) }
    })
    for (let py = shore; py < high; py++) {
      const y = (py + 0.5) / high
      for (let px = 0; px < wide; px++) {
        const x = (px + 0.5 - wide / 2) / high
        // The swell: long and slow, and the rings of what touched it.
        let lift = 0.007 * Math.sin(x * 5 + seconds * 1.1) + 0.004 * Math.sin(x * 13 - seconds * 1.7)
        for (const ring of rings) {
          const off = Math.hypot(x - ring.x, (y - ring.y) * 1.6) - ring.size
          if (off > -0.09 && off < 0.09) lift += ring.strong * Math.exp(-off * off * 900) - ring.strong * 0.5 * Math.exp(-(off + 0.05) * (off + 0.05) * 900)
        }
        let red = -1, green = 0, blue = 0 // prettier-ignore
        for (let j = waves.length - 1; j >= 0; j--) {
          const { top, size } = waves[j]!
          const height = y - top + lift * (0.5 + j * 0.09)
          if (height < 0 || height > size * 1.6) continue
          const drift = seconds * 0.014 * (j % 2 ? 1 : -1) + 0.012 * Math.sin(seconds * 0.8 + j)
          const step = size * 1.86
          const place = (x + drift) / step + (j % 2 ? 0.5 : 0)
          const number = Math.floor(place)
          const side = (place - number - 0.5) * step
          const away = Math.hypot(side, height - size) / size
          if (away > 1) continue
          const curl = 0.055 * Math.sin(Math.atan2(height - size, side) * 13 + number * 2.4 + seconds * 2.2)
          const crest = 0.86 + curl
          const front = smooth(0.62, 1, y)
          let colour: Colour
          if (away > crest) colour = mix(FOAM, SEA[3]!, front * 0.25)
          else {
            const band = away / crest
            colour = among(SEA, clamp(0.5 + 0.5 * Math.sin(band * 15.5 + 0.8)) * (0.35 + 0.65 * band))
            colour = mix(colour, SEA[0]!, front * 0.35)
          }
          colour = mix(colour, DEEP, smooth(0.86, 0.995, y))
          ;[red, green, blue] = colour
          break
        }
        const at = py * wide + px
        if (red >= 0) now[at] = safe(red, green, blue)
        else now[at] = safe(base[at * 3]!, base[at * 3 + 1]!, base[at * 3 + 2]!)
      }
    }
  }
  function falls(seconds: number): void {
    for (const x0 of FALLS) {
      const from = Math.max(0, Math.floor((x0 - 0.06) * squeeze * high + wide / 2)), to = Math.min(wide, (x0 + 0.06) * squeeze * high + wide / 2) // prettier-ignore
      for (let py = Math.floor(high * 0.385); py < Math.floor(high * (SHORE + 0.012)); py++) {
        const y = (py + 0.5) / high
        for (let px = from; px < to; px++) {
          const x = (px + 0.5 - wide / 2) / high / squeeze - x0 - bend(y)
          const half = 0.017 + (y - 0.385) * 0.05
          const at = py * wide + px
          let much = smooth(half + 0.006, half - 0.004, Math.abs(x)) * smooth(0.385, 0.41, y)
          const thread = Math.sin(x * 420 + 2 * Math.sin(y * 17)) * 0.5 + 0.5
          const flow = Math.sin(y * 62 - seconds * 9 + Math.sin(x * 300) * 2.4) * 0.5 + 0.5
          let colour = mix(SEA[2]!, FOAM, clamp(0.35 + 0.4 * thread + 0.45 * flow))
          // The spray where it lands.
          const spray = Math.hypot(x, (y - SHORE + 0.005) * 1.5) + 0.012 * Math.sin(x * 160 + seconds * 6) * Math.sin(y * 190 - seconds * 7)
          const mist = smooth(0.05, 0.026, spray)
          if (mist > 0) [colour, much] = [mix(colour, FOAM, mist), Math.max(much, mist)]
          if (much <= 0) continue
          if (y > SHORE - 0.035 && mist <= 0) continue
          now[at] = safe(base[at * 3]! + (colour[0] - base[at * 3]!) * much, base[at * 3 + 1]! + (colour[1] - base[at * 3 + 1]!) * much, base[at * 3 + 2]! + (colour[2] - base[at * 3 + 2]!) * much)
        }
      }
    }
  }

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
  return (seconds, touches = []) => {
    sea(seconds, touches)
    falls(seconds)
    end = 0
    text('\x1b[?2026h')
    let front = -1, back = -1 // prettier-ignore
    for (let row = 0; row < rows; row++) {
      let next = -1
      for (let col = 0; col < cols; col++) {
        const up = row * 2 * wide + col, low = up + wide // prettier-ignore
        const a = now[up]!, b = now[low]! // prettier-ignore
        if (a === shown[up] && b === shown[low]) continue
        shown[up] = a
        shown[low] = b
        if (next !== col) text(`\x1b[${row + 1};${col + 1}H`)
        next = col + 1
        if (a !== front && b !== back) text('\x1b[38;2;'), colour(a), text(';48;2;'), colour(b), text('m')
        else if (a !== front) text('\x1b[38;2;'), colour(a), text('m')
        else if (b !== back) text('\x1b[48;2;'), colour(b), text('m')
        front = a
        back = b
        ;(out[end++] = 0xe2), (out[end++] = 0x96), (out[end++] = 0x80)
      }
    }
    text('\x1b[0m\x1b[?2026l')
    return out.subarray(0, end)
  }
}
