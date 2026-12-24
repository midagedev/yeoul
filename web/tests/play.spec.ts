import { expect, test, type Page } from '@playwright/test'

const steps = (page: Page, side: 'xterm' | 'yeoul') => page.locator(`#${side}-pane .steps li`)
const got = (page: Page, side: 'xterm' | 'yeoul') => page.locator(`#${side}-pane output`)

test('안녕하세요 as Safari sends it: what each program gets', async ({ page }) => {
  await page.goto('/hangul-play.html')
  await expect(got(page, 'yeoul')).toHaveText('안녕하세요')
  await expect(got(page, 'xterm')).toHaveText('ㅇㄴㅎ세요')
  const cells = ['3→5', '3→5', '3→5', '5→7', '5→7', '5→7', '7→9', '7→9', '7→9', '9→11', '9→11', '11→13']
  expect(await steps(page, 'yeoul').allTextContents()).toEqual([...'ㅇ아안ㄴ녀녕ㅎ하핫세셍요'].map((text, at) => text + cells[at]))
  expect(await steps(page, 'xterm').allTextContents()).toEqual([...'ㅇㅇㅇㄴㄴㄴㅎㅎㅎ세세요'].map((text, at) => text + cells[at]))
})

test('a syllable that gets its last letters, as Chrome sends it, stays in its cells in both', async ({ page }) => {
  await page.goto('/hangul-play.html?play=batchim')
  for (const side of ['xterm', 'yeoul'] as const) await expect(got(page, side)).toHaveText('값이 닭')
  const all = ['ㄱ3→5', '가3→5', '갑3→5', '값3→5', 'ㅇ5→7', '이5→7', 'ㄷ8→10', '다8→10', '달8→10', '닭8→10']
  expect(await steps(page, 'yeoul').allTextContents()).toEqual(all)
  expect(await steps(page, 'xterm').allTextContents()).toEqual(all.map((text) => text.replace(/→\d+/, '→–')))
})

test('a last letter that moves on, and typing in the middle of a line', async ({ page }) => {
  await page.goto('/hangul-play.html?play=move')
  for (const side of ['xterm', 'yeoul'] as const) await expect(got(page, side)).toHaveText('하나')
  expect(await steps(page, 'yeoul').allTextContents()).toEqual(['ㅎ3→5', '하3→5', '한3→5', '나5→7'])
  await page.click('[data-play=middle]')
  for (const side of ['xterm', 'yeoul'] as const) await expect(got(page, side)).toHaveText('터미널 한글 입력')
  expect(await steps(page, 'yeoul').allTextContents()).toEqual(['ㅎ10→12', '하10→12', '한10→12', 'ㄱ12→14', '그12→14', '글12→14'])
})

test('what Chromium does by itself is what the page plays, and the cursor is drawn where the page says', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium can be told to compose')
  await page.goto('/hangul-play.html?play=none')
  await page.waitForSelector('[data-ready]')
  const cdp = await page.context().newCDPSession(page)
  /** The first column of pixels of the first row that has the colour of the cursor from its top to its bottom, as a cell. */
  const drawn = () =>
    page.evaluate(() => {
      const canvas = document.querySelector<HTMLCanvasElement>('#yeoul-pane canvas')!
      const copy = document.createElement('canvas')
      copy.width = canvas.width
      copy.height = canvas.height
      const c = copy.getContext('2d')!
      c.drawImage(canvas, 0, 0)
      const ruler = document.querySelector<HTMLElement>('#yeoul-pane .ruler')!
      const cell = Number.parseFloat(getComputedStyle(ruler).getPropertyValue('--cell')) * devicePixelRatio
      const height = Math.floor(ruler.getBoundingClientRect().height * devicePixelRatio)
      for (let x = 0; x < copy.width; x++) {
        const { data } = c.getImageData(x, 0, 1, height)
        if (data[0]! > 100 && data.every((value, at) => value === data[at % 4])) return Math.round((x / cell) * 10) / 10 + 1
      }
      return null
    })
  for (const side of ['xterm', 'yeoul'] as const) {
    await page.locator(`#${side}-pane textarea`).focus()
    for (const text of ['ㄱ', '가', '갑', '값']) {
      await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', windowsVirtualKeyCode: 229, code: 'KeyA', key: 'Process' })
      await cdp.send('Input.imeSetComposition', { text, selectionStart: 1, selectionEnd: 1 })
      await expect(steps(page, side).last()).toHaveText(`${text}3→${side === 'yeoul' ? 5 : '–'}`)
      if (side === 'yeoul') expect(await drawn()).toBe(5)
      await expect(got(page, side)).toHaveText('–')
    }
    await cdp.send('Input.insertText', { text: '값' })
    await expect(got(page, side)).toHaveText('값')
  }
})

