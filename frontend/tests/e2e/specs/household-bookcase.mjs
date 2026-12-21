import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

export default async function householdBookcase(page, { base }) {
  let child = false
  let illustrationChunks = 0
  await page.route('**/assets/HouseholdBookcase-*.js', (route) => { illustrationChunks += 1; return route.continue() })
  await page.route('**/api/**', (route) => {
    const path = new URL(route.request().url()).pathname
    let body = []
    if (path === '/api/auth/me') body = { user: { id: 982, username: 'reader', role: 'user', profileType: child ? 'child' : 'adult', canDiscover: true, canRequest: true } }
    if (path === '/api/demo') body = { enabled: false }
    return route.fulfill({ json: body })
  })
  const failures = []
  page.on('pageerror', (error) => failures.push(error.message))
  await page.goto(`${base}/help`, { waitUntil: 'networkidle' })
  expect(illustrationChunks === 0, 'the optional guide must not load its drawing before opening')
  const toggle = page.locator('summary').filter({ hasText: 'Explore household sharing' })
  await toggle.focus()
  await page.keyboard.press('Enter')
  const host = page.locator('[data-bookcase-guide]')
  await host.getByRole('radio', { name: 'Mira Adult' }).waitFor()
  expect(illustrationChunks === 1, 'the guide should load once on first use')
  await host.locator('[data-library-count]').filter({ hasText: /^4 books$/ }).waitFor()
  expect(await host.getByText('Tides of Ink', { exact: true }).count() === 0, 'another adult’s private title must not appear in Mira’s view')

  await host.getByRole('radio', { name: 'Nora Child' }).focus()
  await page.keyboard.press('Space')
  await host.locator('[data-library-count]').filter({ hasText: /^2 books$/ }).waitFor()
  expect(await host.locator('[data-placard][data-visible="true"]').count() === 1, 'a child sees only the shared sign, not another reader’s private shelf')
  expect(await host.getByText('The Blue Lantern', { exact: true }).count() === 0, 'unassigned shared books must not appear in the child Library')
  expect(await host.getByText('Where Maps End', { exact: true }).count() === 0, 'private titles must stay out of the example child view')
  expect(await host.locator('[data-library-list] li').count() === 2, 'the child view contains exactly its assigned books')
  expect(await host.locator('[data-shelf-slot][data-shelf-book]').count() === 2, 'the drawing and personal shelf list must agree')

  await page.keyboard.press('ArrowLeft')
  await host.getByRole('radio', { name: 'Oskar Adult' }).waitFor({ state: 'visible' })
  expect(await host.getByRole('radio', { name: 'Oskar Adult' }).isChecked(), 'native radio arrow keys select the previous reader')
  await host.getByText('Tides of Ink', { exact: true }).first().waitFor()
  expect(await host.getByText('Where Maps End', { exact: true }).count() === 0, 'Oskar cannot see Mira’s private title')
  expect(await host.locator('[data-placard][data-owner="oskar"]').getAttribute('data-visible') === 'true', 'Oskar’s private shelf is marked in his view')
  expect(await host.locator('[data-placard][data-owner="mira"]').getAttribute('data-visible') === 'false', 'Mira’s private shelf stays unmarked for Oskar')

  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const theme of ['paper', 'ink']) {
    await page.evaluate((theme) => { document.documentElement.dataset.theme = theme }, theme)
    for (const width of [320, 390, 1440]) {
      await page.setViewportSize({ width, height: 1000 })
      await host.getByRole('radio', { name: 'Nora Child' }).check()
      expect(await host.evaluate((node) => node.shadowRoot.getAnimations({ subtree: true }).length) === 0, 'reduced motion must change the example without animation')
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth) <= 1, 'the guide must fit narrow phones and desktop')
      await check(page, `household guide ${theme} ${width}`)
    }
  }

  await toggle.click()
  // The details toggle event is dispatched asynchronously after the click.
  await host.waitFor({ state: 'detached', timeout: 2000 }).catch(() => {})
  expect(await host.count() === 0, 'closing the guide releases its drawing and observers')
  await toggle.click()
  await host.getByRole('radio', { name: 'Mira Adult' }).waitFor()
  expect(illustrationChunks === 1, 'reopening should reuse the loaded drawing module')
  expect(failures.length === 0, `the guide should run without script errors: ${failures.join(', ')}`)

  child = true
  await page.reload({ waitUntil: 'networkidle' })
  expect(await toggle.count() === 0, 'the adult sharing guide stays out of child Help')
  expect(await host.count() === 0, 'child Help must not mount an adult sharing illustration')
}
