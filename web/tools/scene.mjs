// node scene.mjs OUT: a screen of 80 by 24 as a program would print it, for the pictures of all the views. docs/scene/README.md tells how
// those are made.
import { writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'

const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL('../demo/water.ts', import.meta.url))],
  bundle: true, write: false, format: 'esm',
}) // prettier-ignore
const { water } = await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].contents).toString('base64')}`)

const COLS = 80
const wave = (at) => Math.round(127 + 100 * Math.sin(at))
const ramp = Array.from({ length: COLS - 4 }, (_, at) => {
  const turn = (at / COLS) * 2 * Math.PI
  return `\x1b[38;2;${wave(turn)};${wave(turn + 2.1)};${wave(turn + 4.2)}m${'▁▂▃▄▅▆▇█'[Math.round(3.5 + 3.5 * Math.sin(at / 3))]}`
}).join('')
const lines = [
  '',
  '  \x1b[1myeoul 여울\x1b[0m  \x1b[38;2;150;156;153mone engine in Rust, a view for each platform\x1b[0m',
  '',
  `  ${ramp}\x1b[0m`,
  '',
  '  \x1b[1mbold\x1b[0m  \x1b[3mitalic\x1b[0m  \x1b[4munder\x1b[0m  \x1b[4:3;58;2;240;113;120mcurly\x1b[0m  \x1b[4:4mdotted\x1b[0m  \x1b[4:5mdashed\x1b[0m  \x1b[9mstrike\x1b[0m  \x1b[2mdim\x1b[0m  \x1b[7m inverse \x1b[0m',
  '',
  '  \x1b[38;2;125;193;255m흐르는 물처럼\x1b[0m  日本語  中文  e\u0301 n\u0303  🌊 🐟 🦀',
  '',
]
// The cursor waits below, and what comes after isn't seen.
writeFileSync(process.argv[2], `\x1b[?25l\x1b[H${water(COLS, 14)(9)}\r\n${lines.join('\r\n')}\x1b[23;1H\x1b[8m`)