test('a finger on either terminal brings the keyboard, in the middle of the playing too, and what is typed arrives', async ({ browser, browserName }) => {
  test.skip(browserName === 'firefox', 'it has no touch here')
  const context = await browser.newContext({ hasTouch: true, viewport: { width: 393, height: 760 } })
  const page = await context.newPage()
  await page.goto('/hangul-play.html')
  await expect(steps(page, 'yeoul')).toHaveCount(2)
  for (const side of ['yeoul', 'xterm'] as const) {
    await page.locator(`#${side}-pane .stage`).tap()
    await expect(page.locator(`#${side}-pane textarea`)).toBeFocused()
    await page.keyboard.type('ls')
    await expect(got(page, side)).toHaveText('ls')
  }
  // As the Korean keyboard of iOS has it: it takes away what it typed, and types the syllable that grew.
  await page.locator('#yeoul-pane .stage').tap()
  await page.locator('#yeoul-pane textarea').evaluate(async (field: HTMLTextAreaElement) => {
    const base = field.value
    for (const text of ['ㅎ', '하', '한']) {
      if (text !== 'ㅎ') {
        field.value = base
        field.dispatchEvent(new InputEvent('input', { inputType: 'deleteContentBackward', bubbles: true }))
      }
      field.value = base + text
      field.dispatchEvent(new InputEvent('input', { inputType: 'insertText', data: text, bubbles: true }))
      await new Promise((done) => setTimeout(done, 80))
    }
  })
  expect(await steps(page, 'yeoul').allTextContents()).toEqual(['ㅎ5→7', '하5→7', '한5→7'])
  await context.close()
})

test('with the code for xterm.js it gets every syllable, and Chrome is as before', async ({ page }) => {
  await page.goto('/hangul-play.html')
  await page.click('#fix')
  await expect(page.locator('#fixed')).toBeVisible()
  await expect(got(page, 'yeoul')).toHaveText('안녕하세요')
  await expect(got(page, 'xterm')).toHaveText('안녕하세요')
  // A second line, after Enter has emptied the field.
  const field = page.locator('#xterm-pane textarea')
  await expect(page.locator('[data-play][aria-pressed=true]')).toHaveCount(0)
  await field.focus()
  await page.keyboard.type('a')
  await field.evaluate(async (field: HTMLTextAreaElement) => {
    const base = field.value
    const input = async (inputType: string, data: string | null, value: string) => {
      field.value = base + value
      field.dispatchEvent(new InputEvent('input', { inputType, data, bubbles: true, composed: true }))
      await new Promise((done) => setTimeout(done, 20))
    }
    // As iOS has it, where the key may come first.
    for (const [key, text] of [['ㅎ', 'ㅎ'], ['ㅏ', '하'], ['ㄴ', '한']] as const) {
      field.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
      if (text !== 'ㅎ') await input('deleteContentBackward', null, '')
      await input('insertText', text, text)
      field.dispatchEvent(new KeyboardEvent('keyup', { key, bubbles: true }))
    }
  })
  await expect(got(page, 'xterm')).toHaveText('a한')
  await page.keyboard.press('Backspace')
  await expect(got(page, 'xterm')).toHaveText('a')
  for (const [name, text] of [['batchim', '값이 닭'], ['middle', '터미널 한글 입력']] as const) {
    await page.click(`[data-play=${name}]`)
    await expect(got(page, 'xterm')).toHaveText(text)
  }
})
