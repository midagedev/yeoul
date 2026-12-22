// node film.mjs OUT [SHELL_ADDRESS]: the frames of the picture in the README, as OUT/0001.png and so on, 15 a second.
//
// Everything is drawn by the demo's page, which `serve.mjs` has to serve. With the address that `shell.py` prints, the last
// part is Vim, running in the shell there. Then: img2webp -loop 0 -lossy -q 72 -m 4 -d 66 OUT/0*.png -o yeoul.webp, for the branch `media`.
// OUT/card.png is docs/card.png
import { mkdirSync } from 'node:fs'
import { chromium } from '@playwright/test'

const [out, shell] = process.argv.slice(2)
mkdirSync(out, { recursive: true })
const RATE = 15
const browser = await chromium.launch()
const context = await browser.newContext({ viewport: { width: 900, height: 600 }, deviceScaleFactor: 1.5 })
let count = 0
const open = async (address) => {
  const page = await context.newPage()
  await page.goto(address)
  await page.waitForFunction(() => window.demo)
  await page.addStyleTag({ content: 'header, nav { display: none !important } body { padding: 0 !important; max-width: none !important } main { border: 0 !important; border-radius: 0 !important }' })
  await page.waitForTimeout(300)
  return page
}
const shoot = async (page) => page.screenshot({ path: `${out}/${String(++count).padStart(4, '0')}.png` })

const page = await open('http://127.0.0.1:8155/?silent&size=15')
const cdp = await context.newCDPSession(page)
await page.evaluate(() => {
  const { view, water, streams } = window.demo
  const rows = 18
  window.frame = water(view.cols, rows)
  view.write(`${window.frame(0)}\r\n\r\n${streams.welcome()}$ `)
})
let clock = 0
const wait = async (seconds) => {
  for (let at = 0; at < seconds * RATE; at++) {
    clock += 1 / RATE
    await page.evaluate((clock) => window.demo.view.write(`\x1b7\x1b[H${window.frame(clock)}\x1b8`), clock)
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
    await shoot(page)
  }
}
await wait(3)
await page.evaluate(() => window.demo.view.focus())
// As an input method composes it, letter by letter.
for (const steps of ['ㅇ여', 'ㅇ우울', 'ㅇ으은', ' ', 'ㅎ흐', 'ㄹ르른', 'ㄷ다']) {
  for (const text of steps === ' ' ? [] : steps) {
    await cdp.send('Input.imeSetComposition', { text, selectionStart: 1, selectionEnd: 1 })
    await wait(0.14)
  }
  if (steps !== ' ') await cdp.send('Input.insertText', { text: steps.at(-1) })
  await page.evaluate((text) => window.demo.view.write(text), steps.at(-1))
}
await wait(1.6)

if (shell) {
  const program = await open(`${shell}&size=15`)
  const hold = async (seconds) => {
    for (let at = 0; at < seconds * RATE; at++) {
      await program.waitForTimeout(1000 / RATE / 3)
      await shoot(program)
    }
  }
  await program.evaluate(() => window.demo.view.focus())
  await program.keyboard.type("PS1='$ '; cd ../src; clear\n")
  await program.waitForTimeout(500)
  await program.keyboard.type('vim -u NONE -c "syntax on" -c "set nu hls is mouse=a nowrap ls=2 ru nosc bg=dark" -c "vsplit grid.rs" term.rs\n')
  await program.waitForTimeout(1200)
  await hold(0.9)
  for (let at = 0; at < 22; at++) { await program.keyboard.press('Control+e'); await hold(0.07) }
  await program.keyboard.type('/fn ')
  await hold(0.5)
  await program.keyboard.press('Enter')
  await hold(0.6)
  for (let at = 0; at < 5; at++) { await program.keyboard.press('n'); await hold(0.22) }
  await program.keyboard.type('V')
  for (let at = 0; at < 8; at++) { await program.keyboard.press('j'); await hold(0.07) }
  await hold(1.2)
}
// The picture that a link to the page or the repository shows.
await page.setViewportSize({ width: 1280, height: 640 })
await page.evaluate(() => {
  const { view, water } = window.demo
  view.setFont({ fontSize: 22 })
  view.fit()
  const text = '\x1b[1myeoul\x1b[0m  A terminal engine in Rust: bytes in, screen out.'
  view.write(`\x1bc\x1b[?25l${water(view.cols, view.rows - 3)(9)}\r\n\r\n${text}`)
})
await page.waitForTimeout(300)
await page.screenshot({ path: `${out}/card.png`, scale: 'css' })
await browser.close()
console.log(count)
