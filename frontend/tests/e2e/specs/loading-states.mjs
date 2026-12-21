import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

const USER = { id: 981, username: 'reader', role: 'user', profileType: 'adult', preferredLanguages: ['en'], preferredLanguage: 'en', defaultLanguage: 'en' }
const BOOK = { id: 77, title: 'The Paper Atlas', authors: ['Mira Solberg'], authorRefs: [], description: 'A fictional journey.', subjects: [], editions: [], files: [{ id: 10, format: 'epub', filename: 'atlas.epub', size: 42000 }], onShelf: true, preference: null }

export default async function loadingStates(page, { base }) {
  const gates = new Map()
  function hold(path) {
    let release
    const ready = new Promise((resolve) => { release = resolve })
    gates.set(path, ready)
    return () => { gates.delete(path); release() }
  }
  await page.route('**/api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (gates.has(path)) await gates.get(path)
    if (path === '/api/series/42') return route.fulfill({ status: 500, json: { code: 'internal_error', message: 'Series unavailable' } })
    let body = []
    if (path === '/api/auth/me') body = { user: USER }
    else if (path === '/api/demo') body = { enabled: false }
    else if (path === '/api/books') body = { items: [], total: 0, page: 1, pageSize: 24, letters: [] }
    else if (path === '/api/books/facets') body = { formats: [], languages: [], subjects: [], series: [], publicationKinds: [] }
    else if (path === '/api/books/77') body = BOOK
    else if (path === '/api/books/77/related') body = { series: [], author: [], similar: [] }
    else if (path === '/api/books/77/shelf-users') body = { users: [] }
    else if (path === '/api/delivery-targets/default') body = { address: null, source: null, senderAddress: null, amazonUrl: '' }
    else if (path === '/api/profile/stats') body = { shelf: 1, authors: 0, liked: 0, booksSent: 0 }
    else if (path === '/api/profile/hidden-subjects') body = { hidden: [] }
    else if (path === '/api/profile/liked' || path === '/api/profile/rejected') body = { items: [] }
    else if (path === '/api/authors/5') body = { id: 5, name: 'Mira Solberg', books: [] }
    else if (path === '/api/authors/5/profile') body = { bio: null }
    else if (path === '/api/authors/5/catalogue') body = { items: [], next: null }
    else if (path === '/api/authors/5/follow') body = { following: false, autoAcquire: false, deliveryTargetId: null }
    return route.fulfill({ json: body })
  })

  let releaseChunk
  const chunk = new Promise((resolve) => { releaseChunk = resolve })
  await page.route('**/assets/Profile-*.js', async (route) => { await chunk; await route.continue() })
  await page.goto(`${base}/profile`, { waitUntil: 'domcontentloaded' })
  await page.getByRole('status').filter({ hasText: 'Loading page…' }).waitFor()
  const header = page.locator('header')
  const originalHeader = await header.elementHandle()
  expect(await originalHeader.isVisible(), 'navigation must stay mounted while a page chunk loads')
  await page.getByRole('link', { name: 'Library', exact: true }).first().click()
  await page.getByText('The household library is empty', { exact: true }).waitFor()
  expect(await originalHeader.isVisible(), 'navigation must remain usable while a page chunk loads')
  releaseChunk()
  await page.getByRole('button', { name: 'Account menu' }).click()
  await page.getByRole('link', { name: 'Profile', exact: true }).click()
  await page.getByRole('heading', { name: 'My profile' }).waitFor()

  const releaseBook = hold('/api/books/77')
  await page.goto(`${base}/library/77`, { waitUntil: 'domcontentloaded' })
  const bookStatus = page.getByRole('status').filter({ hasText: 'Loading book…' })
  await bookStatus.waitFor()
  expect(await bookStatus.getByRole('button').count() === 0, 'placeholder actions must not be interactive')
  for (const theme of ['paper', 'ink']) {
    await page.evaluate((theme) => document.documentElement.setAttribute('data-theme', theme), theme)
    for (const width of [390, 1440]) {
      await page.setViewportSize({ width, height: 900 })
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth) <= 1, 'book loading layout must fit phone and desktop')
      await check(page, `book loading ${theme} ${width}`)
    }
  }
  await page.emulateMedia({ reducedMotion: 'reduce' })
  expect((await bookStatus.locator('.animate-pulse').evaluateAll((nodes) => nodes.map((node) => getComputedStyle(node).animationName))).every((name) => name === 'none'), 'reduced motion disables skeleton pulsing')
  expect(await bookStatus.locator('[aria-hidden="true"] .visible').isVisible(), 'the cover field appears before the placeholder shapes')
  releaseBook()
  await page.getByRole('heading', { name: BOOK.title, exact: true }).waitFor()
  expect(await bookStatus.count() === 0, 'loaded content replaces its loading announcement')

  const releaseReaders = hold('/api/delivery-targets')
  await page.getByRole('button', { name: 'Send to my reader', exact: true }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('status').filter({ hasText: 'Loading your readers…' }).waitFor()
  await dialog.getByRole('button', { name: 'Close', exact: true }).click()
  releaseReaders()
  expect(await dialog.count() === 0, 'a loading dialog can close without waiting for its request')

  const releaseAuthor = hold('/api/authors/5')
  await page.goto(`${base}/authors/5`, { waitUntil: 'domcontentloaded' })
  await page.getByRole('status').filter({ hasText: 'Loading author…' }).waitFor()
  releaseAuthor()
  await page.getByRole('heading', { name: 'Mira Solberg', exact: true }).waitFor()

  const releaseSeries = hold('/api/series/42')
  await page.goto(`${base}/series/42`, { waitUntil: 'domcontentloaded' })
  await page.getByRole('status').filter({ hasText: 'Loading series…' }).waitFor()
  releaseSeries()
  await page.getByRole('alert').getByText('Series unavailable').waitFor()
  expect(await page.getByText('Loading series…').count() === 0, 'a failed load must leave the skeleton and show its error')
}
