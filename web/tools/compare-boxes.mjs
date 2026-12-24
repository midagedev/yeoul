// node compare-boxes.mjs: whether native/src/boxes.rs draws the same as view/src/boxes.ts, for cells of many sizes. Round corners,
// diagonals and the arrows of prompts are left out: there the browser decides how opaque an edge is.
import { build } from 'esbuild'
import { spawnSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'

const web = resolve(import.meta.dirname, '..')
mkdirSync(`${web}/out`, { recursive: true })
await build({ entryPoints: [`${web}/view/src/boxes.ts`], outfile: `${web}/out/boxes.mjs`, format: 'esm', bundle: true, logLevel: 'warning' })
const { drawBox, isBox } = await import(`${web}/out/boxes.mjs`)

const lines = []
const expected = []
const SIZES = [[1, 1], [2, 5], [5, 9], [6, 13], [7, 14], [7, 15], [8, 16], [8, 17], [9, 18], [9, 20], [10, 21], [11, 22], [13, 27], [14, 30], [16, 32], [17, 33], [18, 39], [24, 50], [31, 64]] // prettier-ignore
for (let code = 0x2500; code < 0x1fb3c; code++) {
  if (code === 0x2900) code = 0x1fb00
  if (!isBox(code) || (code >= 0x256d && code <= 0x2573)) continue
  for (const [w, h] of SIZES) {
    for (const light of [1, 2, 3]) {
      const mask = new Uint8Array(w * h)
      const c = {
        globalAlpha: 1,
        fillRect(left, top, width, height) {
          const alpha = this.fillStyle === 'back' ? 0 : [0, 64, 127, 191, 255][this.globalAlpha * 4]
          for (let y = Math.max(0, top); y < Math.min(h, top + height); y++) {
            for (let x = Math.max(0, left); x < Math.min(w, left + width); x++) mask[y * w + x] = alpha
          }
        },
      }
      drawBox(c, code, 0, 0, w, h, light, 'front', 'back')
      lines.push(`${code} ${w} ${h} ${light}`)
      expected.push(Buffer.from(mask).toString('hex'))
    }
  }
}
const run = spawnSync('cargo', ['run', '--quiet', '--release', '--example', 'boxes', '--manifest-path', `${web}/../native/Cargo.toml`], {
  input: lines.join('\n'), encoding: 'utf8', maxBuffer: 1 << 30, stdio: ['pipe', 'pipe', 'inherit'],
}) // prettier-ignore
if (run.status !== 0) process.exit(1)
const got = run.stdout.trimEnd().split('\n')
const wrong = lines.filter((_, at) => got[at] !== expected[at])
console.log(`${lines.length} cells, ${wrong.length} different`)
for (const line of wrong.slice(0, 8)) console.log(line)
if (wrong.length > 0 || got.length !== lines.length) process.exit(1)
