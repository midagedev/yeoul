import { expect, test } from '@playwright/test'

for (const [name, address, lang] of [['site', '', 'en'], ['ko', 'ko.html', 'ko']]) { // prettier-ignore
  test(`what search engines get from ${name}.html`, async ({ page, request }) => {
    const html = await (await request.get(`/${name}.html`)).text()
    const data = JSON.parse(html.match(/<script type="application\/ld\+json">(.*?)<\/script>/)![1]!)
    const asks = data['@graph'].find((it: { '@type': string }) => it['@type'] === 'FAQPage')
    expect(asks.inLanguage).toBe(lang)
    expect(html).toContain(`rel="canonical" href="https://yeoul.midagedev.com/${address}"`)
    expect(await (await request.get('/sitemap.xml')).text()).toContain(`<loc>https://yeoul.midagedev.com/${address}</loc>`)
    // They are on the page as well, word for word.
    await page.goto(`/${name}.html`)
    for (const { name: ask, acceptedAnswer } of asks.mainEntity) {
      await expect(page.locator('#questions h3', { hasText: ask })).toBeVisible()
      await expect(page.locator('#questions')).toContainText(acceptedAnswer.text)
    }
    await expect(page.locator('h1')).toHaveCount(1)
    await page.setViewportSize({ width: 360, height: 740 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
  })
}
