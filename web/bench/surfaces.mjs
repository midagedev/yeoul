// node surfaces.mjs: runs surfaces.html in each browser, twice at each pixel ratio. `work` is the script with the layout
// it causes. `main` is what Chromium counts for the whole main thread in a frame, with paint.
import { chromium, firefox, webkit } from '@playwright/test'
import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'
for (const [name, type] of Object.entries({ chromium, firefox, webkit })) {
  for (const deviceScaleFactor of [1, 2]) {
    for (const way of ['perCell', 'perRun', 'atlas', 'dom']) {
      const browser = await type.launch()
      try {
        const page = await browser.newPage({ viewport: { width: 1600, height: 800 }, deviceScaleFactor })
        await page.goto(pathToFileURL(resolve(import.meta.dirname, 'surfaces.html')).href)
        await page.evaluate((w) => run(w), way)
        const cdp = name === 'chromium' && (await page.context().newCDPSession(page))
        const tasks = async () => {
          if (!cdp) return NaN
          return (await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'TaskDuration').value * 1000
        }
        if (cdp) await cdp.send('Performance.enable')
        const before = await tasks()
        const r = await page.evaluate((w) => run(w), way)
        const main = ((await tasks()) - before) / 130
        console.log(name, `x${deviceScaleFactor}`, way.padEnd(8), `script ${r.script.toFixed(1)} work ${r.work.toFixed(1)} p95 ${r.p95.toFixed(1)} main ${main.toFixed(1)} letterSpacing ${r.letterSpacing}`)
      } catch (error) {
        console.log(name, `x${deviceScaleFactor}`, way.padEnd(8), String(error).split('\n')[0])
      }
      await browser.close()
    }
  }
}
