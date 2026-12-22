// node bench/compare.mjs [ROUNDS]: this view and xterm.js 6.0.0, one after the other in a fresh browser each time.
// Prints medians and, in brackets, the quartiles.
import { chromium, firefox, webkit } from '@playwright/test'
import { spawn } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { gzipSync } from 'node:zlib'

const rounds = Number(process.argv[2] ?? 9)
const port = 8133
const server = spawn('node', [new URL('../tools/serve.mjs', import.meta.url).pathname, String(port)])
await new Promise((done) => setTimeout(done, 500))

const results = new Map()
const note = (row, side, value) => {
  const key = `${row}|${side}`
  if (!results.has(key)) results.set(key, [])
  results.get(key).push(value)
}
const quantile = (list, q) => {
  const sorted = [...list].sort((a, b) => a - b)
  const at = (sorted.length - 1) * q
  return sorted[Math.floor(at)] + (sorted[Math.ceil(at)] - sorted[Math.floor(at)]) * (at % 1)
}
// Chromium runs twice: at 60 frames in a second, as people see it, and without a limit, where times are those of the
// work and not of the screen, but where a terminal that draws often pays for frames that nobody would see.
const browsers = {
  chromium: () => chromium.launch(),
  'chromium unlimited': () => chromium.launch({ args: ['--disable-frame-rate-limit', '--disable-gpu-vsync'] }),
  firefox: () => firefox.launch({ firefoxUserPrefs: { 'layout.frame_rate': 0 } }),
  webkit: () => webkit.launch(),
}

const sides = (process.env.SIDES ?? 'ours,xterm').split(',')
const scale = Number(process.env.SCALE ?? 1)
const only = process.env.ONLY?.split(',')
for (let round = 0; round < rounds; round++) {
  for (const [name, launch] of Object.entries(browsers)) {
    if (only && !only.includes(name)) continue
    // The one that goes first changes with each round.
    for (const side of round % 2 ? sides : [...sides].reverse()) {
      const browser = await launch()
      const open = async () => {
        const page = await browser.newPage({ viewport: { width: 1100, height: 700 }, deviceScaleFactor: scale })
        // `ours-memory` and `ours-gpu` choose where the canvas is; `ours-NAME` takes the module out/NAME.wasm.
        const [, variant] = side.split('ours-')
        const choice = variant === 'memory' || variant === 'gpu' ? `&canvas=${variant}` : variant ? `&wasm=${variant}.wasm` : ''
        await page.goto(`http://127.0.0.1:${port}/compare.html?side=${side}${choice}`)
        await page.waitForFunction(() => window.bench)
        return page
      }
      for (const stream of ['plain', 'log', 'korean', 'screens']) {
        const page = await open()
        const { bytes, time } = await page.evaluate((stream) => window.bench.throughput(stream), stream)
        note(`${name} ${stream}, MB/s`, side, bytes / 1e3 / time)
        await page.close()
      }
      // Apart, to say what a slower or faster module would change.
      {
        const page = await open()
        for (const stream of ['log', 'korean', 'screens']) {
          note(`${name} only parsing ${stream}, MB/s`, side, await page.evaluate((stream) => window.bench.parse(stream), stream))
        }
        const frame = await page.evaluate(() => window.bench.frame())
        if (frame !== null) note(`${name} a frame's work in the module, ms`, side, frame)
        const times = await page.evaluate(() => window.bench.draw(120))
        note(`${name} script to draw a frame, ms`, side, quantile(times.slice(20), 0.5))
        await page.close()
      }
      if (process.env.QUICK) {
        await browser.close()
        continue
      }
      let page
      if (name !== 'chromium') {
        page = await open()
        await page.evaluate(() => window.bench.echo())
        for (let key = 0; key < 60; key++) {
          await page.keyboard.press('a')
          await page.waitForTimeout(5)
        }
        await page.waitForTimeout(100)
        const delays = await page.evaluate(() => window.bench.delays)
        if (delays.length !== 60) throw new Error(`${side} ${name}: ${delays.length} of 60 keys`)
        note(`${name} key to paint, ms`, side, quantile(delays.slice(10), 0.5))
        note(`${name} key to paint p95, ms`, side, quantile(delays.slice(10), 0.95))
        await page.close()

        page = await open()
        await page.evaluate(() => window.bench.fill('log'))
        const times = await page.evaluate(() => window.bench.scroll(-3, 300))
        note(`${name} scrolling frame, ms`, side, quantile(times.slice(20), 0.5))
        note(`${name} scrolling frame p95, ms`, side, quantile(times.slice(20), 0.95))
      } else {
        page = await open()
        const cdp = await page.context().newCDPSession(page)
        await cdp.send('HeapProfiler.enable')
        const heap = async () => {
          for (let time = 0; time < 3; time++) await cdp.send('HeapProfiler.collectGarbage')
          const { usedSize, embedderHeapUsedSize = 0, backingStorageSize = 0 } = await cdp.send('Runtime.getHeapUsage')
          const { module, canvas } = await page.evaluate(() => window.bench.uncounted())
          return { all: usedSize + embedderHeapUsedSize + backingStorageSize + module, canvas }
        }
        note('memory, empty, MB', side, (await heap()).all / 1e6)
        await page.evaluate(() => window.bench.fill('log'))
        const { all, canvas } = await heap()
        note('memory with 10k lines, MB', side, all / 1e6)
        note('  and pixels of a canvas, MB', side, canvas / 1e6)
      }
      await browser.close()
    }
  }
}
const show = (list) =>
  list ? `${quantile(list, 0.5).toFixed(2)} [${quantile(list, 0.25).toFixed(2)}–${quantile(list, 0.75).toFixed(2)}]` : ''
console.log(`rounds: ${rounds}\n| | ${sides.join(' | ')} |\n|---|${'---|'.repeat(sides.length)}`)
for (const row of new Set([...results.keys()].map((key) => key.split('|')[0]))) {
  console.log(`| ${row} | ${sides.map((side) => show(results.get(`${row}|${side}`))).join(' | ')} |`)
}
const size = (...files) => {
  const total = files.map((file) => gzipSync(readFileSync(new URL(`../${file}`, import.meta.url)), { level: 9 }).length)
  return `${total.reduce((sum, part) => sum + part)} (${total.join(' + ')})`
}
console.log(`gzip, ours, view + module: ${size('out/view.js', 'out/yeoul.wasm')}`)
console.log(`gzip, xterm.js, bundle + css: ${size('out/xterm.js', 'out/xterm.css')}`)
server.kill()
