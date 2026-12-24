// node film-korean.mjs OUT: the frames of the picture about Korean input, as OUT/0001.png and so on, 12 a second. `serve.mjs 8155` has to serve
// the page. Then: img2webp -loop 0 -lossy -q 80 -m 4 -d 83 OUT/*.png -o korean.webp, for the branch `media`.
import { mkdirSync } from 'node:fs'
import { chromium } from '@playwright/test'

const [out] = process.argv.slice(2)
mkdirSync(out, { recursive: true })
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 860, height: 700 }, deviceScaleFactor: 2 })
// The page waits between two events. Here a frame is taken in each wait.
await page.addInitScript(() => {
  const real = window.setTimeout
  window.setTimeout = (what, time) => (time === 60 ? (window.step = what, 0) : real(what, time))
})
await page.goto('http://127.0.0.1:8155/korean.html')
await page.waitForFunction(() => document.querySelector('#version').textContent)
await page.addStyleTag({ content: '.sides { padding: 20px; margin: 0; background: #15181b } body { padding: 0 } .side > div { height: 76px }' })
let count = 0
const shoot = async (times) => {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
  const picture = await page.locator('.sides').screenshot()
  const { writeFileSync } = await import('node:fs')
  for (let at = 0; at < times; at++) writeFileSync(`${out}/${String(++count).padStart(4, '0')}.png`, picture)
}
await page.click('#play')
await shoot(6)
while (await page.evaluate(() => { const it = window.step; window.step = undefined; it?.(); return Boolean(it) })) await shoot(2)
await shoot(30)
await browser.close()
console.log(count)
