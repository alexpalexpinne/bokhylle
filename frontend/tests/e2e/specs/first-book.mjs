import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

const BOOK = {
  id: 93, title: 'The Quiet Oak', authors: ['Astrid Bell'], hasCover: false, language: 'en',
  files: [{ id: 68, format: 'epub', filename: 'oak.epub', size: 7233 }],
}

export default async function firstBook(page, { base }) {
  let admin = true
  let scans = 0
  let checks = 0
  let fail = true
  let onboarded = false
  let running = false
  await page.route('**/api/**', (route) => {
    const path = new URL(route.request().url()).pathname
    const added = scans >= 2 ? 1 : 0
    let body = {}
    if (path === '/api/auth/me') body = { user: { id: admin ? 28 : 29, username: 'reader', role: admin ? 'admin' : 'user', profileType: 'adult', preferredLanguages: ['en'] } }
    else if (path === '/api/demo') body = { enabled: false }
    else if (path === '/api/profile/onboarding') body = { onboarded, interests: [] }
    else if (path === '/api/profile/onboarded') onboarded = true
    else if (path === '/api/books') {
      if (fail) return route.fulfill({ status: 503, json: { message: 'Unavailable' } })
      body = { items: added ? [BOOK] : [], total: added, pageSize: 1, page: 1 }
    } else if (path === '/api/library/scan/status') {
      checks++
      const summary = { filesFound: added, indexed: added, updated: 0, moved: 0, duplicates: 0, errors: 0, needsReview: 0 }
      body = { running, libraryFolder: '/books/local', summary: scans && !running ? summary : null }
      running = false
    } else if (path === '/api/library/scan') {
      scans++
      running = true
    } else if (path === '/api/books/93') body = BOOK
    else if (path.endsWith('/cover')) return route.fulfill({ status: 404 })
    return route.fulfill({ json: body })
  })
  const go = () => page.goto(`${base}/welcome`, { waitUntil: 'networkidle' })
  const button = (name) => page.getByRole('button', { name, exact: true })
  await go()
  await page.getByRole('alert').getByText('We couldn’t check the library.').waitFor()
  expect(!checks, 'an unknown count must not start an empty library setup')
  fail = false
  await button('Try again').click()
  await page.getByText('/books/local').waitFor()
  const scan = button('Scan library')
  const bounds = await scan.boundingBox()
  expect(bounds.y + bounds.height <= page.viewportSize().height, 'the first task fits above the fold')
  await button('Where do files go?').click()
  await page.getByText('./data/library', { exact: true }).waitFor()
  await check(page, 'empty admin setup')
  await scan.click()
  await page.getByRole('heading', { name: 'Scanning your library…' }).waitFor()
  await page.getByRole('heading', { name: 'No books found yet' }).waitFor()
  expect(scans === 1 && !onboarded, 'an empty scan must permit a retry')
  await button('Scan again').click()
  await page.getByRole('heading', { name: BOOK.title }).waitFor()
  await page.getByText('1 book added').waitFor()
  await check(page, 'first readable book')
  await button('Read in Bokhylle').click()
  await page.waitForURL(`${base}/read/93/68`)
  expect(onboarded && scans === 2, 'open the indexed book directly after finishing setup')

  const before = checks
  onboarded = false
  admin = false
  await go()
  await button('Browse household library').waitFor()
  expect(checks === before && !await scan.count(), 'an ordinary member never requests administrative scan details')
}
