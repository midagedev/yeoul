import { expect, test } from '@playwright/test'

const steps = '#steps li'

test('a syllable that gets its last letters stays in its cells, and so does the cursor', async ({ page }) => {
  await page.goto('/hangul-play.html?play=batchim')
  await expect(page.locator('#got')).toHaveText('을')
  expect(await page.locator(steps).allTextContents()).toEqual(['ㄱ3→5', '가3→5', '갑3→5', '값3→5', 'ㅇ5→7', '이5→7', 'ㄷ8→10', '다8→10', '달8→10', '닭8→10', 'ㅇ10→12', '으10→12', '을10→12'])
})

test('a last letter that moves on, and typing in the middle of a line', async ({ page }) => {
  await page.goto('/hangul-play.html?play=move')
  await expect(page.locator('#got')).toHaveText('나')
  expect(await page.locator(steps).allTextContents()).toEqual(['ㅎ3→5', '하3→5', '한3→5', '나5→7'])
  await page.click('[data-play=middle]')
  await expect(page.locator(steps)).toHaveCount(6)
  expect(await page.locator(steps).allTextContents()).toEqual(['ㅎ10→12', '하10→12', '한10→12', 'ㄱ12→14', '그12→14', '글12→14'])
})

test('Chromium composes by itself, and the cursor is drawn where the page says', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium can be told to compose')
  await page.goto('/hangul-play.html?play=none')
  await page.waitForSelector('[data-ready]')
  await page.click('#clear')
  const cdp = await page.context().newCDPSession(page)
  /** The columns of pixels of the first row that have the colour of the cursor from its top to its bottom, as cells. */
  const drawn = () =>
    page.evaluate(() => {
      const canvas = document.querySelector<HTMLCanvasElement>('#terminal canvas')!
      const copy = document.createElement('canvas')
      copy.width = canvas.width
      copy.height = canvas.height
      const c = copy.getContext('2d')!
      c.drawImage(canvas, 0, 0)
      const cell = Number.parseFloat(getComputedStyle(document.getElementById('ruler')!).getPropertyValue('--cell')) * devicePixelRatio
      const height = Math.floor(document.getElementById('ruler')!.getBoundingClientRect().height * devicePixelRatio)
      for (let x = 0; x < copy.width; x++) {
        const { data } = c.getImageData(x, 0, 1, height)
        const same = data.every((value, at) => value === data[at % 4])
        if (same && data[0]! > 100) return Math.round((x / cell) * 10) / 10 + 1
      }
      return null
    })
  for (const text of ['ㄱ', '가', '갑', '값']) {
    await cdp.send('Input.imeSetComposition', { text, selectionStart: 1, selectionEnd: 1 })
    await expect(page.locator(steps).last()).toHaveText(`${text}3→5`)
    expect(await drawn()).toBe(5)
    await expect(page.locator('#got')).toHaveText('–')
  }
  await cdp.send('Input.insertText', { text: '값' })
  await expect(page.locator('#got')).toHaveText('값')
})
