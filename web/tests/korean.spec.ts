import { expect, test } from '@playwright/test'

test('the page about Korean plays what Safari does', async ({ page }) => {
  await page.goto('/korean.html')
  await expect(page.locator('#version')).not.toBeEmpty()
  for (let time = 0; time < 2; time++) {
    await page.click('#play')
    await expect(page.locator('#play')).toBeEnabled({ timeout: 15000 })
    // Each syllable's first letter, as in the report.
    await expect(page.locator('#xterm-got')).toHaveText('ㅇㄴㅎ세요⏎')
    await expect(page.locator('#yeoul-got')).toHaveText('안녕하세요⏎')
  }
})
