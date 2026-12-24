import { expect, test } from '@playwright/test'

test('the site draws its stream, tells of the mouse, and fits a phone', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/site.html')
  await expect(page.locator('#stream canvas').first()).toBeVisible()
  await page.mouse.move(700, 150)
  await page.mouse.move(800, 200)
  await expect(page.locator('#report')).toHaveText(/ESC \[ < 35 ; \d+ ; \d+ M/)
  await page.click('[data-scene=peaks]')
  await expect(page.locator('[data-scene=peaks]')).toHaveAttribute('aria-pressed', 'true')
  await page.click('#t-flutter')
  await expect(page.locator('#i-flutter')).toBeVisible()
  await expect(page.locator('#i-web')).toBeHidden()
  await page.keyboard.press('ArrowRight')
  await expect(page.locator('#t-android')).toBeFocused()
  await page.setViewportSize({ width: 360, height: 740 })
  for (const tab of await page.locator('[role=tab]').all()) {
    await tab.click()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
  }
  expect(errors).toEqual([])
})

test('the Korean comparison and the wall of terminals are alive', async ({ page }) => {
  await page.goto('/site.html')
  await page.locator('#play').scrollIntoViewIfNeeded()
  await expect(page.locator('#version')).not.toBeEmpty()
  await page.click('#play')
  await expect(page.locator('#yeoul-got')).toHaveText('안녕하세요⏎', { timeout: 15000 })
  await expect(page.locator('#xterm-got')).toHaveText('ㅇㄴㅎ세요⏎')
  await page.locator('#wall').scrollIntoViewIfNeeded()
  await expect(page.locator('#wall canvas')).toHaveCount(24)
  await expect(page.locator('#rate')).toHaveText(/^\d+$/)
})

test('Bubble Tea runs, and takes what is typed', async ({ page, request }) => {
  test.skip(!(await request.get('/tea/wasm_exec.js')).ok(), 'made by tools/tea.sh')
  await page.goto('/site.html')
  await page.locator('#charm').scrollIntoViewIfNeeded()
  // What a screen reader is told.
  const says = () => page.locator('#tea [role=list]').innerText()
  await expect.poll(says, { timeout: 20000 }).toContain('Drag to move')
  await page.click('[data-tea=chat]')
  await expect.poll(says, { timeout: 20000 }).toContain('You: Type here, 한글도 됩니다')
  await page.keyboard.type('hello')
  await page.keyboard.press('Enter')
  await expect.poll(says).toContain('You: hello')
})
