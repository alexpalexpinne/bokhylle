// Capture only the fictional illustration on the local public website. The
// website hides the drawing; the README preview keeps it.
import { chromium } from 'playwright-core'
import { existsSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const base = process.env.BOKHYLLE_WEBSITE_BASE ?? 'http://127.0.0.1:8082'
const chrome = [process.env.PLAYWRIGHT_CHROME_PATH, '/usr/bin/google-chrome', '/usr/bin/google-chrome-stable'].filter(Boolean).find(existsSync)
if (!chrome) throw new Error('Chrome is required to capture the bookcase')
const browser = await chromium.launch({ executablePath: chrome, args: ['--no-sandbox'] })
try {
  for (const [size, width] of [['desktop', 1440], ['mobile', 390]]) {
    const page = await browser.newPage({ viewport: { width, height: 1000 }, reducedMotion: 'reduce' })
    await page.addInitScript(() => document.addEventListener('DOMContentLoaded', () => {
      document.querySelector('[data-household-bookcase]')?.removeAttribute('data-drawing')
    }))
    await page.goto(base, { waitUntil: 'networkidle' })
    const host = page.locator('[data-household-bookcase]')
    await host.scrollIntoViewIfNeeded()
    await host.getByRole('radio', { name: 'Mira Adult' }).waitFor()
    await page.evaluate(() => document.fonts.ready)
    await host.screenshot({ path: fileURLToPath(new URL(`../../docs/media/household-sharing-${size}.png`, import.meta.url)) })
    await page.close()
  }
} finally {
  await browser.close()
}
