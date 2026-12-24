import { defineConfig, devices } from '@playwright/test'

// Another one for each of those that run at the same time on a machine.
const port = Number(process.env.YEOUL_TEST_PORT ?? 8123)
const url = `http://127.0.0.1:${port}`

export default defineConfig({
  testDir: 'tests',
  // The machines of CI draw WebGL on the processor, several pages at once.
  expect: { timeout: 15000 },
  timeout: 60000,
  fullyParallel: true,
  workers: 4,
  reporter: 'list',
  use: { baseURL: url, viewport: { width: 1000, height: 640 } },
  webServer: { command: `node tools/serve.mjs ${port}`, url },
  projects: [
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1000, height: 640 } } },
    { name: 'firefox', use: { ...devices['Desktop Firefox'], viewport: { width: 1000, height: 640 } } },
    { name: 'webkit', use: { ...devices['Desktop Safari'], viewport: { width: 1000, height: 640 }, deviceScaleFactor: 1 } },
  ],
})
