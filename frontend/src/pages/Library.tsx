import { LoadingState } from '../components/ui/LoadingState'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Link, useLocation, useNavigate } from 'react-router-dom'
import { ArrowRight, SlidersHorizontal, X } from 'lucide-react'
import { ApiError } from '../api/client'
import {
  type AuthorSummary,
  type BookFacets,
  type BookSort,
  type BookSummary,
  fetchAuthors,
  fetchBookFacets,
  fetchBooks,
  fetchBook,
  setAuthorFollow,
  setBooksSharing,
} from '../api/library'
import { type CollectionSummary, fetchCollections } from '../api/collections'
import { type HouseholdMember, fetchHouseholdMembers } from '../api/users'
import { AuthorAvatar } from '../components/AuthorAvatar'
import { LetterIndex } from '../components/ui/LetterIndex'
import { SearchField } from '../components/ui/SearchField'
import { ScopeTabs } from '../components/ui/ScopeTabs'
import { SegmentedControl } from '../components/ui/SegmentedControl'
import { BookGrid } from '../components/BookGrid'
import { ComicShelf } from '../components/ComicShelf'
import { Button, ButtonLink } from '../components/ui/Button'
import { FacetPicker } from '../components/ui/FacetPicker'
import { PopoverSheet } from '../components/ui/PopoverSheet'
import { ChoiceMenu, type Choice } from '../components/ui/ChoiceMenu'
import { useAuth } from '../auth/useAuth'
import { useMutation } from '../lib/useMutation'
import { initial, libraryParams, parseLibraryView, type LibraryView as View } from './library/view'
import { LibraryHeading } from './library/LibraryHeading'
import { EmptyLibrary } from './library/EmptyLibrary'
import { RetryNotice } from '../components/ui/RetryNotice'
import { browseGeneration, browseSessionGeneration, readBrowseState, saveBrowseState } from '../lib/browseState'

type BooksResult = {
  key: string
  scope: string
  items: BookSummary[]
  total: number
  letters: string[]
  pageSize: number
  error: string | null
}

type AuthorsResult = {
  key: string
  items: AuthorSummary[]
  error: string | null
}

type LibraryVisit = {
  booksResult: BooksResult | null
  authorsResult: AuthorsResult | null
  appended: BookSummary[]
  nextPage: number
  reload: number
  facets: BookFacets | null
  collections: CollectionSummary[]
  members: HouseholdMember[]
}

const sortOptions: { value: BookSort; label: string }[] = [
  { value: 'recent', label: 'Recently added' },
  { value: 'title', label: 'Title' },
  { value: 'author', label: 'Author' },
]

export function Library() {
  const { user, demo } = useAuth()
  if (demo === null) return <LoadingState label="Loading your library…" />
  return <LibraryView key={JSON.stringify([user?.id, user?.role, user?.profileType])} />
}

