// node bench/present.mjs: what WebKit takes for a changed canvas and for changed elements, without any terminal.
import { webkit } from '@playwright/test'
import { readFileSync } from 'node:fs'

const html = readFileSync(new URL('present.html', import.meta.url), 'utf8')
const middle = (list) => [...list].sort((a, b) => a - b)[list.length >> 1].toFixed(2)
console.log('| | rows | from the event, ms | from the callback, ms |\n|---|---|---|---|')
for (const deviceScaleFactor of [1, 2]) {
  for (const kind of ['elements', 'canvas', 'canvas in memory']) {
    const browser = await webkit.launch()
    const page = await browser.newPage({ viewport: { width: 1100, height: 700 }, deviceScaleFactor })
    page.on('pageerror', (error) => {
      throw error
    })
    await page.route('http://bench.test/**', (route) => route.fulfill({ contentType: 'text/html', body: html }))
    await page.goto(`http://bench.test/?kind=${encodeURIComponent(kind)}`)
    for (const rows of [1, 40]) {
      const { all, own } = await page.evaluate((rows) => run(rows, 150), rows)
      console.log(`| ${kind}, x${deviceScaleFactor} | ${rows} | ${middle(all)} | ${middle(own)} |`)
    }
    await browser.close()
  }
}
