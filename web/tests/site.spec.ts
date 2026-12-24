import { expect, test } from '@playwright/test'

test('the site draws its stream, tells of the mouse, and fits a phone', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto('/site.html')
  await expect(page.locator('#stream canvas').first()).toBeVisible()
  await page.mouse.move(200, 150)
  await page.mouse.move(400, 200)
  await expect(page.locator('#report')).toHaveText(/ESC \[ < 35 ; \d+ ; \d+ M/)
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
