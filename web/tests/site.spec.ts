import { expect, test } from '@playwright/test'

test('the site draws its stream, tells of the mouse, and fits a phone', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/site.html')
  await expect(page.locator('#stream canvas').first()).toBeVisible()
  await expect(page.locator('#live')).toHaveText(/WebAssembly.* \d+×\d+ cells · \d+ a second/)
  await page.mouse.move(700, 150)
  await page.mouse.move(800, 200)
  await expect(page.locator('#report')).toHaveText(/ESC \[ < 35 ; \d+ ; \d+ M/)
  // Without WebGL, as in Firefox on a machine without a screen, there is one picture and nothing to choose.
  if (await page.evaluate(() => !!document.createElement('canvas').getContext('webgl2'))) {
    await page.click('[data-scene=peaks]')
    await expect(page.locator('[data-scene=peaks]')).toHaveAttribute('aria-pressed', 'true')
  } else await expect(page.locator('[data-scene=peaks]')).toBeHidden()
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

test('a finger scrolls the page up and down, and drags the picture sideways', async ({ browser, browserName, baseURL }) => {
  test.skip(browserName !== 'chromium', 'only its protocol has real fingers')
  const context = await browser.newContext({ baseURL, viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true })
  const page = await context.newPage()
  await page.goto('/site.html')
  await expect(page.locator('#stream canvas').first()).toBeVisible()
  const protocol = await context.newCDPSession(page)
  const swipe = async (from: [number, number], to: [number, number]) => {
    const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', part?: number) =>
      protocol.send('Input.dispatchTouchEvent', { type, touchPoints: part === undefined ? [] : [{ x: from[0] + (to[0] - from[0]) * part, y: from[1] + (to[1] - from[1]) * part }] })
    await send('touchStart', 0)
    for (let i = 1; i <= 10; i++) await send('touchMove', i / 10)
    await send('touchEnd')
  }
  const before = await page.locator('#report').textContent()
  await swipe([60, 300], [330, 308])
  await expect(page.locator('#report')).toHaveText(/ESC \[ < 0 ; \d+ ; \d+ m/)
  expect(await page.locator('#report').textContent()).not.toBe(before)
  expect(await page.evaluate(() => scrollY)).toBe(0)
  await swipe([200, 500], [200, 200])
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(100)
  await context.close()
})

test('it moves by itself, and a button stops it and lets it go on', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, viewport: { width: 390, height: 740 }, reducedMotion: 'reduce' })
  const page = await context.newPage()
  await page.goto('/site.html')
  await expect(page.locator('#live')).toHaveText(/ (9\d|10\d)×\d+ cells · \d+ a second/)
  const picture = () => page.evaluate(() => new Promise<string>((done) => requestAnimationFrame(() => done(document.querySelector<HTMLCanvasElement>('#stream canvas')!.toDataURL()))))
  await page.getByRole('button', { name: 'Pause', exact: true }).click()
  await page.waitForTimeout(200)
  const first = await picture()
  await page.waitForTimeout(400)
  expect(await picture()).toBe(first)
  await page.getByRole('button', { name: 'Play', exact: true }).click()
  await expect.poll(async () => (await picture()) !== first).toBe(true)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  await context.close()
})

test('where the browser takes WebGL back, the picture goes on without', async ({ page }) => {
  await page.addInitScript(() => {
    const get = HTMLCanvasElement.prototype.getContext
    const all: WebGL2RenderingContext[] = ((window as unknown as { all: unknown }).all = [])
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...how: Parameters<typeof get>) {
      const it = get.apply(this, how)
      if (it instanceof WebGL2RenderingContext) all.push(it)
      return it
    } as typeof get
  })
  await page.goto('/site.html')
  await expect(page.locator('#live')).toBeVisible()
  test.skip(await page.locator('#motion').evaluate(() => (window as unknown as { all: unknown[] }).all.length === 0), 'no WebGL here')
  await page.evaluate(() => (window as unknown as { all: WebGL2RenderingContext[] }).all[0]!.getExtension('WEBGL_lose_context')!.loseContext())
  await expect(page.locator('[data-scene=peaks]')).toBeHidden()
  const picture = () => page.evaluate(() => document.querySelector<HTMLCanvasElement>('#stream canvas')!.toDataURL())
  const first = await picture()
  await expect.poll(async () => (await picture()) !== first).toBe(true)
})

test('first pictures that take long do not stop the motion', async ({ page }) => {
  await page.addInitScript(() => {
    const read = WebGL2RenderingContext.prototype.readPixels as (...all: unknown[]) => void
    let first = 8
    const counts = window as unknown as { read: number }
    counts.read = 0
    WebGL2RenderingContext.prototype.readPixels = function (this: WebGL2RenderingContext, ...all: unknown[]) {
      const start = performance.now()
      if (first && first--) while (performance.now() - start < 180);
      counts.read++
      read.apply(this, all)
    }
  })
  await page.goto('/site.html')
  // By then the page knows whether there is WebGL.
  await expect(page.locator('#live')).toHaveText(/\d+×\d+/)
  test.skip(await page.locator('[data-scene=peaks]').isHidden(), 'no WebGL here')
  await expect.poll(() => page.evaluate(() => (window as unknown as { read: number }).read), { timeout: 20000 }).toBeGreaterThan(24)
  await expect(page.getByRole('button', { name: 'Pause', exact: true })).toBeVisible()
})
