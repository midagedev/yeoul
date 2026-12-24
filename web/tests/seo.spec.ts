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

for (const name of ['site', 'ko', 'index', 'korean']) {
  test(`what a link to ${name}.html shows`, async ({ request }) => {
    const html = await (await request.get(`/${name}.html`)).text()
    const says = (key: string) => html.match(new RegExp(`<meta (?:property|name)="${key}" content="([^"]+)"`))?.[1]
    for (const key of ['og:title', 'og:description', 'og:url', 'og:site_name', 'og:locale', 'og:image:alt']) expect(says(key), key).toBeTruthy()
    expect(says('twitter:card')).toBe('summary_large_image')
    const image = await (await request.get(says('og:image')!.replace('https://yeoul.midagedev.com', ''))).body()
    // The size, as a PNG has it.
    expect([image.readUInt32BE(16), image.readUInt32BE(20)].map(String)).toEqual([says('og:image:width'), says('og:image:height')])
    for (const [, icon] of html.matchAll(/<link rel="(?:apple-touch-)?icon" href="([^"]+)"/g)) expect((await request.get(`/${icon}`)).ok()).toBe(true)
  })
}