function LibraryView() {
  const { user, demo } = useAuth()
  const location = useLocation()
  const isChild = user?.profileType === 'child'
  const visitKey = `library:${JSON.stringify([user?.id, user?.role, user?.profileType])}:${location.key}:${location.search}`
  const [saved] = useState(() => readBrowseState<LibraryVisit>(visitKey))
  const dataGeneration = useRef(browseGeneration())
  const sessionGeneration = useRef(browseSessionGeneration())

  const navigate = useNavigate()
  const canBrowseChild = !isChild && (user?.role === 'admin' || demo === true)
  const view = parseLibraryView(new URLSearchParams(location.search), {
    isChild, canBrowseChild, isAdmin: user?.role === 'admin',
  })
  const { mode, category, sort, page, member, mine, query, authorQuery, authorLetter, followingOnly,
    format, language, series, subject, collection, letter, missing } = view
  function updateView(patch: Partial<View>) {
    const search = libraryParams({ ...view, page: 1, ...patch }).toString()
    navigate({ pathname: location.pathname, search, hash: location.hash }, { replace: true, preventScrollReset: true })
  }

  const [savedPages] = useState(() => readBrowseState<number>(`view:${visitKey}`) ?? saved?.nextPage ?? page + 1)

  const [booksResult, setBooksResult] = useState<BooksResult | null>(saved?.booksResult ?? null)
  const [authorsResult, setAuthorsResult] = useState<AuthorsResult | null>(saved?.authorsResult ?? null)
  const [followError, setFollowError] = useState<string | null>(null)
  const [shelfNotice, setShelfNotice] = useState<string | null>(null)
  const sharingMutation = useMutation()
  const [selectingBooks, setSelectingBooks] = useState(false)
  const [ownedBookIds, setOwnedBookIds] = useState<Set<number>>(new Set())
  const [ownershipLoading, setOwnershipLoading] = useState(false)
  const [selectedBookIds, setSelectedBookIds] = useState<Set<number>>(new Set())
  const [sharingNotice, setSharingNotice] = useState<string | null>(null)
  const [facets, setFacets] = useState<BookFacets | null>(saved?.facets ?? null)
  const [collections, setCollections] = useState<CollectionSummary[]>(saved?.collections ?? [])
  const [members, setMembers] = useState<HouseholdMember[]>(saved?.members ?? [])
  const [reload, setReload] = useState(saved?.reload ?? 0)
  const [authorsRetry, setAuthorsRetry] = useState(0)
  const [refreshingBooks, setRefreshingBooks] = useState(false)
  const [refreshingAuthors, setRefreshingAuthors] = useState(false)
  const [appended, setAppended] = useState<BookSummary[]>(saved?.appended ?? [])
  const [nextPage, setNextPage] = useState(saved?.nextPage ?? savedPages)
  const loadedPage = useRef(nextPage - 1)
  const [loadingMore, setLoadingMore] = useState(false)
  const [loadMoreError, setLoadMoreError] = useState<string | null>(null)
  const [restoreError, setRestoreError] = useState<string | null>(null)
  const loadingMoreRef = useRef(false)
  const loadMoreFailed = useRef(false)
  const sentinelRef = useRef<HTMLDivElement | null>(null)

  const trimmedQuery = query.trim()
  const memberName = member
    ? (members.find((entry) => entry.id === member)?.displayName ?? 'Member')
    : null
  const booksKey = JSON.stringify([trimmedQuery, sort, page, mine, member, category, format, language, series, subject, collection, letter, missing])
  const scopeKey = `${mine}|${member}`
  const authorsKey = `${mine}|${followingOnly}|${member}`
  const firstBooksKey = useRef(booksKey)
  const currentBooksKey = useRef(booksKey)
  currentBooksKey.current = booksKey
  const previousBooksKey = useRef(booksKey)

  const loadPage = useCallback((number: number) => {
    return fetchBooks(sort, number, 24, {
      mine, user: member ?? undefined, kind: category === 'all' ? undefined : category, q: trimmedQuery,
      format, language, series, subject, collection: collection ? Number(collection) : undefined, letter, missing,
    })
  }, [sort, mine, member, category, trimmedQuery, format, language, series, subject, collection, letter, missing])

  useEffect(() => {
    saveBrowseState(visitKey, { booksResult, authorsResult, appended, nextPage, reload, facets, collections, members }, dataGeneration.current)
    if (booksResult?.key === booksKey) saveBrowseState(`view:${visitKey}`, nextPage, sessionGeneration.current)
  }, [visitKey, booksResult, authorsResult, appended, nextPage, reload, booksKey, facets, collections, members])

  useEffect(() => {
    if (mode !== 'books') {
      return
    }

    let cancelled = false
    const generation = browseSessionGeneration()

    const requestKey = booksKey
    const timer = setTimeout(
      () => {
        setRefreshingBooks(true)
        loadPage(page)
          .then(async (result) => {
            if (!cancelled && generation === browseSessionGeneration()) {
              dataGeneration.current = browseGeneration()
              setBooksResult({
                key: requestKey,
                scope: `${mine}|${member}`,
                items: result.items,
                total: result.total,
                letters: result.letters ?? [],
                pageSize: result.pageSize,
                error: null,
              })
              // Revalidate every restored page, rather than keeping old book
              // metadata indefinitely or forcing Back to return to page one.
              if (requestKey === firstBooksKey.current && savedPages > page + 1) {
                try {
                  const last = Math.min(savedPages - 1, Math.ceil(result.total / Math.max(1, result.pageSize)))
                  const pages = []
                  // Bound concurrent work when returning to a deep scroll position.
                  for (let number = page + 1; number <= last; number += 3) {
                    if (cancelled || generation !== browseSessionGeneration()) return
                    pages.push(...await Promise.all(Array.from({ length: Math.min(3, last - number + 1) }, (_, i) => loadPage(number + i))))
                  }
                  if (cancelled || generation !== browseSessionGeneration() || currentBooksKey.current !== requestKey) return
                  setAppended(pages.flatMap((entry) => entry.items))
                  loadedPage.current = page + pages.length
                  setNextPage(loadedPage.current + 1)
                } catch {
                  if (!cancelled && currentBooksKey.current === requestKey) setRestoreError('Could not restore all your books. Please try again.')
                }
              }
            }
          })
          .finally(() => { if (!cancelled && generation === browseSessionGeneration()) setRefreshingBooks(false) })
          .catch((caught: unknown) => {
            if (!cancelled && generation === browseSessionGeneration()) {
              setBooksResult((previous) => ({
                key: requestKey,
                scope: `${mine}|${member}`,
                items: previous?.key === requestKey ? previous.items : [],
                total: previous?.key === requestKey ? previous.total : 0,
                letters: previous?.key === requestKey ? previous.letters : [],
                pageSize: previous?.key === requestKey ? previous.pageSize : 24,
                error: caught instanceof ApiError ? caught.message : 'Failed to load library',
              }))
            }
          })
      },
      trimmedQuery ? 125 : 0,
    )

    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [mode, trimmedQuery, page, mine, member, reload, savedPages, booksKey, loadPage])

  useEffect(() => {
    if (previousBooksKey.current === booksKey) return
    previousBooksKey.current = booksKey
    setAppended([])
    setNextPage(page + 1)
    loadedPage.current = page
    loadMoreFailed.current = false
    setLoadMoreError(null)
    setRestoreError(null)
  }, [booksKey, page])

  useEffect(() => {
    if (!canBrowseChild) return

    let cancelled = false
    fetchHouseholdMembers()
      .then((value) => {
        if (!cancelled) {
          setMembers(value.members.filter((entry) => entry.id !== user?.id && entry.profileType === 'child'))
        }
      })
      .catch((caught: unknown) => console.warn('library.read_failed', caught))

    return () => {
      cancelled = true
    }
  }, [canBrowseChild, user?.id])

  useEffect(() => {
    if (mode !== 'books') {
      return
    }

    let cancelled = false
    if (!isChild) fetchBookFacets(mine, member ?? undefined)
      .then((value) => {
        if (!cancelled) {
          setFacets(value)
        }
      })
      .catch((caught: unknown) => console.warn('library.read_failed', caught))
    if (!isChild) fetchCollections()
      .then((value) => {
        if (!cancelled) {
          setCollections(value)
        }
      })
      .catch((caught: unknown) => console.warn('library.read_failed', caught))

    return () => {
      cancelled = true
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mode, mine, member, followingOnly, isChild])

  useEffect(() => {
    if (mode !== 'authors' || isChild) {
      return
    }

    let cancelled = false

    const generation = browseSessionGeneration()
    async function load() {
      setRefreshingAuthors(true)
      await fetchAuthors(mine, followingOnly, member ?? undefined)
      .then((items) => {
        if (!cancelled && generation === browseSessionGeneration()) {
          dataGeneration.current = browseGeneration()
          setAuthorsResult({ key: authorsKey, items, error: null })
        }
      })
      .catch((caught: unknown) => {
        if (!cancelled && generation === browseSessionGeneration()) {
          setAuthorsResult((previous) => ({
            key: authorsKey,
            items: previous?.key === authorsKey ? previous.items : [],
            error: caught instanceof ApiError ? caught.message : 'Failed to load authors',
          }))
        }
      })
      .finally(() => { if (!cancelled && generation === browseSessionGeneration()) setRefreshingAuthors(false) })
    }
    void load()

    return () => {
      cancelled = true
    }
  }, [mode, mine, followingOnly, isChild, member, authorsRetry, authorsKey])

  const booksLoading = mode === 'books' && booksResult?.key !== booksKey
  const baseBooks = booksResult?.key === booksKey ? booksResult.items : []
  const books = appended.length && booksResult?.key === booksKey
    ? [...new Map([...baseBooks, ...appended].map((book) => [book.id, book])).values()] : baseBooks
  const displayedBooks = booksLoading
    ? booksResult?.scope === scopeKey ? booksResult.items : []
    : books
  const displayedBookKey = displayedBooks.map((book) => book.id).join(',')
  useEffect(() => {
    if (!selectingBooks) return
    let cancelled = false
    async function loadOwnership() {
      setOwnershipLoading(true)
      const ids = displayedBookKey.split(',').filter(Boolean).map(Number)
      const results = await Promise.allSettled(ids.map((id) => fetchBook(id)))
      if (cancelled) return
      const owned = new Set<number>()
      for (const result of results) {
        if (result.status === 'fulfilled' && result.value.sharing) owned.add(result.value.id)
      }
      setOwnedBookIds(owned)
      setSelectedBookIds(new Set())
      setOwnershipLoading(false)
      if (results.some((result) => result.status === 'rejected')) setSharingNotice('Some books could not be checked. Only confirmed books you acquired can be selected.')
    }
    void loadOwnership()
    return () => { cancelled = true }
  }, [selectingBooks, displayedBookKey])
  const total = booksResult?.key === booksKey ? booksResult.total : 0
  const booksError = booksResult?.key === booksKey ? booksResult.error : null
  const booksLoaded = booksResult?.key === booksKey
  const hasMore = booksLoaded && nextPage <= Math.ceil(total / Math.max(1, booksResult?.pageSize ?? 24))

  function setAuthorState(authorId: number, update: Partial<AuthorSummary>) {
    setAuthorsResult((current) =>
      current
        ? {
            ...current,
            items: current.items.map((item) =>
              item.id === authorId ? { ...item, ...update } : item,
            ),
          }
        : current,
    )
  }

  async function toggleAuthorFollow(author: AuthorSummary) {
    const next = !author.following
    setAuthorState(author.id, { following: next, autoAcquire: next ? author.autoAcquire : false })
    try {
      await setAuthorFollow(author.id, next)
      if (followingOnly && !next) {
        setAuthorsResult((current) =>
          current
            ? { ...current, items: current.items.filter((item) => item.id !== author.id) }
            : current,
        )
      }
    } catch {
      setAuthorState(author.id, {
        following: author.following,
        autoAcquire: author.autoAcquire,
      })
      setFollowError('Could not update that follow. Try again.')
    }
  }

  async function loadMore(retry = false) {
    if (loadingMoreRef.current || refreshingBooks || !hasMore || nextPage <= loadedPage.current || (loadMoreFailed.current && !retry)) {
      return
    }
    const requestKey = booksKey
    const generation = browseSessionGeneration()
    loadingMoreRef.current = true
    loadMoreFailed.current = false
    setLoadingMore(true)
    setLoadMoreError(null)
    try {
      const result = await loadPage(nextPage)
      if (currentBooksKey.current === requestKey && generation === browseSessionGeneration()) {
        // An observer callback from the old render can still be queued when
        // this fast response lands. Mark the page synchronously before React
        // commits the new list and continuation.
        loadedPage.current = nextPage
        setAppended((current) => [...current, ...result.items])
        setNextPage(nextPage + 1)
      }
    } catch {
      if (currentBooksKey.current === requestKey && generation === browseSessionGeneration()) {
        loadMoreFailed.current = true
        setLoadMoreError('Could not load more books. Your current books are still shown.')
      }
    } finally {
      loadingMoreRef.current = false
      setLoadingMore(false)
    }
  }

  useEffect(() => {
    const node = sentinelRef.current
    if (!node || !hasMore || loadMoreError || restoreError || refreshingBooks) {
      return
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          void loadMore()
        }
      },
      { rootMargin: '600px' },
    )
    observer.observe(node)
    return () => observer.disconnect()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasMore, loadingMore, loadMoreError, restoreError, refreshingBooks, appended.length, booksKey, nextPage])
  const filtersActive = Boolean(format || language || series || subject || collection || missing || letter)
  const groupedComics = mode === 'books' && category === 'comics' && !trimmedQuery && !filtersActive && !letter && !selectingBooks
  const hasComics = facets?.publicationKinds?.some((item) => (item.value === 'comic' || item.value === 'manga') && item.count > 0) ?? false
  const hasBooks = facets?.publicationKinds?.some((item) => (item.value === 'book' || item.value === 'unknown') && item.count > 0) ?? false
  const isEmptyShelf = mode === 'books' && page === 1 && booksLoaded && !booksError && !trimmedQuery && !filtersActive && category === 'all' && total === 0

  const authorsLoading = mode === 'authors' && authorsResult?.key !== authorsKey
  const authors = authorsResult?.key === authorsKey ? authorsResult.items : []
  const bookLetters = new Set(
    (booksResult?.key === booksKey ? booksResult.letters : []) ?? [],
  )
  const authorLetters = new Set(
    authors.map((author) => initial(author.name)).filter(Boolean),
  )
  const letterForBook = (book: BookSummary) =>
    initial(sort === 'author' ? (book.authors[0] ?? book.title) : book.title)
  const filteredAuthors = authors.filter((author) => {
    const name = author.name.toLowerCase()
    if (authorQuery && !name.includes(authorQuery.toLowerCase())) {
      return false
    }
    if (authorLetter && initial(name) !== authorLetter) {
      return false
    }
    return true
  })
  const authorsError = authorsResult?.key === authorsKey ? authorsResult.error : null

  const collectionName = (value: string) =>
    collections.find((item) => String(item.id) === value)?.name ?? value

  const missingLabels: Record<string, string> = {
    cover: 'Missing covers',
    description: 'Missing descriptions',
    language: 'Missing language',
  }

  // Format and Language are quick filters on wider screens. On phones every
  // filter lives in the Filters sheet beside Sort.
  const showFormat = !isChild && mode === 'books' && (facets?.formats?.length ?? 0) > 1
  const showLanguage = !isChild && mode === 'books' && (facets?.languages?.length ?? 0) > 1
  // A linked value missing from the facets stays visible as the current choice.
  const withCurrent = (choices: Choice[], value: string, label: string) =>
    value && !choices.some((choice) => choice.value === value) ? [...choices, { value, label }] : choices
  const formatChoices = withCurrent([
    { value: '', label: 'All formats', short: 'All' },
    ...(facets?.formats ?? []).map((facet) => ({ value: facet.value, label: facet.value.toUpperCase(), count: facet.count })),
  ], format, format.toUpperCase())
  const languageName = (value: string) => value === 'und' ? 'Unknown' : value.toUpperCase()
  const languageChoices = withCurrent([
    { value: '', label: 'All languages', short: 'All' },
    ...(facets?.languages ?? []).map((facet) => ({ value: facet.value, label: languageName(facet.value), count: facet.count })),
  ], language, languageName(language))
  const changeFormat = (value: string) => updateView({ format: value })
  const changeLanguage = (value: string) => updateView({ language: value })
  const seriesFacets = facets?.series ?? []
  const subjectFacets = facets?.subjects ?? []
  const filterPanelHasChoices = collections.length > 0 || seriesFacets.length > 0 || subjectFacets.length > 0
  const filtersOnWideScreens = !isChild && filterPanelHasChoices
  const filtersOnPhone = filtersOnWideScreens || showFormat || showLanguage

  const activeFilters = [
    letter ? { key: 'letter', label: `Starts with ${letter.toUpperCase()}`, quick: false, clear: () => updateView({ letter: '' }) } : null,
    format ? { key: 'format', label: format.toUpperCase(), quick: showFormat, clear: () => changeFormat('') } : null,
    language
      ? {
          key: 'language',
          label: languageName(language),
          quick: showLanguage,
          clear: () => changeLanguage(''),
        }
      : null,
    series ? { key: 'series', label: series, quick: false, clear: () => updateView({ series: '' }) } : null,
    subject
      ? {
          key: 'subject',
          quick: false,
          label:
            subjectFacets.find((facet) => (facet.normalized === subject || facet.aliases?.includes(subject)))?.name ?? subject,
          clear: () => updateView({ subject: '' }),
        }
      : null,
    collection
      ? {
          key: 'collection',
          quick: false,
          label: collectionName(collection),
          clear: () => updateView({ collection: '' }),
        }
      : null,
    missing
      ? {
          key: 'missing',
          quick: false,
          label: missingLabels[missing] ?? 'Missing metadata',
          clear: () => updateView({ missing: '' }),
        }
      : null,
  ].filter((filter): filter is NonNullable<typeof filter> => filter !== null)

  const activeFilterCount = activeFilters.length
  // The wide-screen Filters count leaves out the quick filters shown beside it.
  const panelFilterCount = activeFilters.filter((filter) => !filter.quick).length

  function clearAllFilters() {
    updateView({ format: '', language: '', series: '', subject: '', collection: '', missing: '', letter: '', category: 'all' })
  }

  function changeScope(value: string) {
    const child = /^user-(\d+)$/.exec(value)
    updateView({ member: child ? Number(child[1]) : null, mine: value === 'mine', letter: '', authorLetter: '' })
    setSelectingBooks(false)
    setSharingNotice(null)
    setShelfNotice(null)
  }

  const scopeLabel = memberName ? `${memberName}'s shelf` : mine ? 'Your shelf' : 'Household library'
  const searchLabel = memberName ? `Search ${memberName}'s shelf` : mine ? 'Search your shelf' : 'Search the household library'
  const scopeOptions = [
    { value: 'mine', label: 'My shelf' },
    { value: 'household', label: 'Household' },
    ...members.map((entry) => ({ value: `user-${entry.id}`, label: entry.displayName })),
  ]
  const scope = member ? `user-${member}` : mine ? 'mine' : 'household'

  const description =
    mode === 'authors'
      ? memberName
        ? `Authors on ${memberName}'s shelf.`
        : mine
          ? 'Authors on your shelf.'
          : 'Authors in the household library.'
      : trimmedQuery
        ? booksLoaded ? `${total} ${total === 1 ? 'result' : 'results'} for “${trimmedQuery}”` : 'Searching…'
        : category === 'comics'
          ? 'Comics and manga, arranged by series.'
        : booksLoaded && total > 0
          ? `${total} ${total === 1 ? 'book' : 'books'} ${
              memberName
                ? `on ${memberName}'s shelf`
                : mine
                  ? 'on your shelf'
                  : 'in the household library'
            }`
          : isChild
            ? 'Books an adult adds to your shelf will appear here.'
            : memberName
              ? `Everything ${memberName} has collected.`
              : mine
                ? 'Everything you have collected, ready to open or send to your reader.'
                : 'Every book in the household library.'

  const canShare = mode === 'books' && mine && !member && !isChild && !demo && (!isEmptyShelf || selectingBooks)
  const sharingLabel = selectingBooks ? 'Done selecting' : 'Change sharing for several books'
  function toggleSharing() {
    setSelectingBooks((current) => !current)
    setSelectedBookIds(new Set())
    setOwnedBookIds(new Set())
    setOwnershipLoading(true)
    setSharingNotice(null)
  }

  return (
    <section>
      <LibraryHeading view={view} child={isChild} admin={user?.role === 'admin'} title={scopeLabel} description={description}
        scope={scope} scopes={scopeOptions} changeScope={changeScope}
        sharing={canShare ? { label: sharingLabel, toggle: toggleSharing } : undefined} />
      {shelfNotice && <p role="status" className="mt-3 border-l-2 border-accent pl-3 text-sm text-ink-soft">{shelfNotice}</p>}

      {/* Publication tabs help only when the library holds both kinds, or a link opened one. */}
      {mode === 'books' && ((hasBooks && hasComics) || category !== 'all') && <div className="mt-2 sm:mt-6">
        <ScopeTabs
          ariaLabel="Publication type"
          value={category}
          onChange={(value) => updateView({
            category: value, letter: '', format: '', series: '',
            sort: value === 'comics' && sort === 'author' ? 'recent' : sort,
          })}
          options={[
            { value: 'all', label: 'All' },
            ...(hasBooks || category === 'books' ? [{ value: 'books' as const, label: 'Books' }] : []),
            ...(hasComics || category === 'comics' ? [{ value: 'comics' as const, label: 'Comics & Manga' }] : []),
          ]}
        />
      </div>}

      {mode === 'authors' && followError && (
        <p className="mt-3 text-sm text-danger">{followError}</p>
      )}

      {mode === 'authors' && (
        <div className="mt-6 flex flex-wrap items-center gap-2">
          <SegmentedControl
            ariaLabel="Author view"
            value={followingOnly ? 'following' : 'all'}
            onChange={(value) => updateView({ followingOnly: value === 'following', authorLetter: '' })}
            options={[
              { value: 'all', label: 'All authors' },
              { value: 'following', label: 'Following' },
            ]}
          />
        </div>
      )}

      <div className="sticky top-[var(--app-header-height)] z-30 -mx-4 mt-1 bg-canvas/90 px-4 py-2 backdrop-blur sm:-mx-6 sm:mt-6 sm:py-3 sm:px-6 lg:-mx-8 lg:px-8">
        {mode === 'books' && (
          <div className="w-full sm:max-w-md">
            <SearchField
              value={query}
              onChange={(value) => updateView({ query: value, letter: '' })}
              placeholder={searchLabel}
              ariaLabel={searchLabel}
              action={query ? (
                <button type="button" onClick={() => updateView({ query: '' })} aria-label="Clear search" className="text-ink-faint hover:text-accent">
                  <X size={14} aria-hidden />
                </button>
              ) : undefined}
            />
          </div>
        )}
        {mode === 'authors' && (
          <div className="w-full sm:max-w-md">
            <SearchField
              value={authorQuery}
              onChange={(value) => updateView({ authorQuery: value, authorLetter: '' })}
              placeholder="Search your authors…"
              ariaLabel="Search authors"
            />
          </div>
        )}

        {(mode === 'books' || !followingOnly) && (
          <div className="mt-2 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 sm:mt-3">
            {!isChild && <div className="hidden sm:block">
              <ScopeTabs ariaLabel="Scope" value={scope} onChange={changeScope} options={scopeOptions} />
            </div>}
            {mode === 'books' && !isEmptyShelf && (!trimmedQuery || filtersOnPhone) && (
              <div className="flex w-full items-center gap-2 sm:-ml-2.5 sm:w-auto sm:gap-1">
                {(showFormat || showLanguage) && (
                  <div className="hidden items-center gap-1 sm:flex">
                    {showFormat && (
                      <ChoiceMenu
                        label="Format"
                        title="Format"
                        value={format}
                        active={Boolean(format)}
                        choices={formatChoices}
                        onChange={changeFormat}
                      />
                    )}
                    {showLanguage && (
                      <ChoiceMenu
                        label="Language"
                        title="Language"
                        value={language}
                        active={Boolean(language)}
                        choices={languageChoices}
                        onChange={changeLanguage}
                      />
                    )}
                  </div>
                )}
                {filtersOnPhone && (
                  <PopoverSheet
                    title="Filters"
                    layout="panel"
                    triggerClassName={`pressable inline-flex min-h-12 shrink-0 items-center justify-center gap-2 rounded-[3px] border border-line px-4 text-sm font-medium text-ink transition-[background-color,color,transform] duration-150 ease-smooth hover:bg-surface-2 sm:min-h-10 sm:flex-none sm:gap-1.5 sm:border-transparent sm:px-2.5 sm:text-xs ${filtersOnWideScreens ? '' : 'sm:hidden'}`}
                    trigger={<>
                      <SlidersHorizontal size={15} aria-hidden className="shrink-0 text-ink-muted" />
                      <span className="sm:hidden">Filters</span>
                      <span className="hidden sm:inline">{showFormat || showLanguage ? 'More filters' : 'Filters'}</span>
                      {activeFilterCount > 0 && <span className="tabular-nums text-accent sm:hidden">{activeFilterCount}<span className="sr-only"> active</span></span>}
                      {panelFilterCount > 0 && <span className="hidden tabular-nums text-accent sm:inline">{panelFilterCount}<span className="sr-only"> active</span></span>}
                    </>}
                    footer={(close) => (
                      <div className="flex items-center justify-between gap-3">
                        <Button variant="ghost" disabled={activeFilterCount === 0} onClick={clearAllFilters}>Clear all</Button>
                        <Button variant="primary" className="flex-1 sm:flex-none" onClick={close}>
                          {booksLoaded ? `Show ${total} ${total === 1 ? 'book' : 'books'}` : 'Show books'}
                        </Button>
                      </div>
                    )}
                  >
                    {() => (
                      <div className="space-y-6">
                        {showFormat && <FilterChips className="sm:hidden" label="Format" value={format} choices={formatChoices} onChange={changeFormat} />}
                        {showLanguage && <FilterChips className="sm:hidden" label="Language" value={language} choices={languageChoices} onChange={changeLanguage} />}
                        {collections.length > 0 && (
                          <FacetPicker
                            label="Collection"
                            value={collection}
                            options={collections.map((item) => ({ value: String(item.id), label: item.name, count: item.bookCount }))}
                            onChange={(value) => updateView({ collection: value })}
                          />
                        )}

                        {seriesFacets.length > 0 && (
                          <FacetPicker
                            label="Series"
                            value={series}
                            options={seriesFacets.map((facet) => ({
                              value: facet.value,
                              label: facet.value,
                              count: facet.count,
                            }))}
                            onChange={(value) => updateView({ series: value })}
                          />
                        )}

                        {subjectFacets.length > 0 && (
                          <FacetPicker
                            label="Subject"
                            value={subjectFacets.find((facet) => facet.normalized === subject || facet.aliases?.includes(subject))?.normalized ?? subject}
                            options={subjectFacets.map((facet) => ({
                              value: facet.normalized,
                              label: facet.name,
                              count: facet.count,
                            }))}
                            onChange={(value) => updateView({ subject: value })}
                          />
                        )}
                      </div>
                    )}
                  </PopoverSheet>
                )}
                {!trimmedQuery && <ChoiceMenu
                  className="flex-1 justify-center border border-line sm:flex-none sm:justify-start sm:border-transparent"
                  label="Sort"
                  title="Sort by"
                  value={sort}
                  choices={sortOptions.filter((option) => category !== 'comics' || option.value !== 'author')}
                  onChange={(value) => updateView({ sort: value as BookSort, letter: '' })}
                />}
              </div>
            )}
          </div>
        )}
      </div>

      {mode === 'books' && activeFilters.length > 0 && (
        <div role="group" aria-label="Active filters" className={`mt-4 flex flex-wrap items-center gap-2 ${trimmedQuery || activeFilters.some((filter) => !filter.quick) || activeFilters.length > 1 ? '' : 'sm:hidden'}`}>
          {activeFilters.map((filter) => (
            <button
              key={filter.key}
              type="button"
              aria-label={`Remove ${filter.label} filter`}
              onClick={filter.clear}
              className={`inline-flex min-h-11 items-center gap-1.5 rounded-full bg-surface-2 px-3 text-sm text-ink-soft transition-colors hover:bg-surface-3 hover:text-ink sm:min-h-8 sm:text-xs ${filter.quick && !trimmedQuery ? 'sm:hidden' : ''}`}
            >
              {filter.label}
              <X size={12} aria-hidden />
            </button>
          ))}
          {activeFilters.length > 1 && (
            <button
              type="button"
              onClick={clearAllFilters}
              className="inline-flex min-h-11 items-center px-1 text-sm text-ink-muted underline-offset-4 transition-colors hover:text-ink hover:underline sm:min-h-8 sm:text-xs"
            >
              Clear all
            </button>
          )}
        </div>
      )}

      {booksError && (
        <RetryNotice className="mt-6" message={booksError} busy={refreshingBooks} onRetry={() => setReload((value) => value + 1)} />
      )}

      {mode === 'books' && !trimmedQuery && sort !== 'recent' && !groupedComics && (
        <LetterIndex
          active={letter}
          available={bookLetters}
          label={sort === 'author' ? 'authors' : 'titles'}
          onSelect={(value) => updateView({ letter: value })}
        />
      )}
      {mode === 'authors' && !authorQuery && (
        <LetterIndex label="authors" active={authorLetter} available={authorLetters} onSelect={(value) => updateView({ authorLetter: value })} />
      )}

      <div className="mt-4 sm:mt-8">
        {canShare && <div className="sm:mb-4">
          <details className="hidden sm:block">
            <summary className="flex min-h-11 w-fit cursor-pointer list-none items-center text-sm text-ink-muted hover:text-ink [&::-webkit-details-marker]:hidden">More</summary>
            <Button variant="ghost" size="sm" disabled={!!sharingMutation.busyKey} onClick={toggleSharing}>{sharingLabel}</Button>
          </details>
          {selectingBooks && <div className="mt-3 space-y-3 border-y border-line py-3">
            <div className="flex flex-wrap items-center gap-3">
              <span className="text-xs text-ink-muted">{selectedBookIds.size} selected</span>
              <Button variant="ghost" size="sm" disabled={ownershipLoading || !!sharingMutation.busyKey} onClick={() => setSelectedBookIds(new Set(displayedBooks.filter((book) => ownedBookIds.has(book.id)).map((book) => book.id)))}>Select visible books I acquired</Button>
              {(['private', 'shared'] as const).map((sharing) => <Button key={sharing} size="sm" disabled={ownershipLoading || !selectedBookIds.size || !!sharingMutation.busyKey} onClick={() => void sharingMutation.run(sharing, () => setBooksSharing([...selectedBookIds], sharing), 'Could not update sharing', () => { setSelectedBookIds(new Set()); setReload((current) => current + 1); setSharingNotice(`Your sharing for the selected books is now ${sharing}. Independent owners keep their access and sharing choice.`) })}>{sharingMutation.busyKey === sharing ? 'Saving…' : sharing === 'private' ? 'Make private' : 'Share with household'}</Button>)}
            </div>
            <p className="text-xs text-ink-muted">Only books you acquired can be changed. Books added from someone else's shared collection belong to their owner.</p>
            {ownershipLoading && <p role="status" className="text-xs text-ink-muted">Checking which books you acquired…</p>}
          </div>}
          {sharingNotice && <p role="status" className="mt-3 text-sm text-ink-soft">{sharingNotice}</p>}
          {sharingMutation.error && <p role="alert" className="mt-3 text-sm text-danger">{sharingMutation.error}</p>}
        </div>}
        {mode === 'books' ? isEmptyShelf ? (
          <EmptyLibrary key={scopeKey} mine={mine} member={member} memberName={memberName} browse={() => changeScope('household')}
            onAdded={(message) => { setShelfNotice(message); setReload((value) => value + 1) }} />
        ) : groupedComics && total > 0 ? (
          <ComicShelf mine={mine} user={member ?? undefined} sort={sort === 'title' ? 'title' : 'recent'} />
        ) : (
          <>
            {booksLoading && (
              <LoadingState
                key={booksKey}
                label={trimmedQuery ? 'Searching your library…' : 'Loading your library…'}
                className="mb-5"
              />
            )}
            {(!booksError || displayedBooks.length > 0) && (!booksLoading || displayedBooks.length > 0) && (
            <BookGrid
              books={displayedBooks}
              selectedIds={selectedBookIds}
              selectableIds={ownedBookIds}
              selectionDisabled={ownershipLoading || !!sharingMutation.busyKey}
              onSelect={selectingBooks && mine && !member && !isChild ? (bookId, selected) => setSelectedBookIds((current) => { const next = new Set(current); if (selected) next.add(bookId); else next.delete(bookId); return next }) : undefined}
              appearance="shelf"
              letterFor={letterForBook}
              className={booksLoading ? 'opacity-60 transition-opacity' : undefined}
              emptyTitle="No matching books"
              emptyMessage={
                letter ? `No ${sort === 'author' ? 'authors' : 'titles'} beginning with ${letter.toUpperCase()}.`
                  : format && trimmedQuery ? `No ${format.toUpperCase()}s match “${trimmedQuery}”.`
                  : filtersActive || category !== 'all' ? 'No books match these filters.'
                  : trimmedQuery ? `No books match “${trimmedQuery}” in ${scopeLabel}.`
                  : 'This page has no books.'
              }
              emptyAction={
                letter ? <Button onClick={() => updateView({ letter: '' })}>Show all</Button>
                  : format ? <Button onClick={() => changeFormat('')}>Clear format</Button>
                  : filtersActive || category !== 'all' ? <Button onClick={clearAllFilters}>Clear filters</Button>
                  : page > 1 ? <Button onClick={() => updateView({ page: 1 })}>Return to first page</Button>
                  : isChild ? user?.canRequest && <ButtonLink to="/requests">Request a book</ButtonLink>
                  : mine || member ? <Button variant="primary" onClick={() => changeScope('household')}>Search household for “{trimmedQuery}”</Button>
                  : <ButtonLink to={`/discover?q=${encodeURIComponent(trimmedQuery)}`} variant="primary">
                    Search Discover for “{trimmedQuery}”<ArrowRight size={15} aria-hidden />
                  </ButtonLink>
              }
            />
            )}
            {loadMoreError && <RetryNotice className="mt-6" message={loadMoreError} busy={loadingMore} onRetry={() => void loadMore(true)} />}
            {restoreError && <RetryNotice className="mt-6" message={restoreError} busy={refreshingBooks} onRetry={() => { setRestoreError(null); setReload((value) => value + 1) }} />}
            {hasMore && !loadMoreError && !restoreError && (
              <div ref={sentinelRef} className="mt-8 flex items-center justify-center gap-4">
                <Button
                  variant="secondary"
                  size="sm"
                  disabled={loadingMore}
                  onClick={() => void loadMore()}
                >
                  {loadingMore ? 'Loading…' : `Load more (${books.length} of ${total})`}
                </Button>
              </div>
            )}
          </>
        ) : (
          <>
            {authorsError && (
              <RetryNotice className="mb-6" message={authorsError} busy={refreshingAuthors} onRetry={() => setAuthorsRetry((value) => value + 1)} />
            )}
            {authorsLoading ? (
              <div className="grid gap-x-8 sm:grid-cols-2 lg:grid-cols-3">
                {Array.from({ length: 6 }).map((_, index) => (
                  <div key={index} className="h-16 animate-pulse border-b border-line" />
                ))}
              </div>
            ) : authorsError && authors.length === 0 ? null : authors.length === 0 ? (
              <p className="border-l-2 border-line pl-4 text-sm text-ink-muted">
                No authors yet. They appear here as your shelf grows.
              </p>
            ) : (
              <div className="grid gap-x-8 sm:grid-cols-2 lg:grid-cols-3">
                {filteredAuthors.length === 0 && (
                  <p className="py-6 text-sm text-ink-muted">
                    No matching authors here.{' '}
                    <Link to="/discover" className="text-accent hover:text-accent-strong">
                      Find authors in Discover →
                    </Link>
                  </p>
                )}
                {filteredAuthors.map((author) => (
                  <div
                    key={author.id}
                    data-letter={initial(author.name)}
                    className="flex flex-wrap items-center gap-3 border-b border-line py-4"
                  >
                    <Link
                      to={`/authors/${author.id}`}
                      state={{ authorReturnTo: `${location.pathname}${location.search}${location.hash}` }}
                      className="group flex min-w-0 flex-1 items-center gap-3"
                    >
                      <AuthorAvatar
                        authorId={author.id}
                        name={author.name}
                        className="h-10 w-10 text-base"
                      />
                      <span className="min-w-0">
                        <span className="block truncate font-display text-base text-ink transition-colors group-hover:text-accent">
                          {author.name}
                        </span>
                        <span className="mt-0.5 block font-sans text-[11px] uppercase tracking-[0.14em] text-ink-faint">
                          {author.bookCount} {author.bookCount === 1 ? 'book' : 'books'}
                          {author.following ? ' · Following' : ''}
                          {author.autoAcquire ? ' · Automatic new releases' : ''}
                        </span>
                      </span>
                    </Link>
                    <div className="flex items-center gap-2">
                      <Button
                        variant={author.following ? 'secondary' : 'ghost'}
                        size="sm"
                        onClick={() => void toggleAuthorFollow(author)}
                      >
                        {author.following ? 'Following' : 'Follow'}
                      </Button>

                    </div>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </section>
  )
}

/**
 * Few-option filters as chips in the phone Filters sheet. Like the facet
 * lists, nothing is marked until a choice narrows the results; choosing the
 * marked chip again clears it.
 */
function FilterChips({ label, value, choices, onChange, className = '' }: { label: string; value: string; choices: Choice[]; onChange: (value: string) => void; className?: string }) {
  return (
    <fieldset className={className}>
      <legend className="text-xs uppercase tracking-[0.14em] text-ink-faint">{label}</legend>
      <div className="mt-2 flex flex-wrap gap-2">
        {choices.filter((choice) => choice.value !== '').map((choice) => {
          const chosen = choice.value === value
          return (
            <button
              key={choice.value}
              type="button"
              aria-pressed={chosen}
              onClick={() => onChange(chosen ? '' : choice.value)}
              className={`inline-flex min-h-11 items-center gap-1.5 rounded-full px-4 text-sm transition-colors ${
                chosen ? 'bg-accent text-accent-ink' : 'bg-surface-2 text-ink-soft hover:bg-surface-3 hover:text-ink'
              }`}
            >
              {choice.label}
              {choice.count !== undefined && <span className={chosen ? 'opacity-80' : 'text-ink-faint'}>{choice.count}</span>}
            </button>
          )
        })}
      </div>
    </fieldset>
  )
}
