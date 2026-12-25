import { expect, test } from '@playwright/test'

const guides = ['electron-terminal', 'hangul', 'hangul-ios', 'hangul-play', 'korean', 'korean-ios', 'swiftui-terminal', 'tauri-terminal', 'xterm-alternative']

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

for (const name of ['site', 'ko', 'index', ...guides]) {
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

for (const name of guides) {
  test(`the guide ${name}.html`, async ({ page, request }) => {
    const url = `https://yeoul.midagedev.com/${name}.html`
    const html = await (await request.get(`/${name}.html`)).text()
    const sitemap = await (await request.get('/sitemap.xml')).text()
    expect(html).toContain(`rel="canonical" href="${url}"`)
    expect(sitemap).toContain(`<loc>${url}</loc>`)
    const data = JSON.parse(html.match(/<script type="application\/ld\+json">(.*?)<\/script>/)![1]!)
    expect(data['@graph'].map((it: { '@type': string }) => it['@type'])).toEqual(['TechArticle', 'BreadcrumbList'])
    // Its links lead to pages that are published, and one of the first pages leads here.
    for (const [, to] of html.matchAll(/<a href="([\w-]+\.html)/g)) expect(sitemap).toContain(`<loc>https://yeoul.midagedev.com/${to}</loc>`)
    expect(sitemap.match(/<lastmod>/g)).toHaveLength(guides.length)
    const first = await Promise.all(['/site.html', '/ko.html'].map(async (at) => (await request.get(at)).text()))
    expect(first.some((text) => text.includes(`href="${name}.html"`))).toBe(true)
    // Those in two languages say so of each other.
    for (const [, lang, to] of html.matchAll(/<link rel="alternate" hreflang="(\w+)" href="[^"]*\/([\w-]+\.html)"/g)) {
      const other = await (await request.get(`/${to}`)).text()
      expect(other).toContain(`<html lang="${lang}">`)
      expect(other).toContain(`href="${url}"`)
    }
    // Else a browser runs the script that it has kept from before.
    for (const [, script] of html.matchAll(/<script type="module" src="([^"]+)"/g)) expect(script).toMatch(/\.js\?[0-9a-f]{10}$/)
    await page.setViewportSize({ width: 360, height: 740 })
    await page.goto(`/${name}.html`)
    await expect(page.locator('h1')).toHaveCount(1)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
  })
}

test('an address into a page is of one place in it', async ({ request }) => {
  for (const name of guides) {
    const html = await (await request.get(`/${name}.html`)).text()
    const ids = [...html.matchAll(/ id="([^"]+)"/g)].map((it) => it[1])
    expect(new Set(ids).size, name).toBe(ids.length)
    for (const [, page, id] of html.matchAll(/href="([\w-]+\.html)#([\w-]+)"/g)) expect(await (await request.get(`/${page}`)).text(), `${page}#${id}`).toContain(` id="${id}"`)
  }
})
