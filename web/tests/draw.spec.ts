// What is on the canvas, pixel by pixel.
import { expect, test, type Page } from '@playwright/test'

async function open(page: Page, query = 'silent') {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(String(error)))
  await page.goto(`/?${query}`)
  // Until the page is laid out: another number of rows is a reason to draw even what is only half done.
  await page.waitForFunction(() => {
    const view = window.demo?.view
    const fits = view?.proposal()
    return fits && fits.cols === view.cols && fits.rows === view.rows
  })
  return errors
}

/** Writes and waits until it is drawn. */
async function draw(page: Page, text: string) {
  await page.evaluate(async (text) => {
    window.demo.view.write(text)
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  }, text)
}

/** Whether each pixel of a rectangle in device pixels has anything on the ground. */
async function ink(page: Page, x: number, y: number, w: number, h: number): Promise<boolean[][]> {
  return page.evaluate(([x, y, w, h]) => {
    const { screen } = window.demo.view
    const copy = document.createElement('canvas')
    copy.width = screen.width
    copy.height = screen.height
    const context = copy.getContext('2d')!
    context.drawImage(screen, 0, 0)
    const { data } = context.getImageData(x!, y!, w!, h!)
    return Array.from({ length: h! }, (_, row) =>
      Array.from({ length: w! }, (_, col) => {
        const at = (row * w! + col) * 4
        return Math.abs(data[at]! - 16) + Math.abs(data[at + 1]! - 18) + Math.abs(data[at + 2]! - 20) > 60
      }),
    )
  }, [x, y, w, h])
}

const size = (page: Page) =>
  page.evaluate(() => {
    const { screen, cols, rows } = window.demo.view
    return { w: screen.width / cols, h: screen.height / rows }
  })

for (const scale of [1, 1.25, 2, 3]) {
  test.describe(`at ${scale} pixels`, () => {
    test.use({ deviceScaleFactor: scale })

    test('cells are whole pixels and lines meet between rows and columns', async ({ page }, info) => {
      const errors = await open(page)
      const { w, h } = await size(page)
      expect([w % 1, h % 1]).toEqual([0, 0])
      // Upright lines over 6 rows, a line over 6 columns, and blocks.
      await draw(page, `\x1b[?25l${'│┃║█\r\n'.repeat(6)}──────\r\n━━━━━━\r\n══════`)
      for (const col of [0, 1, 2, 3]) {
        const rows = await ink(page, col * w, 0, w, 6 * h)
        expect(rows.filter((row) => !row.includes(true)), `column ${col}`).toEqual([])
      }
      for (const row of [6, 7, 8]) {
        const pixels = await ink(page, 0, row * h, 6 * w, h)
        const line = pixels.find((row) => row.includes(true))!
        expect(line.every(Boolean), `row ${row}`).toBe(true)
      }
      expect((await ink(page, 3 * w, 0, w, 6 * h)).flat().every(Boolean)).toBe(true)
      expect(errors).toEqual([])
      await draw(page, `\x1bc${await page.evaluate(() => window.demo.streams.sampler())}`)
      await page.screenshot({ path: `out/shots/sampler-${info.project.name}-${scale}.png`, clip: { x: 0, y: 30, width: 700, height: 280 } })
    })

    test('wide characters fill exactly two cells', async ({ page }) => {
      await open(page)
      const { w, h } = await size(page)
      await draw(page, '\x1b[?25l한|글|漢|か|🙂|\r\n')
      for (let at = 0; at < 5; at++) {
        // The bar after each is where the grid has it, and nothing of the character is in the bar's cell.
        const bar = await ink(page, (at * 3 + 2) * w, 0, w, h)
        const alone = await ink(page, 2 * w, 0, w, h)
        expect(bar).toEqual(alone)
        const glyph = await ink(page, at * 3 * w, 0, 2 * w, h)
        const columns = Array.from({ length: 2 * w }, (_, col) => glyph.some((row) => row[col]))
        const [left, right] = [columns.indexOf(true), 2 * w - 1 - columns.lastIndexOf(true)]
        // In the middle, give or take the shape of the character itself.
        expect(Math.abs(left - right), `character ${at}`).toBeLessThanOrEqual(Math.ceil(w * 0.45))
      }
    })
  })
}

