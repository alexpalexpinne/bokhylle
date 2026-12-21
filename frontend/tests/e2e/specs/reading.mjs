import JSZip from 'jszip'
import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

async function fixtures(context) {
  const zip = new JSZip()
  zip.file('mimetype', 'application/epub+zip')
  zip.file('META-INF/container.xml', '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
  zip.file('book.opf', `<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
    <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
      <dc:title>The Last Ferry</dc:title><dc:identifier id="id">ferry</dc:identifier><dc:language>en</dc:language>
    </metadata><manifest>
      <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
      <item id="story" href="text.xhtml" media-type="application/xhtml+xml"/>
    </manifest><spine><itemref idref="story"/></spine></package>`)
  zip.file('nav.xhtml', '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Navigation</title></head><body><nav epub:type="toc"><ol><li><a href="text.xhtml">At the harbour</a></li></ol></nav></body></html>')
  zip.file('text.xhtml', `<html xmlns="http://www.w3.org/1999/xhtml"><head><title>The Last Ferry</title></head><body>
    <h1>The Last Ferry</h1>${Array.from({ length: 100 }, (_, i) => `<p>${i + 1}. Each morning a different envelope waited in the cabin of the ferry. She never saw who left it.</p>`).join('')}
    </body></html>`)
  const fixture = await context.newPage()
  try {
    await fixture.setContent(Array.from({ length: 7 }, (_, i) => `<section style="break-after: page">Almanac, chapter ${i + 1}</section>`).join(''))
    const pdf = await fixture.pdf({ format: 'A5' })
    await fixture.setViewportSize({ width: 600, height: 1000 })
    await fixture.setContent('<body style="background: #eed8bb"><h1>Across the Lock</h1></body>')
    // The server exposes CBZ pages as individual images after validating the archive.
    return { epub: await zip.generateAsync({ type: 'nodebuffer' }), pdf, comic: await fixture.screenshot() }
  } finally {
    await fixture.close()
  }
}

export default async function reading(page, { base }) {
  const { epub, pdf, comic } = await fixtures(page.context())
  const user = { id: 92, username: 'ferry-reader', role: 'user', profileType: 'child', preferredLanguages: ['en'] }
  const books = ['The Last Ferry', 'Harbour Almanac', 'Across the Lock'].map((title, index) => ({
    id: index + 1, title, authors: ['S. Strand'], authorRefs: [], subjects: [], editions: [], onShelf: true,
    files: [{ id: index + 1, format: ['epub', 'pdf', 'cbz'][index] }],
  }))
  const states = books.map((book, index) => ({
    userId: user.id, sha256: `test-${book.id}`, format: book.files[0].format, direction: {},
    position: index === 1 ? { locator: '5', percentage: 5 / 7, revision: 1, completed: false, updatedAt: 1 } : null,
    external: null, bookCompleted: false,
  }))
  const writes = []
  const hold = Promise.withResolvers()
  let offlineOnce = true
  let revoke = false
  let changed = false
  let awaitingScan = false
  await page.route('**/api/**', async (route) => {
    const request = route.request()
    const path = new URL(request.url()).pathname
    const json = (data, status = 200) => route.fulfill({ status, json: data })
    if (path === '/api/auth/me') return json({ user })
    if (path === '/api/demo') return json({ enabled: false })
    if (path === '/api/profile/onboarding') return json({ onboarded: true, interests: [] })
    if (path === '/api/notifications') return json({ items: [], unread: 0, pendingRequests: 0, pendingRequestItems: [] })
    if (path === '/api/home/spotlight') return json({ items: [], recommendations: [] })
    if (path === '/api/books/continue') {
      const { position, bookCompleted } = states[1]
      return json(bookCompleted ? [] : [{ book: books[1], browserFileId: 2, resumeFileId: 2, browserPercentage: position.percentage, percentage: position.percentage, source: 'bokhylle' }])
    }
    if (path === '/api/books/1/files/1/content') return route.fulfill({ contentType: 'application/epub+zip', body: epub })
    if (path === '/api/books/2/files/2/content') return route.fulfill({ contentType: 'application/pdf', body: pdf })
    if (path === '/api/books/3/files/3/pages') return json({ pages: 7 })
    if (path.includes('/pages/') || path.endsWith('/cover')) return route.fulfill({ contentType: 'image/png', body: comic })
    const id = Number(path.split('/')[3])
    const state = states[id - 1]
    if (state && path === `/api/books/${id}`) return json(books[id - 1])
    if (state && path.endsWith('/completion')) {
      if (request.method() === 'PUT') {
        state.bookCompleted = request.postDataJSON().completed
        state.position = { ...state.position, completed: state.bookCompleted, revision: state.position.revision + 1 }
      }
      return json({ completed: state.bookCompleted })
    }
    if (!state || !path.endsWith('/position')) return json([])
    if (revoke) return json({ message: 'No access' }, 404)
    if (awaitingScan) return json({ message: 'The file changed' }, 409)
    if (request.method() === 'GET') return json(changed ? { ...state, sha256: 'other-file' } : state)
    const update = request.postDataJSON()
    writes.push(update)
    if (offlineOnce) {
      offlineOnce = false
      return json({ message: 'Try again' }, 503)
    }
    if (update.expectedRevision !== (state.position?.revision ?? 0)) return json({ message: 'Conflict' }, 409)
    state.position = { ...update, revision: update.expectedRevision + 1, updatedAt: Date.now() }
    if (id === 2 && update.locator === '4') await hold.promise
    return json(state)
  })

  const button = (name) => page.getByRole('button', { name, exact: true })
  const details = page.getByRole('link', { name: 'Book details', exact: true })
  const ready = () => page.waitForFunction(() => document.querySelector('[aria-label="Next page"]')?.disabled === false)
  const pageNumber = (number) => page.waitForFunction((n) => document.getElementById('reader-page')?.value === String(n), number)
  await page.goto(`${base}/read/1/1`)
  await ready()
  expect((await page.locator('footer').innerText()).includes('0%'), 'EPUB navigation is enabled only after a real location has been reported')
  expect(!await page.evaluate(() => performance.getEntriesByType('resource').some((entry) => /PdfAdapter|pdf\.worker/.test(entry.name))), 'EPUB does not load PDF.js')
  for (const [width, height, scale = 100] of [[320, 568], [320, 568, 200], [844, 390], [1366, 768], [1440, 900], [390, 844]]) {
    await page.setViewportSize({ width, height })
    await page.evaluate((value) => { document.documentElement.style.fontSize = value === 100 ? '' : `${value}%` }, scale)
    const tools = await button('Toggle fullscreen').boundingBox()
    expect(tools.x + tools.width <= width, `Reader tools fit at ${width} with ${scale}% text`)
    await button('Display settings').click()
    if (scale > 100) {
      const display = page.getByRole('region', { name: 'Display details' })
      expect(await display.evaluate((el) => el.scrollWidth <= el.clientWidth), 'enlarged reading controls fit without horizontal scrolling')
      await button('Start from beginning').click()
      await button('Cancel').click()
    }
    await button('Mark finished').scrollIntoViewIfNeeded()
    const box = await button('Mark finished').boundingBox()
    expect(box.y >= 0 && box.y + box.height <= height, `Display actions fit at ${width} × ${height}`)
    await page.keyboard.press('Escape')
    await button('Mark finished').waitFor({ state: 'hidden' })
    expect(await button('Display settings').evaluate((el) => el === document.activeElement), 'Escape restores focus')
  }
  expect(writes.length === 0, 'resizing the EPUB must not save a new position')
  await button('Next page').click()
  await page.getByText(/synced yet/).waitFor()
  expect(await button('Next page').isEnabled(), 'a temporary save failure leaves the book readable')
  await page.getByText(/synced yet/).waitFor({ state: 'hidden' })
  expect(writes.length === 2 && states[0].position.locator.startsWith('epubcfi('), 'automatic retry persists the EPUB locator')
  expect(writes[0].percentage > 0 && writes[0].locator === writes[1].locator, 'showing the save warning must not change the passage being retried')
  expect(writes.every((update) => update.expectedUserId === user.id), 'delayed saves carry the profile')

  // Prime a completed Home snapshot, then leave before the page 4 response.
  await page.goto(base)
  const progress = page.getByRole('progressbar', { name: 'Bokhylle reading progress' })
  await progress.waitFor()
  expect(await progress.getAttribute('aria-valuenow') === '71', 'initial progress matches page 5')
  await page.setViewportSize({ width: 320, height: 568 })
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%' })
  const account = await button('Account menu').boundingBox()
  expect(account.x + account.width <= 320, 'the account menu remains available with enlarged text')
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), 'Continue reading and navigation fit the small screen')
  await page.evaluate(() => { document.documentElement.style.fontSize = '' })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.getByRole('heading', { name: 'Continue reading' }).click()
  await pageNumber(5)
  const saving = page.waitForRequest((r) => r.method() === 'PUT' && r.url().endsWith('/position'))
  await button('Previous page').click()
  await saving
  await button('Previous page').click()
  await pageNumber(3)
  await details.click()
  await page.waitForURL('**/library/2')
  const final = page.waitForResponse((r) => r.request().method() === 'PUT' && r.request().postDataJSON().locator === '3')
  hold.resolve()
  await final
  expect(states[1].position.locator === '3' && states[1].position.revision === 3, 'a fast exit drains the newest locator')
  await page.goto(base)
  await page.locator('[role="progressbar"][aria-valuenow="43"]').waitFor()
  await page.getByRole('heading', { name: 'Continue reading' }).click()
  await pageNumber(3)
  await page.getByLabel('Page number').fill('7')
  await page.getByLabel('Page number').press('Enter')
  await button('Mark finished').click()
  await page.getByText(/Finished/).first().waitFor()
  await details.click()
  await button('Undo finished').click()
  await button('Mark finished').waitFor()

  await page.setViewportSize({ width: 320, height: 568 })
  await page.goto(`${base}/read/3/3`)
  await ready()
  await button('Next page').click()
  await pageNumber(2)
  const region = page.getByRole('region', { name: 'CBZ pages' })
  await region.locator('img').first().evaluate((img) => img.decode())
  expect(await region.evaluate((el) => el.scrollHeight === el.clientHeight), 'the comic fits the actual space')
  expect(await page.locator('footer').evaluate((el) => el.scrollWidth === el.clientWidth), 'page controls fit')
  await check(page, 'comic reader')
  const hidden = page.waitForResponse((r) => r.url().endsWith('/position') && r.request().method() === 'PUT')
  await page.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await hidden
  expect(states[2].position.locator === '2', 'hiding the page flushes its pending save')
  states[2].position = { ...states[2].position, locator: '5', revision: 2 }
  await button('Next page').click()
  await button('Use saved position').click()
  await pageNumber(5)
  changed = true
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await page.getByText(/file changed while it was open/).waitFor()
  expect(await region.locator('img').count() === 0, 'changed bytes close the old reader')
  changed = false
  await button('Try opening again').click()
  await ready()
  await pageNumber(5)
  states[2].position = { ...states[2].position, locator: '6', revision: 3 }
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await button('Use saved position').click()
  await pageNumber(6)
  awaitingScan = true
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await page.getByText(/file changed while it was open/).waitFor()
  expect(await region.locator('img').count() === 0, 'a changed file stops access before the next scan')
  awaitingScan = false
  await button('Try opening again').click()
  await ready()
  revoke = true
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await page.getByText(/no longer have access/).waitFor()
  expect(await region.locator('img').count() === 0, 'reader closes on child access withdrawal')
}
