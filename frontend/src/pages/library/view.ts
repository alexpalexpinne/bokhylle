import type { BookSort } from '../../api/library'

export type LibraryAccess = { isChild: boolean; canBrowseChild: boolean; isAdmin: boolean }
export type LibraryView = {
  mode: 'books' | 'authors'
  category: 'all' | 'books' | 'comics'
  sort: BookSort
  page: number
  mine: boolean
  member: number | null
  followingOnly: boolean
  query: string
  authorQuery: string
  authorLetter: string
  format: string
  language: string
  series: string
  subject: string
  collection: string
  letter: string
  missing: string
}

function positiveInteger(value?: string | null) {
  if (!value || !/^[1-9]\d*$/.test(value)) return null
  const number = Number(value)
  return Number.isSafeInteger(number) ? number : null
}

export function initial(value: string) {
  return value.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().match(/[\p{L}\p{N}]/u)?.[0] ?? ''
}

export function parseLibraryView(params: URLSearchParams, access: LibraryAccess): LibraryView {
  const get = (key: string) => params.get(key) ?? ''
  const scope = get('scope')
  const member = access.canBrowseChild && !access.isChild ? positiveInteger(/^user-(\d+)$/.exec(scope)?.[1]) : null
  const sort = get('sort')
  const category = get('category')
  const authors = get('mode') === 'authors' && !access.isChild
  const query = get('q')
  const authorQuery = authors ? get('authors_q') : ''
  const collection = access.isChild ? null : positiveInteger(get('collection'))
  return {
    mode: authors ? 'authors' : 'books',
    category: category === 'books' || category === 'comics' ? category : 'all',
    sort: sort === 'title' || sort === 'author' ? sort : 'recent',
    page: positiveInteger(get('page')) ?? 1,
    mine: access.isChild || (!member && scope !== 'household'),
    member,
    query,
    authorQuery,
    authorLetter: authors && !authorQuery ? initial(get('authors_letter')) : '',
    followingOnly: authors && get('following') === '1',
    format: get('format'),
    language: get('language'),
    series: get('series'),
    subject: get('subject'),
    collection: collection ? String(collection) : '',
    letter: initial(get('letter')),
    missing: access.isAdmin && !access.isChild && ['cover', 'description', 'language'].includes(get('missing')) ? get('missing') : '',
  }
}

export function libraryParams(view: LibraryView) {
  const params = new URLSearchParams()
  if (view.query) params.set('q', view.query)
  if (view.member) params.set('scope', `user-${view.member}`)
  else if (!view.mine) params.set('scope', 'household')
  if (view.sort !== 'recent') params.set('sort', view.sort)
  if (view.page > 1) params.set('page', String(view.page))
  for (const name of ['format', 'language', 'series', 'subject', 'collection', 'letter', 'missing'] as const) {
    if (view[name]) params.set(name, view[name])
  }
  if (view.mode === 'authors') {
    params.set('mode', 'authors')
    if (view.authorQuery) params.set('authors_q', view.authorQuery)
    if (view.authorLetter) params.set('authors_letter', view.authorLetter)
    if (view.followingOnly) params.set('following', '1')
  }
  if (view.category !== 'all') params.set('category', view.category)
  return params
}
