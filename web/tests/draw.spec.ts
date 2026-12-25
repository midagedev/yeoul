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

test('text can be read on what is behind it if the page asks for that', async ({ page }) => {
  await open(page)
  const colors = async (contrast: number) => {
    await page.evaluate((contrast) => {
      const { view } = window.demo
      view.setTheme(view.settings.theme, contrast)
    }, contrast)
    // Dark blue on black in blocks, and as text. A column lies between them: the edge of an M can reach into the one before it.
    await draw(page, '\x1b[2J\x1b[H\x1b[?25l\x1b[38;2;0;0;60;48;2;0;0;0m████ MMMM\x1b[0m')
    const { w, h } = await size(page)
    return page.evaluate(([w, h]) => {
      const copy = document.createElement('canvas')
      const { screen } = window.demo.view
      copy.width = screen.width
      copy.height = screen.height
      const context = copy.getContext('2d')!
      context.drawImage(screen, 0, 0)
      const most = (x: number) => {
        const { data } = context.getImageData(x, 0, 4 * w!, h!)
        let most = 0
        for (let i = 0; i < data.length; i += 4) most = Math.max(most, data[i]! + data[i + 1]! + data[i + 2]!)
        return most
      }
      return [most(0), most(5 * w!)]
    }, [w, h])
  }
  const [block, text] = await colors(1)
  expect(block).toBe(60)
  expect(text).toBeLessThanOrEqual(62)
  const [still, clear] = await colors(4.5)
  expect(still).toBe(60)
  expect(clear).toBeGreaterThan(250)
})

test('a page can put in a picture of another size, select in it, and show a cursor without a field', async ({ page }) => {
  await open(page)
  const got = await page.evaluate(async () => {
    const { view } = window.demo
    const frame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    view.write('old line\r\n'.repeat(200))
    await frame()
    view.replace(46, 20, new TextEncoder().encode('above\r\n'.repeat(30) + 'two words here'))
    await frame()
    const box = view.screen.getBoundingClientRect()
    const { width, height } = view.cell
    const at = (row: number, col: number): [number, number] => [box.left + (col + 0.5) * width, box.top + (row + 0.5) * height]
    const word = view.selectAt(...at(19, 5), 'word')
    const first = view.selectedText()
    const end = view.moveSelection('to', ...at(19, 13))
    const more = view.selectedText()
    const other = view.moveSelection('to', ...at(19, 0))
    const back = view.selectedText()
    return { size: [view.cols, view.rows], history: view.info.history, word, first, end, more, other, back, selected: view.selected }
  })
  expect(got).toEqual({
    size: [46, 20], history: 11, word: true, first: 'words', end: 'to', more: 'words here', other: 'from', back: 'two w',
    selected: { from: { row: 19, col: 0 }, to: { row: 19, col: got.selected!.to.col } },
  })
})

test('showing the size of the terminal does not change the room for it', async ({ page }) => {
  const errors = await open(page)
  // Where the line of settings wraps depends on the system's font, and so on its language. Some of these widths are there.
  const moved = await page.evaluate(() => {
    const { view } = window.demo
    const host = document.getElementById('host')!
    const heights = new Set<number>()
    const moved: number[] = []
    for (let width = 1000; width >= 600; width -= 3) {
      document.body.style.maxWidth = `${width}px`
      const all = [[116, 31], [20, 10], [8, 5]].map(([cols, rows]) => {
        view.resize(cols!, rows!)
        return host.getBoundingClientRect().height
      })
      heights.add(all[0]!)
      if (new Set(all).size > 1) moved.push(width)
    }
    return { wrapped: heights.size > 1, moved }
  })
  expect(moved).toEqual({ wrapped: true, moved: [] })
  expect(errors).toEqual([])
})

