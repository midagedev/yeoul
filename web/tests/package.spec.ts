// What `tools/pack.mjs` makes, as an app would have it.
import { expect, test, type Page } from '@playwright/test'
import type * as yeoul from '../package/index'

declare global {
  interface Window {
    yeoul: typeof yeoul
  }
}

async function open(page: Page): Promise<void> {
  await page.goto('/package.html')
  await page.waitForFunction(() => window.yeoul)
}

test('a terminal fills its element and follows it', async ({ page }) => {
  await open(page)
  const got = await page.evaluate(async () => {
    const parent = document.getElementById('terminal')!
    const terminal = await window.yeoul.createTerminal(parent, { fontSize: 13, cols: undefined })
    const first = [terminal.cols, terminal.rows]
    const sizes: number[][] = []
    const event = terminal.onResize(({ cols, rows }) => sizes.push([cols, rows]))
    parent.style.width = '300px'
    await new Promise((done) => setTimeout(done, 300))
    const second = [terminal.cols, terminal.rows]
    event.dispose()
    parent.style.width = '600px'
    await new Promise((done) => setTimeout(done, 300))
    const third = [terminal.cols, terminal.rows]
    terminal.dispose()
    return { first, second, third, sizes, left: parent.childElementCount }
  })
  expect(got.first[0]).toBeGreaterThan(40)
  expect(got.second[0]).toBeLessThan(got.first[0]! / 1.8)
  expect(got.second[1]).toBe(got.first[1])
  expect(got.third).toEqual(got.first)
  expect(got.sizes).toEqual([got.second])
  expect(got.left).toBe(0)
})

test('a host gets keys, answers and the size, and hears of all the output', async ({ page }) => {
  await open(page)
  await page.evaluate(async () => {
    const terminal = await window.yeoul.createTerminal(document.getElementById('terminal'))
    const log = { written: '', sizes: [] as number[][], told: [] as number[], size: [terminal.cols, terminal.rows] }
    const link = terminal.connect({
      write: (text) => void (log.written += text),
      resize: (cols, rows) => log.sizes.push([cols, rows]),
      acknowledge: (bytes) => log.told.push(bytes),
    })
    Object.assign(window, { log, link, terminal })
    // A character in two messages, and the kinds that a message can have.
    link.output(new Uint8Array([0xed, 0x95]))
    link.output([0x9c])
    link.output(new TextEncoder().encode('\x1b[6n').buffer as ArrayBuffer)
    link.output(new Uint8Array(100_000).fill(0x61))
    terminal.focus()
  })
  await page.keyboard.type('ls')
  await page.keyboard.press('Enter')
  type Log = { written: string; sizes: number[][]; told: number[]; size: number[] }
  await expect.poll(() => page.evaluate(() => (window as unknown as { log: Log }).log.written)).toBe('\x1b[1;3Rls\r')
  const log = await page.evaluate(async () => {
    const { log, link } = window as unknown as { log: Log; link: { output(data: number[]): void; dispose(): void } }
    link.output([0x62])
    await new Promise((done) => setTimeout(done, 50))
    link.dispose()
    link.output([0x63])
    await new Promise((done) => setTimeout(done, 50))
    return log
  })
  expect(log.sizes).toEqual([log.size])
  expect(log.told).toEqual([100_007, 1])
})

test('a program can neither use the clipboard nor open a link by itself', async ({ page }) => {
  await open(page)
  const got = await page.evaluate(async () => {
    const opened: string[] = []
    window.open = (url) => (opened.push(String(url)), null)
    const terminal = await window.yeoul.createTerminal(document.getElementById('terminal'))
    const copies: { text: string; by: string }[] = []
    terminal.onCopy((copy) => copies.push(copy))
    terminal.write('\x1b]52;c;aGk=\x07\x1b]8;;https://example.com\x07link\x1b]8;;\x07')
    return { opened, copies, text: terminal.view.lineOn(0)?.text.trimEnd() }
  })
  expect(got).toEqual({ opened: [], copies: [{ text: 'hi', by: 'program' }], text: 'link' })
})
