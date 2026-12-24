// node bench/many.mjs [ROUNDS]: how it goes with several terminals that all change with each frame, on the machine's GPU.
// All of them are in view. `script` and `main thread` are the parts of the time that the page's thread worked, so over 100 % it is
// late. Memory is of all the browser's processes, less an empty page's.
import { chromium } from '@playwright/test'
import { execFileSync, spawn } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'

const rounds = Number(process.argv[2] ?? 3)
const counts = (process.env.COUNTS ?? '1,4,16,24').split(',').map(Number)
const sides = (process.env.SIDES ?? 'ours,webgl,elements').split(',')
const port = 8134
const server = spawn('node', [new URL('../tools/serve.mjs', import.meta.url).pathname, String(port)])
await new Promise((done) => setTimeout(done, 500))
const middle = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]

/** Resident megabytes of the processes whose arguments name this profile, and what they started. */
function memory(profile) {
  const all = execFileSync('ps', ['-axo', 'pid=,ppid=,rss=,command='], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\n')
  const list = all.map((line) => /^\s*(\d+)\s+(\d+)\s+(\d+)\s(.*)$/.exec(line)).filter(Boolean)
  const ours = new Set(list.filter((it) => it[4].includes(profile)).map((it) => it[1]))
  for (let more = true; more; ) {
    more = false
    for (const it of list) if (ours.has(it[2]) && !ours.has(it[1])) more = !!ours.add(it[1])
  }
  return list.filter((it) => ours.has(it[1])).reduce((sum, it) => sum + Number(it[3]), 0) / 1024
}

const results = new Map()
let gpu = ''
for (let round = 0; round < rounds; round++) {
  for (const count of counts) {
    for (const side of round % 2 ? sides : [...sides].reverse()) {
      const profile = mkdtempSync(`${tmpdir()}/many-`)
      const context = await chromium.launchPersistentContext(profile, {
        channel: 'chromium', viewport: { width: 2980, height: 2780 }, args: process.platform === 'darwin' ? ['--use-angle=metal', '--enable-gpu'] : ['--enable-gpu'],
      }) // prettier-ignore
      const page = context.pages()[0]
      page.on('pageerror', (error) => console.log(`${side}: ${error.message}`))
      gpu ||= await page.evaluate(() => {
        const context = document.createElement('canvas').getContext('webgl2')
        const info = context?.getExtension('WEBGL_debug_renderer_info')
        return info ? context.getParameter(info.UNMASKED_RENDERER_WEBGL) : 'none'
      })
      await page.goto(`http://127.0.0.1:${port}/xterm.css`)
      await page.waitForTimeout(300)
      const empty = memory(profile)
      await page.goto(`http://127.0.0.1:${port}/many.html?side=${side}&count=${count}`)
      await page.waitForFunction(() => window.run)
      const cdp = await context.newCDPSession(page)
      await cdp.send('Performance.enable')
      const metrics = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((it) => [it.name, it.value]))
      await page.evaluate(() => window.run(30))
      const before = await metrics()
      const { between, lost, same } = await page.evaluate(() => window.run(180))
      const after = await metrics()
      if (!same) console.log(`${side}: not every terminal has the last screen`)
      const time = after.Timestamp - before.Timestamp
      const key = `${count} | ${side}`
      if (!results.has(key)) results.set(key, [])
      results.get(key).push({
        fps: 1000 / (between.reduce((sum, it) => sum + it) / between.length),
        script: ((after.ScriptDuration - before.ScriptDuration) / time) * 100,
        main: ((after.TaskDuration - before.TaskDuration) / time) * 100,
        memory: memory(profile) - empty,
        lost,
      })
      if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}/${side}-${count}.png` })
      await context.close()
    }
  }
}
server.kill()
console.log(`GPU: ${gpu}, ${rounds} rounds, medians\n| terminals | | frames/s | script, % | main thread, % | memory, MB | lost contexts |\n|---|---|---|---|---|---|---|`)
for (const [key, list] of results) {
  const of = (name) => middle(list.map((it) => it[name])).toFixed(0)
  console.log(`| ${key} | ${['fps', 'script', 'main', 'memory', 'lost'].map(of).join(' | ')} |`)
}
