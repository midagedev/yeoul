import { expect, test } from '@playwright/test'

test('the sampler', async ({ page }, info) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(String(error)))
  await page.goto('/')
  await page.waitForFunction(() => window.demo)
  await page.waitForTimeout(300)
  await page.screenshot({ path: `out/shots/sampler-${info.project.name}.png` })
  expect(errors).toEqual([])
})