test('links have a line under them if the page asks for that, and can be found under a point', async ({ page }) => {
  await open(page)
  const got = await page.evaluate(async () => {
    const { view } = window.demo
    const rest = (time: number) => new Promise((done) => setTimeout(done, time))
    view.addLinks((text) => Array.from(text.matchAll(/https:\/\/[a-z./0-9]+/g), (it) => ({ start: it.index, end: it.index + it[0].length, activate() {} })))
    view.settings.markLinks = true
    view.resize(20, 10)
    view.write('\x1bc\x1b[?25l\x1b[Hgo https://a.example/0123456789 on\r\n\x1b]8;;https://b.example/\x07here\r\nand on\x1b]8;;\x07 no')
    await rest(400)
    const { width, height } = view.cell
    const box = view.screen.getBoundingClientRect()
    const at = (row: number, col: number) => view.linkAt(box.left + (col + 0.5) * width, box.top + (row + 0.5) * height)
    const copy = document.createElement('canvas')
    copy.width = view.screen.width
    copy.height = view.screen.height
    const context = copy.getContext('2d')!
    context.drawImage(view.screen, 0, 0)
    const [w, h] = [copy.width / 20, copy.height / 10]
    /** Whether some row of pixels in the lower half of a cell is all ink. */
    const lined = (row: number, col: number) => {
      const { data } = context.getImageData(col * w, row * h, w, h)
      for (let y = Math.floor(h * 0.6); y < h; y++) {
        let all = true
        for (let x = 0; x < w; x++) all &&= data[(y * w + x) * 4]! + data[(y * w + x) * 4 + 1]! > 200
        if (all) return true
      }
      return false
    }
    return { found: [at(0, 1), at(0, 5), at(1, 3), at(2, 1), at(3, 3), at(3, 8)], lines: [lined(0, 1), lined(0, 10), lined(1, 3), lined(2, 1), lined(3, 3), lined(3, 8)] }
  })
  const long = { uri: 'https://a.example/0123456789', text: 'https://a.example/0123456789', marked: false, end: { row: 1, col: 10 } }
  const own = { uri: 'https://b.example/', text: 'hereand on', marked: true, end: { row: 3, col: 5 } }
  expect(got).toEqual({ found: [null, long, long, own, own, null], lines: [false, true, true, true, true, false] })
})

