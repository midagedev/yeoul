// node scene.mjs OUT: a screen of 80 by 24 as a program would print it, for the pictures of all the views. docs/scene/README.md tells how
// those are made. The black hole is the one of the site, so it needs WebGL, and with that Chromium.
import { writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { build } from 'esbuild'

const COLS = 80, ROWS = 17 // prettier-ignore
const { outputFiles } = await build({
  stdin: {
    contents: `import { stage } from './stage'
      window.hole = (cols, rows) => {
        const it = stage()
        it.size(cols, rows, 1.8)
        it.worlds.hole.turn = 0.35
        return Array.from(it.paint('hole', 21))
      }`,
    resolveDir: fileURLToPath(new URL('../demo', import.meta.url)),
    loader: 'ts',
  },
  bundle: true, write: false, format: 'iife',
}) // prettier-ignore
const browser = await chromium.launch({ args: process.platform === 'darwin' ? ['--use-angle=metal', '--enable-gpu'] : [] })
const page = await browser.newPage()
await page.addScriptTag({ content: outputFiles[0].text })
const pixels = await page.evaluate(([cols, rows]) => window.hole(cols, rows), [COLS, ROWS])
await browser.close()

// Half blocks: two pixels for a cell, each the mean of four of the picture, which begins with its lowest row.
const light = (it) => Math.min(255, Math.round((it / 255) ** (1 / 2.1) * 255))
let hole = ''
for (let row = 0; row < ROWS; row++) {
  for (let col = 0; col < COLS; col++) {
    const half = (lower) => {
      const sum = [0, 0, 0]
      for (const y of [0, 1]) for (const x of [0, 1]) for (const i of [0, 1, 2]) sum[i] += pixels[((ROWS * 4 - 1 - row * 4 - lower * 2 - y) * COLS * 2 + col * 2 + x) * 4 + i]
      return sum.map((it) => light(it / 4)).join(';')
    }
    hole += `\x1b[38;2;${half(0)};48;2;${half(1)}m▀`
  }
  hole += '\x1b[0m\r\n'
}
const lines = [
  '',
  '  \x1b[1myeoul 여울\x1b[0m  \x1b[38;2;150;156;153mone engine in Rust, a view for each platform\x1b[0m',
  '',
  '  \x1b[1mbold\x1b[0m  \x1b[3mitalic\x1b[0m  \x1b[4munder\x1b[0m  \x1b[4:3;58;2;240;113;120mcurly\x1b[0m  \x1b[4:4mdotted\x1b[0m  \x1b[4:5mdashed\x1b[0m  \x1b[9mstrike\x1b[0m  \x1b[2mdim\x1b[0m  \x1b[7m inverse \x1b[0m',
  '',
  '  \x1b[38;2;255;150;90m흐르는 물처럼\x1b[0m  日本語  中文  e\u0301 n\u0303  🌊 🐟 🦀',
]
// The cursor waits below, and what comes after isn't seen.
writeFileSync(process.argv[2], `\x1b[?25l\x1b[H${hole}${lines.join('\r\n')}\x1b[24;1H\x1b[8m`)
