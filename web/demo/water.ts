// A stream drawn with characters: each cell is the upper half of a block, whose two colours are two pixels. Every frame is
// ordinary output, about 40 bytes for a cell, so the whole engine takes part.

const ESC = '\x1b'
type Point = [number, number]

/** 여울, as strokes in a box of 2.1 by 1. */
const STROKES: Point[][] = [
  ring(0.27, 0.4, 0.17, 0.2),
  [[0.53, 0.29], [0.82, 0.29]],
  [[0.53, 0.53], [0.82, 0.53]],
  [[0.82, 0.04], [0.82, 0.96]],
  ring(1.58, 0.17, 0.17, 0.12),
  [[1.18, 0.41], [1.98, 0.41]],
  [[1.58, 0.41], [1.58, 0.54]],
  [[1.3, 0.62], [1.86, 0.62], [1.86, 0.77], [1.3, 0.77], [1.3, 0.93], [1.88, 0.93]],
] // prettier-ignore
const WIDTH = 2.1

function ring(x: number, y: number, a: number, b: number): Point[] {
  return Array.from({ length: 25 }, (_, at) => [x + a * Math.cos((at * Math.PI) / 12), y + b * Math.sin((at * Math.PI) / 12)])
}

/** The distance to the nearest stroke, and to nothing beyond. */
function away(x: number, y: number): number {
  let least = 9
  for (const stroke of STROKES) {
    for (let at = 1; at < stroke.length; at++) {
      const [ax, ay] = stroke[at - 1]!, [bx, by] = stroke[at]! // prettier-ignore
      const dx = bx - ax, dy = by - ay // prettier-ignore
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)))
      least = Math.min(least, Math.hypot(x - ax - t * dx, y - ay - t * dy))
    }
  }
  return least
}

function hash(x: number, y: number): number {
  let it = Math.imul(x, 374761393) + Math.imul(y, 668265263)
  it = Math.imul(it ^ (it >>> 13), 1274126177)
  return ((it ^ (it >>> 16)) >>> 0) / 4294967296
}
function noise(x: number, y: number): number {
  const i = Math.floor(x), j = Math.floor(y) // prettier-ignore
  const u = x - i, v = y - j // prettier-ignore
  const a = u * u * (3 - 2 * u), b = v * v * (3 - 2 * v) // prettier-ignore
  const top = hash(i, j) * (1 - a) + hash(i + 1, j) * a
  return top * (1 - b) + (hash(i, j + 1) * (1 - a) + hash(i + 1, j + 1) * a) * b
}

// Deep water, the bed that shows through, and foam.
const SHADES = [[9, 17, 24], [13, 37, 48], [24, 74, 86], [64, 134, 139], [164, 210, 202], [244, 249, 241]] // prettier-ignore
function shade(light: number): string {
  const at = Math.max(0, Math.min(0.9999, light)) * (SHADES.length - 1)
  const from = SHADES[Math.floor(at)]!, to = SHADES[Math.floor(at) + 1]! // prettier-ignore
  // In steps of 4, so that neighbours often share a colour.
  return from.map((it, i) => Math.round((it + (to[i]! - it) * (at % 1)) / 4) * 4).join(';')
}

/** Where something touched the water, as a cell, and when, in seconds. */
export type Touch = { col: number; row: number; at: number }

/** Frames of `cols` by `rows` cells. `frame(seconds)` gives the lines, without a line break after the last. */
export function water(cols: number, rows: number): (seconds: number, touches?: Touch[]) => string {
  const height = rows * 2
  const size = Math.min(height * 0.76, (cols * 0.86) / WIDTH)
  const left = (cols - size * WIDTH) / 2, top = (height - size) / 2 // prettier-ignore
  const thick = Math.max(0.045, 1 / size)
  // How much of a pixel the name covers, once. Then how much foam the name leaves behind it, to its right.
  const name = new Float32Array(cols * height), wake = new Float32Array(cols * height) // prettier-ignore
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < cols; x++) {
      const far = away((x + 0.5 - left) / size, (y + 0.5 - top) / size)
      const at = y * cols + x
      name[at] = Math.max(0, Math.min(1, (thick - far) * size + 0.5))
      wake[at] = Math.max(name[at]!, x ? wake[at - 1]! * 0.93 : 0)
    }
  }
  return (seconds, touches = []) => {
    const light = new Float32Array(cols * height)
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < cols; x++) {
        const at = y * cols + x
        // Long streaks that drift to the right, each row at its own pace and bent a little.
        const bend = noise(x * 0.035 - seconds * 0.5, y * 0.12) * 5
        const pace = 13 + 5 * noise(7, y * 0.2)
        const long = noise((x - seconds * pace) * 0.045, (y + bend) * 0.42)
        const fine = noise((x - seconds * pace * 1.6) * 0.13, (y + bend) * 0.9 + 40)
        const streak = long * 0.62 + fine * 0.38
        let value = 0.08 + 0.5 * streak * streak + (streak > 0.7 ? (streak - 0.7) * 1.5 : 0)
        value += wake[at]! * 0.5 * fine
        light[at] = value + (0.88 + 0.12 * long - value) * name[at]!
      }
    }
    // Rings that grow and fade, and drift with the stream.
    for (const { col, row, at } of touches) {
      const age = seconds - at, size = 2 + age * 26, strong = 0.3 * Math.exp(-age * 2) // prettier-ignore
      const middle = col + age * 9, line = row * 2 + 1 // prettier-ignore
      for (let y = Math.max(0, Math.floor(line - size - 4)); y < Math.min(height, line + size + 4); y++) {
        for (let x = Math.max(0, Math.floor(middle - size - 4)); x < Math.min(cols, middle + size + 4); x++) {
          const far = Math.hypot(x - middle, y - line) - size
          const at = y * cols + x
          // Behind the name, not over it.
          light[at]! += strong * Math.exp((-far * far) / 2) * (1 - name[at]!)
        }
      }
    }
    const lines: string[] = []
    for (let row = 0; row < rows; row++) {
      let line = '', before = '' // prettier-ignore
      for (let x = 0; x < cols; x++) {
        const upper = shade(light[row * 2 * cols + x]!), lower = shade(light[(row * 2 + 1) * cols + x]!) // prettier-ignore
        const pen = `${ESC}[38;2;${upper};48;2;${lower}m`
        line += pen === before ? '▀' : `${pen}▀`
        before = pen
      }
      lines.push(`${line}${ESC}[0m`)
    }
    return lines.join('\r\n')
  }
}