test('pictures of kitty, sixel and iTerm2 are drawn in their cells, over and under text', async ({ page }) => {
  const errors = await open(page)
  const got = await page.evaluate(async (png) => {
    const { view } = window.demo
    const rest = (time: number) => new Promise((done) => setTimeout(done, time))
    const { width, height } = view.cell
    view.setPictures({ bytes: 1 << 24, cell: [10, 20] })
    view.resize(20, 10)
    const red = btoa(String.fromCharCode(...Array.from({ length: 20 * 20 * 3 }, (_, at) => (at % 3 ? 0 : 255))))
    const kitty = `\x1b_Ga=T,f=24,s=20,v=20,C=1;${red}\x1b\\`
    const behind = `\x1b_Ga=T,f=24,s=20,v=20,C=1,z=-1;${red}\x1b\\`
    const sixel = `\x1bPq"1;1;20;20#1;2;0;0;100${'#1!20~-'.repeat(3)}\x1b\\`
    const iterm = `\x1b]1337;File=inline=1;width=2;height=1:${png}\x07`
    const all = `\x1bc\x1b[?25l\x1b[H${kitty}\x1b[1;1Hx\x1b[3;1H${behind}\x1b[3;1H█\x1b[5;1H${sixel}\x1b[8;1H${iterm}`
    /** The colour near the right edge of a cell, as red, green and blue. */
    const look = (row: number, col: number) => {
      const copy = document.createElement('canvas')
      copy.width = view.screen.width
      copy.height = view.screen.height
      const context = copy.getContext('2d')!
      context.drawImage(view.screen, 0, 0)
      const { data } = context.getImageData(((col + 0.9) * copy.width) / view.cols, ((row + 0.1) * copy.height) / view.rows, 1, 1)
      return [...data.slice(0, 3)].map((it) => (it > 180 ? 1 : 0)).join('')
    }
    const here = () => [look(0, 1), look(0, 2), look(2, 1), look(2, 0), look(4, 0), look(7, 1)]
    view.write(all)
    await rest(300)
    const first = here()
    view.replace(20, 10, new TextEncoder().encode(all))
    await rest(300)
    const again = here()
    // Up by two rows, and with one gone.
    view.write('\x1b[10;1H\r\n\r\n')
    await rest(100)
    const moved = [look(0, 1), look(2, 0), look(5, 1), look(7, 1)]
    const box = view.screen.getBoundingClientRect()
    const at = (row: number, col: number) => view.pictureAt(box.left + (col + 0.5) * width, box.top + (row + 0.5) * height)
    const file = await at(5, 1)!.file
    const pixels = await at(2, 0)!.file
    const none = at(9, 9)
    view.write('\x1b[2J')
    await rest(100)
    return { first, again, moved, files: [file.type, file.size, pixels.type, pixels.size > 0], none, gone: look(5, 1) }
  }, 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAIAAAAC64paAAAAGUlEQVR4nGNg+M9APhrVPKp5VPOo5oHVDACjP46AujfqtQAAAABJRU5ErkJggg==')
  const shown = ['100', '000', '100', '111', '001', '010']
  expect(got).toEqual({ first: shown, again: shown, moved: ['100', '001', '010', '000'], files: ['image/png', 82, 'image/png', true], none: null, gone: '000' })
  expect(errors).toEqual([])
})

test('pictures go on into the rows beyond the screen', async ({ page }) => {
  const errors = await open(page)
  const got = await page.evaluate(async () => {
    const { view } = window.demo
    // A busy machine decodes a picture late, and then the rows beyond the screen have to be drawn again.
    const decode = window.createImageBitmap.bind(window) as (...all: unknown[]) => Promise<ImageBitmap>
    window.createImageBitmap = (async (...all: unknown[]) => {
      await rest(400)
      return decode(...all)
    }) as typeof window.createImageBitmap
    const rest = (time: number) => new Promise((done) => setTimeout(done, time))
    view.setPictures({ bytes: 1 << 24, cell: [10, 20] })
    view.resize(20, 10)
    view.setBeyond(2, 3)
    const red = btoa(String.fromCharCode(...Array.from({ length: 20 * 60 * 3 }, (_, at) => (at % 3 ? 0 : 255))))
    // Rows 15 to 17 of all, and 20 more below them.
    view.write(`\x1bc\x1b[?25l${'\r\n'.repeat(15)}\x1b_Ga=T,f=24,s=20,v=60,C=1;${red}\x1b\\${'\r\n'.repeat(22)}`)
    await rest(300)
    /** Which rows have the picture: those above the screen, on it, and below. */
    const rows = () => {
      const canvases = [...view.element.querySelectorAll<HTMLCanvasElement>('.yeoul-beyond')]
      return [canvases[0]!, view.screen, canvases[1]!].map((it, n) => {
        if (it.style.display === 'none') return ''
        const count = [2, view.rows, 3][n]!
        const copy = document.createElement('canvas')
        copy.width = it.width
        copy.height = it.height
        const context = copy.getContext('2d')!
        context.drawImage(it, 0, 0)
        return Array.from({ length: count }, (_, at) => (context.getImageData(4, ((at + 0.5) * it.height) / count, 1, 1).data[0]! > 180 ? '#' : '.')).join('')
      })
    }
    const { height } = view.cell
    const press = (row: number) => {
      const box = view.screen.getBoundingClientRect()
      return !!view.pictureAt(box.left + 4, box.top + (row + 0.5) * height)
    }
    const all: unknown[] = []
    // The first row in view is 28 at the end.
    for (const by of [-24, 4, 8, 2, 2, 8]) {
      view.scrollBy(by)
      // The view draws in the next frame, which a busy machine may give later than any time that one would wait.
      await new Promise((done) => requestAnimationFrame(done))
      await rest(80)
      for (let tries = 0; !all.length && tries < 100 && !rows().join('').includes('#'); tries++) await rest(50)
      all.push([view.info.offset, ...rows(), press(-1), press(9) || press(11)])
    }
    return all
  })
  expect(got).toEqual([
    [24, '..', '..........', '.##', false, true],
    [20, '..', '.......###', '...', false, true],
    [12, '.#', '##........', '...', true, false],
    [10, '##', '..........', '...', true, false],
    [8, '..', '..........', '...', false, false],
    [0, '', '..........', '', false, false],
  ])
  expect(errors).toEqual([])
})

test('a host can send pictures apart, once each and only those in view', async ({ page }) => {
  const errors = await open(page)
  const got = await page.evaluate(async () => {
    const { view } = window.demo
    const rest = (time: number) => new Promise((done) => setTimeout(done, time))
    const asked: string[] = []
    let most = 0
    let now = 0
    let fails = true
    // The head of a file, which has the size, and then a name.
    const stands = (name: string) => btoa(`\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x28\0\0\0\x28${name}`)
    const file = async (name: string) => {
      asked.push(name)
      most = Math.max(most, ++now)
      await rest(60)
      now--
      if (name === 'bad' && fails) throw new Error('it did not come')
      const canvas = new OffscreenCanvas(20, 20)
      const context = canvas.getContext('2d')!
      context.fillStyle = '#f00'
      context.fillRect(0, 0, 20, 20)
      return canvas.convertToBlob()
    }
    view.setPictures({
      bytes: 1 << 20, cell: [10, 20],
      load: (place) => {
        const name = new TextDecoder().decode(place.data.slice(24))
        return { name, file: () => file(name) }
      },
    })
    view.resize(20, 10)
    const one = (name: string) => `\x1b_Ga=T,f=100,C=1;${stands(name)}\x1b\\\r\n\r\n`
    const all = `\x1bc\x1b[?25l${one('old')}${'\r\n'.repeat(12)}${['a', 'b', 'bad'].map(one).join('')}`
    const red = () => {
      const copy = document.createElement('canvas')
      copy.width = view.screen.width
      copy.height = view.screen.height
      const context = copy.getContext('2d')!
      context.drawImage(view.screen, 0, 0)
      return Array.from({ length: 10 }, (_, at) => (context.getImageData(4, ((at + 0.5) * copy.height) / 10, 1, 1).data[0]! > 180 ? '#' : '.')).join('')
    }
    view.write(all)
    await rest(400)
    const first = [red(), asked.join()]
    const box = view.screen.getBoundingClientRect()
    const large = await view.pictureAt(box.left + 4, box.top + 3.5 * view.cell.height)!.file
    const pressed = [large.type, asked.length]
    fails = false
    view.replace(20, 10, new TextEncoder().encode(all))
    const at_once = red()
    await rest(300)
    return { first, pressed, at_once, again: [red(), asked.join()], most }
  })
  expect(got).toEqual({ first: ['...####...', 'a,b,bad'], pressed: ['image/png', 3], at_once: '...####...', again: ['...######.', 'a,b,bad,bad'], most: 2 })
  expect(errors).toEqual([])
})

test('the line under a point is whole, with the place in it', async ({ page }) => {
  await open(page)
  const got = await page.evaluate(async () => {
    const { view } = window.demo
    view.write('\x1bc\x1b[H가나 out/a long name.png\r\nb')
    // Draws at once, and the page fits it again soon.
    view.resize(10, 5)
    const { width, height } = view.cell
    const box = view.screen.getBoundingClientRect()
    const at = (row: number, col: number) => view.lineAt(box.left + (col + 0.5) * width, box.top + (row + 0.5) * height)
    return [at(0, 1), at(1, 2), at(3, 0), at(3, 5)].map((it) => it && [it.text, it.at, it.row, it.rows])
  })
  const text = '가나 out/a long name.png'
  expect(got).toEqual([[text, 0, 0, 3], [text, 10, 0, 3], ['b', 0, 3, 1], null])
})

test('rows beyond the screen are there while one reads in the scrollback, and only then', async ({ page }) => {
  const errors = await open(page)
  await page.evaluate(() => {
    const { view } = window.demo
    view.settings.markLinks = true
    view.addLinks((text) => [...text.matchAll(/https:\S+/g)].map((it) => ({ start: it.index, end: it.index + it[0].length, activate() {} })))
    view.setBeyond(2, 3)
  })
  await draw(page, Array.from({ length: 200 }, (_, n) => `row ${n} https://x.example/${n}`).join('\r\n'))
  const state = (by: number) => page.evaluate(async (by) => {
    const { view } = window.demo
    view.scrollBy(by)
    await new Promise((done) => setTimeout(done, 300))
    const box = view.screen.getBoundingClientRect()
    const high = view.cell.height
    const edges = [...document.querySelectorAll<HTMLCanvasElement>('.yeoul-beyond')].map((it) => {
      const { top, bottom } = it.getBoundingClientRect()
      return it.style.display === 'none' ? null : [Math.round((top - box.top) / high), Math.round((bottom - box.bottom) / high)]
    })
    const text = (row: number) => view.lineAt(box.left + 2, box.top + (row + 0.5) * high)?.text.split(' ')[1] ?? null
    const link = view.linkAt(box.left + 10 * view.cell.width, box.top + (view.rows + 0.5) * high)?.uri ?? null
    return { rows: view.rows, edges, first: text(0), above: text(-2), below: text(view.rows), last: text(view.rows + 2), over: text(view.rows + 3), link }
  }, by)
  const { rows, ...none } = await state(0)
  expect(none.edges).toEqual([null, null])
  expect([none.above, none.below]).toEqual([null, null])
  const some = await state(-20)
  const first = 200 - rows - 20
  expect(some.edges).toEqual([[-2, -rows], [rows, 3]])
  expect(some).toMatchObject({ first: `${first}`, above: `${first - 2}`, below: `${first + rows}`, last: `${first + rows + 2}`, over: null, link: `https://x.example/${first + rows}` })
  // What is there is drawn as the rows of the screen are: the same row once here and once there.
  const same = await page.evaluate(async () => {
    const { view } = window.demo
    const pixels = (canvas: HTMLCanvasElement, row: number) => {
      const copy = document.createElement('canvas')
      const high = view.screen.height / view.rows
      copy.width = canvas.width
      copy.height = high
      const context = copy.getContext('2d')!
      context.drawImage(canvas, 0, -row * high)
      return context.getImageData(0, 0, copy.width, high).data.join()
    }
    const below = [...document.querySelectorAll<HTMLCanvasElement>('.yeoul-beyond')][1]!
    const there = pixels(below, 1)
    view.scrollBy(2)
    await new Promise((done) => setTimeout(done, 300))
    return there === pixels(view.screen, view.rows - 1)
  })
  expect(same).toBe(true)
  expect((await state(-1000)).edges[0]).toBe(null)
  expect(errors).toEqual([])
})
