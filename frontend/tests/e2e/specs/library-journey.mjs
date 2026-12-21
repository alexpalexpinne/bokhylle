import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

const books = Array.from({ length: 55 }, (_, i) => ({
  id: i + 1, title: `The Paper Atlas ${i + 1}`, authors: ['Emil Field'], language: 'en',
  authorRefs: [], subjects: [], editions: [], files: [], hasCover: false,
}))
const alba = { id: 3, displayName: 'Alba', username: 'alba', profileType: 'child', role: 'user' }
const admin = { id: 1, username: 'reader', role: 'admin', profileType: 'adult', preferredLanguages: ['en'] }

export default async function libraryJourney(page, { base }) {
  const queries = []
  let memberCalls = 0
  let child = false
  let failMore = true
  await page.route('**/api/**', (route) => {
    const { pathname: path, searchParams: params } = new URL(route.request().url())
    let body = []
    if (path === '/api/auth/me') body = { user: child ? alba : admin }
    else if (path === '/api/demo') body = { enabled: child }
    else if (path === '/api/profile/onboarding') body = { onboarded: true, interests: [] }
    else if (path === '/api/notifications') body = { items: [], unread: 0, pendingRequests: 0, pendingRequestItems: [] }
    else if (path === '/api/household/members') {
      memberCalls++
      body = { members: [admin, alba] }
    } else if (path === '/api/books/facets') {
      body = { formats: [{ value: 'epub', count: 55 }, { value: 'pdf', count: 1 }], subjects: [], languages: [], series: [], publicationKinds: [] }
    } else if (path === '/api/books') {
      queries.push(params)
      const number = Number(params.get('page'))
      const size = Number(params.get('pageSize'))
      if (number === 2 && failMore) return route.fulfill({ status: 503, json: { message: 'Temporarily unavailable' } })
      const source = params.get('user') === '3' || params.has('mine') ? books.slice(0, 1)
        : params.has('format') && params.has('q') ? [] : books
      body = { items: source.slice((number - 1) * size, number * size), total: source.length, page: number, pageSize: size, letters: ['a'] }
    } else if (path === '/api/books/51') body = books[50]
    else if (path === '/api/books/51/related') body = { series: [], author: [], similar: [] }
    else if (path === '/api/books/51/shelf-users') body = { users: [] }
    else if (path.endsWith('/cover')) return route.fulfill({ status: 404 })
    return route.fulfill({ json: body })
  })
  const cells = page.locator('.shelf-grid-cell')
  const go = (url) => page.goto(`${base}${url}`, { waitUntil: 'networkidle' })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const scoped = '/library?scope=user-3&format=pdf#books'
  await go(scoped)
  await page.reload({ waitUntil: 'networkidle' })
  await page.getByRole('heading', { name: "Alba's shelf", exact: true }).waitFor()
  expect(await cells.count() === 1 && queries.length >= 2 && queries.every((p) => p.get('user') === '3' && p.get('format') === 'pdf'), 'a member link must stay scoped throughout mount and reload')
  await go('/library?scope=household&format=pdf')
  await page.getByLabel('Search the household library').fill('Atlas')
  await page.getByText('No PDFs match “Atlas”.').waitFor()
  await button('Remove PDF filter').click()
  await cells.nth(23).waitFor()
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight))
  await button('Try again').waitFor()
  expect(await cells.count() === 24, 'a failed next page preserves current matches')
  failMore = false
  await button('Try again').click()
  await cells.nth(47).waitFor()
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight))
  await cells.nth(54).waitFor()
  expect(await cells.count() === 55 && queries.filter((q) => Number(q.get('page')) > 1).every((q) =>
    q.get('q') === 'Atlas' && !q.has('format') && !q.has('mine') && !q.has('user')), 'continuations must follow the active query and scope')

  const link = cells.nth(50).locator('a').first()
  await link.scrollIntoViewIfNeeded()
  const y = await page.evaluate(() => scrollY)
  await link.click()
  await page.getByRole('heading', { name: books[50].title, exact: true }).waitFor()
  await page.goBack()
  await cells.nth(54).waitFor()
  await page.waitForFunction(() => document.activeElement?.getAttribute('href') === '/library/51')
  await page.waitForLoadState('networkidle')
  expect(Math.abs(await page.evaluate(() => scrollY) - y) <= 1, 'Back restores the selected book without moving the shelf')
  await page.goForward()
  await page.waitForURL(`${base}/library/51`)

  await page.setViewportSize({ width: 320, height: 568 })
  await go('/library?scope=household')
  expect((await cells.first().boundingBox()).y < 400, 'the phone shows the first covers above the navigation')
  await check(page, 'narrow household scope')
  await page.getByRole('heading', { name: 'Household library' }).getByRole('button').click()
  await button('Alba').click()
  await page.getByLabel("Search Alba's shelf").waitFor()
  await go('/library?scope=household&q=Atlas&format=pdf')
  await button('Remove PDF filter').waitFor()

  child = true
  const before = memberCalls
  queries.length = 0
  await go('/library?scope=user-1')
  await page.getByLabel('Search your shelf').waitFor()
  expect(memberCalls === before && queries.length && queries.every((p) => p.get('mine') === 'true' && !p.has('user')), 'demo children never fetch household members or a different shelf')
}
