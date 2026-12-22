import { expect, test } from '@playwright/test'

test('the page says which compiler made the engine, and changes to the other', async ({ page }) => {
  const modules: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('.wasm')) modules.push(new URL(request.url()).pathname)
  })
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  if (!(await page.request.get('/yeoul-rustc.wasm')).ok()) {
    await expect(page.locator('#compilers')).toBeHidden()
    return
  }
  await expect(page.locator('#compiler')).toHaveValue('rattle')
  await page.locator('#compiler').selectOption('rustc')
  await page.waitForURL(/compiler=rustc/)
  await page.waitForFunction(() => window.demo)
  await expect(page.locator('#compiler')).toHaveValue('rustc')
  expect(modules).toEqual(['/yeoul.wasm', '/yeoul-rustc.wasm'])
})
