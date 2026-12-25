// The wrappers of the npm package, in React's strict mode, which makes each component twice, and in a Svelte component.
import { expect, test } from '@playwright/test'
import type { Terminal } from '../package/index'

interface Page {
  react(): string[]
  svelte(): string[]
  larger(): void
  hide(): void
  handle?(): Terminal | null
  it: Terminal
  log: string[]
}

for (const framework of ['react', 'svelte'] as const) {
  test(`a terminal in ${framework} comes, changes and goes`, async ({ page }) => {
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
    await page.goto('/frameworks.html')
    await page.evaluate((name) => {
      const it = window as unknown as Page
      it.log = it[name]()
    }, framework)
    const log = () => page.evaluate(() => (window as unknown as Page).log)
    await expect.poll(log).toEqual(['ready'])
    // React sets the ref with the render after that.
    await page.waitForFunction(() => ((window as unknown as Page).handle?.() ?? (window as unknown as Page).it) === (window as unknown as Page).it && (window as unknown as Page).handle?.() !== null)
    const first = await page.evaluate(() => {
      const { it, handle } = window as unknown as Page
      it.focus()
      return { cols: it.cols, one: document.querySelectorAll('.yeoul').length, same: !handle || handle() === it }
    })
    expect(first).toEqual({ cols: expect.any(Number), one: 1, same: true })
    await page.keyboard.type('a')
    // The same terminal with another font, and the handler of the last render.
    await page.evaluate(() => (window as unknown as Page).larger())
    await expect.poll(() => page.evaluate(() => (window as unknown as Page).it.cols)).toBeLessThan(first.cols * 0.6)
    await page.keyboard.type('b')
    await expect.poll(log).toEqual(['ready', 'data 13 a', 'data 26 b'])
    await page.evaluate(() => (window as unknown as Page).hide())
    await expect.poll(log).toEqual(['ready', 'data 13 a', 'data 26 b', 'left'])
    expect(await page.evaluate(() => [document.querySelectorAll('.yeoul').length, (window as unknown as Page).handle?.() ?? null])).toEqual([0, null])
    expect(errors).toEqual([])
  })
}
