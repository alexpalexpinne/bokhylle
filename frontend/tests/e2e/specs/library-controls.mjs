import { expect } from '../support.mjs'
import { check } from './accessibility.mjs'

const books = Array.from({ length: 6 }, (_, index) => ({
  id: 9300 + index, title: `Fictional Shelf ${index + 1}`, authors: ['Invented Writer'], hasCover: false, language: 'en',
}))
const subjectNames = ['Fantasy', 'Gothic fiction', 'Adventure', 'Sea stories', 'Mystery', 'Romance', 'Satire', 'Travel', 'Ghost stories', 'Poetry', 'Science fiction', 'Fables', 'Letters', 'Diaries']
const facets = {
  formats: [{ value: 'epub', count: 5 }, { value: 'pdf', count: 1 }],
  languages: [{ value: 'en', count: 5 }, { value: 'sv', count: 1 }],
  series: [{ value: 'The Paper Moon', count: 2 }],
  subjects: subjectNames.map((name, index) => ({ name, normalized: name.toLowerCase(), count: 20 - index })),
  publicationKinds: [{ value: 'book', count: 6 }],
}

const focused = (page) => page.evaluate(() => document.activeElement?.textContent ?? '')

export default async function libraryControls(page, { base }) {
  let delay = 0
  await page.route('**/api/**', async (route) => {
    const url = new URL(route.request().url())
    const path = url.pathname
    let body = []
    if (path === '/api/auth/me') body = { user: { id: 9393, username: 'fictional-reader', role: 'user', profileType: 'adult', preferredLanguages: ['en'], spotlightRotation: false } }
    else if (path === '/api/demo') body = { enabled: false }
    else if (path === '/api/profile/onboarding') body = { onboarded: true, interests: ['fantasy'] }
    else if (path === '/api/notifications') body = { items: [], unread: 0, pendingRequests: 0, pendingRequestItems: [] }
    else if (path === '/api/books/facets') body = facets
    else if (path === '/api/books') {
      if (delay) await new Promise((resolve) => setTimeout(resolve, delay))
      const narrowed = url.searchParams.get('subject') || url.searchParams.get('format') === 'pdf'
      const items = narrowed ? books.slice(0, 2) : books
      body = { items, total: items.length, page: 1, pageSize: 24, letters: ['f'] }
    }
    await route.fulfill({ json: body })
  })

  // Wide screens: scope on the left, Format, Language, More filters and Sort
  // together on the right, each naming its current value.
  await page.goto(`${base}/library?scope=household`, { waitUntil: 'networkidle' })
  const sort = page.getByRole('button', { name: /^Sort / })
  await sort.waitFor()
  expect(await sort.textContent() === 'SortRecently added', 'Sort shows its label and current choice')
  const format = page.getByRole('button', { name: 'Format All', exact: true })
  expect(await format.isVisible(), 'Format is a quick filter on wide screens')
  expect(await page.getByRole('button', { name: 'Language All', exact: true }).isVisible(), 'Language is a quick filter on wide screens')
  const trigger = page.getByRole('button', { name: 'More filters', exact: true })
  const scope = page.getByRole('group', { name: 'Scope' })
  const [scopeBox, triggerBox] = [await scope.boundingBox(), await trigger.boundingBox()]
  expect(Math.abs((scopeBox.y + scopeBox.height / 2) - (triggerBox.y + triggerBox.height / 2)) < 12 && triggerBox.x > scopeBox.x + scopeBox.width, 'the browse controls share the scope row on wide screens')

  // Sort opens the app's own menu with the current choice checked and
  // focused; the arrow keys move and Enter chooses.
  await sort.click()
  const sortMenu = page.getByRole('dialog', { name: 'Sort by' })
  await sortMenu.waitFor()
  expect(await focused(page) === 'Recently added', 'the sort menu starts on the current choice')
  expect(await sortMenu.getByRole('button', { name: 'Recently added', exact: true }).getAttribute('aria-pressed') === 'true', 'the current sort is marked')
  await check(page, 'library sort menu', '[role="dialog"]:not([hidden])')
  await page.keyboard.press('ArrowDown')
  expect(await focused(page) === 'Title', 'ArrowDown moves to the next choice')

  // Choosing keeps the toolbar mounted and Sort focused while results load.
  delay = 800
  await page.keyboard.press('Enter')
  await sortMenu.waitFor({ state: 'hidden' })
  await page.waitForTimeout(250)
  expect(await scope.isVisible() && await sort.textContent() === 'SortTitle', 'the toolbar stays in place while sorted results load')
  expect(await sort.evaluate((node) => node === document.activeElement), 'Sort keeps focus while results load')
  await page.waitForURL(/sort=title/)
  delay = 0

  // The wide-screen panel holds the remaining filters. Lists show their most
  // common choices, search appears only for long lists, and nothing scrolls
  // inside the panel.
  await trigger.click()
  const dialog = page.getByRole('dialog', { name: 'Filters' })
  await dialog.waitFor()
  expect(!(await dialog.getByRole('group', { name: 'Format' }).isVisible()), 'quick filters are not repeated in the wide-screen panel')
  const subjects = dialog.getByRole('region', { name: 'Subject' })
  expect(await subjects.getByRole('listitem').count() === 6, 'a long facet previews its six most common choices')
  expect(await subjects.getByRole('textbox', { name: 'Search subject' }).isVisible(), 'a long facet can be searched')
  expect(await dialog.getByRole('region', { name: 'Series' }).getByRole('textbox').count() === 0, 'a short facet has no search')
  await subjects.getByRole('button', { name: 'Show all 14', exact: true }).click()
  expect(await subjects.getByRole('listitem').count() === 14, 'Show all lists every choice')
  expect(await dialog.locator('ul').evaluateAll((lists) => lists.every((list) => list.scrollHeight <= list.clientHeight + 1)), 'facet lists do not scroll inside the panel')
  await subjects.getByRole('button', { name: /Gothic fiction/ }).click()
  await dialog.getByRole('button', { name: 'Show 2 books', exact: true }).waitFor()
  expect(await subjects.getByRole('button', { name: /Gothic fiction/ }).getAttribute('aria-pressed') === 'true', 'the chosen subject is marked')
  await check(page, 'library filters panel', '[role="dialog"]:not([hidden])')
  await dialog.getByRole('button', { name: 'Show 2 books', exact: true }).click()
  await dialog.waitFor({ state: 'hidden' })
  const activeTrigger = page.getByRole('button', { name: 'More filters 1 active', exact: true })
  expect(await activeTrigger.evaluate((node) => node === document.activeElement), 'closing the panel returns focus to its trigger')

  // Applied filters appear below the toolbar and can be removed one by one.
  await page.getByRole('button', { name: 'Remove Gothic fiction filter', exact: true }).click()
  await page.waitForFunction(() => !new URL(location.href).searchParams.has('subject'))
  await trigger.click()
  await dialog.waitFor()
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  expect(await trigger.evaluate((node) => node === document.activeElement), 'Escape closes the panel and returns focus')
  await check(page, 'library controls')

  // Phones: Filters and Sort are one row of large targets; every filter is in
  // the sheet, with few-option filters as chips.
  await page.setViewportSize({ width: 390, height: 844 })
  await page.waitForTimeout(200)
  expect(!(await format.isVisible()), 'quick filters move into the sheet on phones')
  const phoneTrigger = page.getByRole('button', { name: 'Filters', exact: true })
  const [filtersBox, sortBox] = [await phoneTrigger.boundingBox(), await sort.boundingBox()]
  expect(filtersBox.height >= 48 && sortBox.height >= 48, `phone browse controls are 48px targets, got ${filtersBox.height} and ${sortBox.height}`)
  expect(Math.abs(filtersBox.y - sortBox.y) < 2 && filtersBox.x < sortBox.x, 'Filters and Sort share one row on phones')
  await phoneTrigger.click()
  await dialog.waitFor()
  const sheet = await dialog.boundingBox()
  expect(Math.abs(sheet.y + sheet.height - 844) < 2 && sheet.width === 390, 'phones show filters as a bottom sheet')
  const formatChips = dialog.getByRole('group', { name: 'Format' })
  expect(await formatChips.getByRole('button', { pressed: true }).count() === 0, 'no chip is marked until it narrows the results')
  await formatChips.getByRole('button', { name: /^PDF/ }).click()
  await dialog.getByRole('button', { name: 'Show 2 books', exact: true }).click()
  await dialog.waitFor({ state: 'hidden' })
  expect(await page.getByRole('button', { name: 'Filters 1 active', exact: true }).isVisible(), 'the phone trigger counts quick filters too')
  expect(await page.getByRole('button', { name: 'Remove PDF filter', exact: true }).isVisible(), 'phones list quick filters with the other applied filters')
  await sort.click()
  const sortSheet = await sortMenu.boundingBox()
  expect(Math.abs(sortSheet.y + sortSheet.height - 844) < 2, 'phones show sort choices as a bottom sheet')
  await page.keyboard.press('Escape')
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'no horizontal page scrolling on phones')
  await page.setViewportSize({ width: 1440, height: 1000 })

  // Sort and filters apply to books, so Authors offers neither.
  await page.goto(`${base}/library?mode=authors&scope=household`, { waitUntil: 'networkidle' })
  await page.getByRole('group', { name: 'Scope' }).waitFor()
  expect(await page.getByRole('button', { name: /^Sort/ }).count() === 0, 'Authors has no book sort')
  expect(await page.getByRole('button', { name: /filters/i }).count() === 0, 'Authors has no book filters')
}
