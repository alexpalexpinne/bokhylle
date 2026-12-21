// Capture the isolated demo's sample profile picker, never a household.
import { existsSync, copyFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'

const base = process.env.BOKHYLLE_DEMO_BASE ?? 'http://127.0.0.1:8081'
const chrome = [process.env.PLAYWRIGHT_CHROME_PATH, '/usr/bin/google-chrome', '/usr/bin/google-chrome-stable'].filter(Boolean).find(existsSync)
if (!chrome) throw new Error('Chrome is required to capture the demo')
const browser = await chromium.launch({ executablePath: chrome, args: ['--no-sandbox'] })
try {
  const context = await browser.newContext({ reducedMotion: 'reduce', colorScheme: 'light' })
  const status = await context.request.get(`${base}/api/demo`)
  if (!status.ok() || (await status.json()).enabled !== true) throw new Error('Screenshots require an isolated demo')
  await context.addInitScript(() => localStorage.setItem('bokhylle.theme', 'paper'))
  const page = await context.newPage()
  for (const [size, width, height] of [['desktop', 1280, 800], ['mobile', 390, 844]]) {
    await page.setViewportSize({ width, height })
    await page.goto(`${base}/login`, { waitUntil: 'networkidle' })
    await page.getByRole('heading', { name: 'Who’s reading?', exact: true }).waitFor()
    await page.evaluate(async () => {
      await document.fonts.ready
      await Promise.all(Array.from(document.images).map((image) => image.decode()))
    })
    const filename = `demo-entry-${size}.png`
    const output = fileURLToPath(new URL(`../../docs/media/${filename}`, import.meta.url))
    await page.screenshot({ path: output, animations: 'disabled', caret: 'hide' })
    copyFileSync(output, fileURLToPath(new URL(`../../website/assets/${filename}`, import.meta.url)))
    console.log(`Captured ${filename} for README and website`)
  }
} finally {
  await browser.close()
}