test('long runs of ASCII do not drift from their cells', async ({ page }) => {
  await open(page)
  const { w, h } = await size(page)
  const cols = await page.evaluate(() => window.demo.view.cols)
  await draw(page, `\x1b[?25l${'|'.repeat(cols)}`)
  const row = (await ink(page, 0, 0, cols * w, h))[Math.floor(h / 2)]!
  const first = row.slice(0, w)
  for (let col = 1; col < cols; col++) expect(row.slice(col * w, (col + 1) * w), `column ${col}`).toEqual(first)
})

test('only rows that changed are drawn, and nothing is left behind', async ({ page }) => {
  await open(page)
  const { w, h } = await size(page)
  await draw(page, '\x1b[?25lgjpqy|ÅÉ\r\nAAAA')
  await draw(page, '\x1b[H\x1b[2K')
  expect((await ink(page, 0, 0, 20 * w, h)).flat()).not.toContain(true)
  expect((await ink(page, 0, h, 4 * w, h)).flat()).toContain(true)
})

test('a program that is drawing is not shown until it is done, or stuck', async ({ page }) => {
  await open(page)
  const { w, h } = await size(page)
  const filled = async () => (await ink(page, 0, 0, w, h)).flat().every(Boolean)
  await draw(page, '\x1b[?25l\x1b[?2026h█')
  expect(await filled()).toBe(false)
  // Nor when a font arrives in between.
  await page.evaluate(() => window.demo.view.setFont({ fontSize: 13 }))
  expect(await filled()).toBe(false)
  await draw(page, '\x1b[?2026l')
  expect(await filled()).toBe(true)
  await draw(page, '\x1b[?2026h\r ')
  expect(await filled()).toBe(true)
  await expect.poll(filled, { timeout: 3000 }).toBe(false)
})

test('the scrollback stays in place under new output', async ({ page }) => {
  await open(page)
  const top = () => page.evaluate(() => {
    const { view } = window.demo
    return String.fromCharCode(...view.engine.row(0)!.cells.slice(0, 8)).trim()
  })
  await draw(page, Array.from({ length: 200 }, (_, at) => `line${at}\r\n`).join(''))
  await page.mouse.move(300, 300)
  await page.mouse.wheel(0, -400)
  await page.waitForTimeout(100)
  const before = await top()
  await draw(page, 'more\r\nand more\r\n')
  expect(await top()).toBe(before)
  await page.evaluate(() => window.demo.view.focus())
  await page.keyboard.type('x')
  await page.waitForTimeout(100)
  expect(await top()).not.toBe(before)
})

test('another font size and another width', async ({ page }) => {
  const errors = await open(page)
  const before = await size(page)
  await draw(page, 'x'.repeat(300))
  await page.fill('#size', '20')
  await page.locator('#size').press('Tab')
  await page.setViewportSize({ width: 600, height: 400 })
  await expect.poll(async () => (await size(page)).w).toBeGreaterThan(before.w)
  const text = await page.evaluate(() => {
    const { view } = window.demo
    view.selectAll()
    return view.selectedText().trim()
  })
  expect(text).toBe('x'.repeat(300))
  expect(errors).toEqual([])
})

test('a screen reader gets the text', async ({ page }) => {
  await open(page)
  await page.check('#reader')
  await draw(page, 'first line\r\n한글 줄\r\n')
  await expect(page.locator('.yeoul-rows [role=listitem]').nth(1)).toHaveText('한글 줄')
  await expect(page.locator('.yeoul-live')).toContainText('first line')
})

test('a broken engine is replaced', async ({ page }) => {
  await open(page)
  const works = await page.evaluate(() => {
    const { view } = window.demo
    const { engine } = view
    // As if it had run into a bug.
    engine.feed = () => {
      throw new WebAssembly.RuntimeError('unreachable')
    }
    view.write('lost')
    view.write('back')
    return view.engine !== engine && view.engine.read(0)!.cells[0] === 98
  })
  expect(works).toBe(true)
})
