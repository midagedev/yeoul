import { expect, test } from '@playwright/test'

for (const name of ['korean', 'hangul']) test(`${name}.html plays what Safari does`, async ({ page }) => {
  await page.goto(`/${name}.html`)
  await expect(page.locator('#version')).not.toBeEmpty()
  for (let time = 0; time < 2; time++) {
    await page.click('#play')
    await expect(page.locator('#play')).toBeEnabled({ timeout: 15000 })
    // Each syllable's first letter, as in the report.
    await expect(page.locator('#xterm-got')).toHaveText('ㅇㄴㅎ세요⏎')
    await expect(page.locator('#yeoul-got')).toHaveText('안녕하세요⏎')
  }
})
