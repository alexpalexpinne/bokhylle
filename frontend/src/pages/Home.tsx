import { useEffect, useState } from 'react'
import { Link, useLocation, useNavigate } from 'react-router-dom'
import { ArrowRight } from 'lucide-react'
import { FirstBook } from '../components/FirstBook'
import { EmptyState } from '../components/ui/EmptyState'
import { fetchOnboarding } from '../api/profile'
import { ApiError } from '../api/client'
import {
  type ContinueReadingItem,
  type HomeRail,
  coverUrl,
  setSubjectHidden,
} from '../api/library'
import { RecommendationBook } from '../components/RecommendationBook'
import { RecommendationFeedbackNotice, type RecommendationNotice } from '../components/RecommendationFeedbackNotice'
import { ActionNotice } from '../components/ui/ActionNotice'
import { RetryNotice } from '../components/ui/RetryNotice'
import { BookCard } from '../components/BookCard'
import { discoverCoverUrl, localDiscoveryBookId } from '../api/discover'
import { AuthorAvatar } from '../components/AuthorAvatar'
import { Spotlight, SpotlightSkeleton } from '../components/Spotlight'
import { ShelfBook, ShelfBookSkeleton, ShelfRail } from '../components/ShelfRail'
import { MetaLine } from '../components/ui/MetaLine'
import { SectionMark } from '../components/ui/SectionMark'
import { BookCover } from '../components/BookCover'
import { BookRail } from '../components/BookRail'
import { ButtonLink } from '../components/ui/Button'
import { useAuth } from '../auth/useAuth'
import { useReadingShelves } from './useReadingShelves'
import { type HomeSection, useHomeSnapshot } from './useHomeSnapshot'

function resumeUrl(item: ContinueReadingItem) {
  const file = item.resumeFileId ?? item.browserFileId
  return file ? `/read/${item.book.id}/${file}` : `/library/${item.book.id}`
}

function ReadingStatus({ item }: { item: ContinueReadingItem }) {
  const useBrowser = item.browserFileId != null && item.browserPercentage != null &&
    (item.source !== 'koreader' || item.resumeFileId == null)
  const reader = useBrowser ? 'Bokhylle' : 'KOReader'
  const percentage = Math.min(1, Math.max(0, useBrowser ? item.browserPercentage! : item.percentage))
  const rounded = Math.round(percentage * 100)
  const differentPosition = item.browserPercentage != null && item.source === 'koreader' &&
    Math.round(item.percentage * 100) !== Math.round(item.browserPercentage * 100)

  return (
    <span className="block">
      <span className="flex flex-wrap items-baseline justify-between gap-1 text-xs tabular-nums">
        <span>{reader}</span>
        <span className="ml-auto">{rounded}%</span>
      </span>
      <span className="mt-1.5 block h-1 overflow-hidden bg-line" role="progressbar"
        aria-label={`${reader} reading progress`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={rounded}>
        <span className="block h-full bg-accent" style={{ width: `${percentage * 100}%` }} />
      </span>
      {differentPosition && <span className="mt-1 block text-xs tabular-nums text-ink-muted">
        {useBrowser ? `KOReader · ${Math.round(item.percentage * 100)}%` : `Bokhylle · ${Math.round(item.browserPercentage! * 100)}%`}
      </span>}
      {!item.resumeFileId && !item.browserFileId && (
        <span className="mt-1 block text-xs text-ink-muted">No matching browser position. Open details to choose a file.</span>
      )}
    </span>
  )
}

function CurrentBook({ item }: { item: ContinueReadingItem }) {
  return (
    <section aria-labelledby="current-book" className="@container/current border-b border-line pb-4 sm:pb-5">
      <Link to={resumeUrl(item)} className="group grid grid-cols-[52px_minmax(0,1fr)_auto] items-center gap-x-[16px] gap-y-2 @max-[11rem]/current:grid-cols-1 @min-[36rem]/current:grid-cols-[4rem_minmax(0,1fr)_minmax(10rem,22%)_auto] @min-[36rem]/current:gap-x-6">
        <BookCover src={coverUrl(item.book.id)} sizes="72px" loading="eager" className="row-span-2 aspect-[2/3] w-full self-start rounded-[2px] shadow-sm @max-[11rem]/current:hidden @min-[36rem]/current:row-span-1" />
        <div className="min-w-0">
          <h2 id="current-book" className="text-[0.6875rem] font-medium uppercase tracking-[0.16em] text-accent">Continue reading</h2>
          <p className="mt-1 line-clamp-2 break-words font-display text-xl leading-tight text-ink group-hover:text-accent @min-[36rem]/current:text-2xl">{item.book.title}</p>
          <p className="truncate text-xs text-ink-muted sm:text-sm">{item.book.authors.join(', ')}</p>
        </div>
        <span className="col-start-2 text-ink-soft @max-[11rem]/current:col-start-1 @min-[36rem]/current:col-start-3"><ReadingStatus item={item} /></span>
        <ArrowRight className="col-start-3 row-start-1 row-end-3 text-accent @max-[14rem]/current:hidden @min-[36rem]/current:col-start-4 @min-[36rem]/current:row-end-2" size={20} aria-hidden />
      </Link>
    </section>
  )
}

export function Home() {
  const { user } = useAuth()
  const location = useLocation()
  const fromOnboarding = (location.state as { fromOnboarding?: boolean } | null)?.fromOnboarding === true
  const preferredLanguages = user?.preferredLanguages?.length
    ? user.preferredLanguages
    : user?.preferredLanguage
      ? [user.preferredLanguage]
      : user?.defaultLanguage
        ? [user.defaultLanguage]
        : []
  const cacheKey = JSON.stringify([user?.id, user?.username, user?.role, user?.profileType,
    user?.canDiscover, user?.canRequest, preferredLanguages])
  return <HomePage key={`${cacheKey}|${fromOnboarding}`} cacheKey={cacheKey}
    fromOnboarding={fromOnboarding} preferredLanguages={preferredLanguages} />
}

function HomePage({ cacheKey, fromOnboarding, preferredLanguages }: {
  cacheKey: string
  fromOnboarding: boolean
  preferredLanguages: string[]
}) {
  const { user } = useAuth()
  const location = useLocation()
  const navigate = useNavigate()
  const isChild = user?.profileType === 'child'
  const [suggestionNotice, setSuggestionNotice] = useState<RecommendationNotice | null>(null)
  const [hiddenNotice, setHiddenNotice] = useState<{ subject: string; title: string } | null>(null)
  const progress = useReadingShelves()
  const { view, setView, pending, refreshPending, error, setError, store, visible, retry } =
    useHomeSnapshot({ cacheKey, isChild, canDiscover: !!user?.canDiscover })

  // New members land in the setup wizard once, which is always skippable.
  useEffect(() => {
    let cancelled = false
    fetchOnboarding()
      .then((data) => {
        if (!cancelled && !data.onboarded) {
          navigate('/welcome')
        }
      })
      .catch((caught: unknown) => console.warn('home.onboarding_gate_failed', caught))
    return () => {
      cancelled = true
    }
  }, [navigate])

  async function hideRail(rail: HomeRail) {
    if (!rail.subject) {
      return
    }
    try {
      await setSubjectHidden(rail.subject, true)
      const current = view
      setView(
        store({ ...current, rails: current.rails.filter((item) => item.key !== rail.key) }),
      )
      setHiddenNotice({ subject: rail.subject, title: rail.title })
      setSuggestionNotice(null)
    } catch (caught) {
      setError(caught instanceof ApiError ? caught.message : 'Could not hide the category')
    }
  }

  async function undoHide() {
    if (!hiddenNotice) {
      return
    }
    await setSubjectHidden(hiddenNotice.subject, false)
    setHiddenNotice((current) => current?.subject === hiddenNotice.subject ? null : current)
  }

  const updates = view.updates
  // Spotlight features one book at a time. Its candidates still belong on
  // their shelves, especially when a small shelf fits entirely in Spotlight.
  const recent = view.recent
  // The endpoint merges browser and KOReader activity; never manufacture progress.
  const continueReading = progress.reading.filter((item) => Number.isFinite(item.percentage) && item.percentage > 0 && item.percentage < 0.995)
  const currentBook = continueReading[0]
  const spotlight = view.spotlight.filter((item) => !currentBook || item.bookId !== currentBook.book.id)
  const recommendations = view.recommendations.filter((item) => !currentBook || item.bookId !== currentBook.book.id)
  const highlights = view.highlights
  const authors = view.authors
  const shelves = view.shelves
  const rails = view.rails
  const householdBooks = view.householdBooks
  // A shelf can be empty while the household, follows, or the wizard's
  // taste signals still have something useful to show.
  const hasContent =
    progress.series.length > 0 ||
    recent.length > 0 ||
    continueReading.length > 0 ||
    highlights.length > 0 ||
    spotlight.length > 0 ||
    recommendations.length > 0 ||
    rails.length > 0 ||
    shelves.length > 0 ||
    authors.length > 0 ||
    (updates?.discoveries.length ?? 0) > 0
  const loading = progress.pending || Object.values(pending).some(Boolean) || (!hasContent && refreshPending)

  const hiddenSubjectNotice = hiddenNotice && (
    <ActionNotice key={hiddenNotice.subject} message={`Hidden “${hiddenNotice.title}” for you.`} onUndo={undoHide} onDismiss={() => setHiddenNotice((current) => current?.subject === hiddenNotice.subject ? null : current)} />
  )

  const feedback = (notice: RecommendationNotice) => {
    setHiddenNotice(null)
    setSuggestionNotice(notice)
    if (notice.action !== 'like') setView((current) => ({ ...current, recommendations: current.recommendations.filter((item) => item.recommendationKey !== notice.key), spotlight: current.spotlight.filter((item) => item.recommendationKey !== notice.key) }))
  }
  const feedbackNotice = suggestionNotice && <RecommendationFeedbackNotice notice={suggestionNotice} onDismiss={() => setSuggestionNotice((current) => current?.undoToken === suggestionNotice.undoToken ? null : current)} />

  if (!hasContent && !loading) {
    if (progress.error) return <RetryNotice message={progress.error} onRetry={progress.retry} />
    if (!isChild && !view.loadedSections.includes('householdBooks')) {
      return <RetryNotice message="We couldn’t check the library." onRetry={retry} />
    }
    const householdHasBooks = !isChild && householdBooks > 0
    if (!isChild && !householdHasBooks && user?.role === 'admin') {
      return <><h1 className="sr-only">Your library</h1><FirstBook /></>
    }
    return (
      <>
        <h1 className="sr-only">Your library</h1>
        <EmptyState
          className="mt-10"
          title={
            isChild
              ? 'Your shelf is empty'
              : householdHasBooks
                ? 'Your shelf is empty'
                : 'Your library is empty'
          }
          message={
            isChild
              ? user?.canRequest
                ? 'Ask an adult to add books to your shelf, or search for a book and ask for it. Books appear here after approval.'
                : 'Ask an adult to add some books to your shelf.'
              : householdHasBooks
                ? `The household library has ${householdBooks} ${
                    householdBooks === 1 ? 'book' : 'books'
                  }. Choose books for your shelf, or choose reading interests for personal suggestions.`
                : user?.canAcquire ? 'Discover books or ask an administrator to add files to the household library.' : 'Ask an administrator to add a book to the library.'
          }
          action={
            isChild ? user?.canDiscover ? (
              <ButtonLink to="/discover" variant="primary" size="md">
                Discover books
                <ArrowRight size={16} />
              </ButtonLink>
            ) : user?.canRequest ? (
              <ButtonLink to="/requests" variant="primary" size="md">Search and ask<ArrowRight size={16} /></ButtonLink>
            ) : undefined : householdHasBooks ? (
              <div className="flex flex-wrap items-center justify-center gap-3">
                <ButtonLink to="/library?scope=household" variant="primary" size="md">
                  Browse household library
                </ButtonLink>
                <ButtonLink to="/welcome" variant="secondary" size="md">
                  Choose reading interests
                </ButtonLink>
              </div>
            ) : user?.canRequest ? <ButtonLink to="/requests" variant="primary">Request a book</ButtonLink>
              : user?.canAcquire ? <ButtonLink to="/discover" variant="primary">Discover books<ArrowRight size={16} /></ButtonLink>
                : undefined
          }
        />
        {error && <RetryNotice className="mt-4" message={error} onRetry={retry} busy={loading} />}
        {hiddenSubjectNotice}
        {feedbackNotice}
      </>
    )
  }


  return (
    <div className="space-y-10 sm:space-y-12">
      <h1 className="sr-only">Your library</h1>
      {error && <RetryNotice message={error} onRetry={retry} busy={loading} />}

      {progress.error && <RetryNotice message={progress.error} onRetry={progress.retry} />}
      {currentBook && <CurrentBook item={currentBook} />}
      {visible('spotlight') && spotlight.length > 0 ? (
        <Spotlight items={spotlight} preferredLanguages={preferredLanguages} />
      ) : pending.spotlight || (!hasContent && refreshPending) ? <SpotlightSkeleton /> : null}

      {visible('spotlight') && recommendations.length > 0 && (
        <section className="home-shelf-section">
          <div className="home-shelf-heading">
            <SectionMark
              rule={false}
              title="Picked for you"
              action={<Link to="/recommendations" className="text-xs font-medium text-accent hover:text-accent-strong">Explore more</Link>}
            />
          </div>
          <ShelfRail label="Picked for you books">
            {recommendations.map((item) => (
              <RecommendationBook key={item.recommendationKey ?? item.bookId ?? `${item.provider}-${item.providerKey}`} item={item} onFeedback={feedback} />
            ))}
          </ShelfRail>
        </section>
      )}

      {pending.updates && <HomeSectionSkeleton section="updates" />}
      {visible('updates') && updates && updates.discoveries.length > 0 && (
        <section className="home-shelf-section">
          <div className="home-shelf-heading">
            <SectionMark
              rule={false}
              title="From authors you follow"
              action={
                <Link
                  to="/library?mode=authors&following=1"
                  className="text-xs font-medium text-accent transition-colors hover:text-accent-strong"
                >
                  See all
                </Link>
              }
            />
          </div>
          <ShelfRail label="Books from authors you follow">
            {updates.discoveries.map((item) => {
              const bookId = localDiscoveryBookId(item.provider, item.providerKey)
              return (
                <Link
                  key={`${item.provider}-${item.providerKey}`}
                  to={bookId ? `/library/${bookId}` : `/discover?provider=${encodeURIComponent(item.provider)}&providerKey=${encodeURIComponent(item.providerKey)}`}
                  state={bookId ? undefined : { backgroundLocation: location }}
                  className="shelf-book group block"
                >
                  <ShelfBook
                    title={item.title}
                    authors={item.authors}
                    cover={bookId ? coverUrl(bookId) : item.coverId ? discoverCoverUrl(item.coverId, item.title, item.provider) : null}
                    context={item.year ? String(item.year) : undefined}
                  />
                </Link>
              )
            })}
          </ShelfRail>
        </section>
      )}

      {continueReading.length > 1 && (
        <section className="home-shelf-section">
          <div className="home-shelf-heading">
            <SectionMark rule={false} title="Also in progress" />
          </div>
          <ShelfRail label="Continue reading books">
            {continueReading.slice(1).map((item) => (
              <BookCard
                key={item.book.id}
                book={item.book}
                appearance="shelf"
                to={resumeUrl(item)}
                status={<ReadingStatus item={item} />}
              />
            ))}
          </ShelfRail>
        </section>
      )}

      {progress.seriesPending && <HomeSectionSkeleton section="series" />}
      {progress.series.length > 0 && <section className="home-shelf-section">
        <div className="home-shelf-heading"><SectionMark rule={false} title="Continue a series" /></div>
        <ShelfRail label="Continue a series books">
          {progress.series.map((item) => <div className="shelf-book group" key={item.seriesId ?? item.seriesName}>
            {item.book ? <Link className="block" to={`/library/${item.book.id}`}><ShelfBook title={item.book.title} authors={item.book.authors}
              cover={item.book.hasCover ? coverUrl(item.book.id) : null}
              context={`${item.seriesName} · ${item.readable ? 'Next to read' : 'Get the next book'}`} /></Link> : <Link className="block" to={`/discover?q=${encodeURIComponent(`${item.seriesName} ${item.missingVolume}`)}&type=any`}>
              <ShelfBook title={`${item.seriesName} · Volume ${item.missingVolume}`} authors={[]} cover={null} context="Find the missing volume" />
            </Link>}
          </div>)}
        </ShelfRail>
      </section>}

      {pending.recent && <HomeSectionSkeleton section="recent" />}
      {visible('recent') && recent.length > 0 && (
        <BookRail title="Recently Added" books={recent} seeAllHref="/library" appearance="shelf" />
      )}

      {pending.highlights && <HomeSectionSkeleton section="highlights" />}
      {visible('highlights') && highlights.length > 0 && (
        <BookRail
          title="Rediscover your library"
          subtitle="A few books already on your shelves, worth another look."
          books={highlights}
          seeAllHref="/library"
          appearance="shelf"
        />
      )}

      {pending.rails && <HomeSectionSkeleton section="rails" />}
      {visible('rails') && rails.map((rail) => (
        <BookRail
          key={rail.key}
          appearance="shelf"
          title={rail.title}
          subtitle={rail.subtitle}
          books={rail.books}
          seeAllHref={
            isChild ? '/library' : rail.subject ? `/library?scope=household&subject=${encodeURIComponent(rail.subject)}` : '/library?scope=household'
          }
          onHide={rail.subject ? () => void hideRail(rail) : undefined}
        />
      ))}

      {hiddenSubjectNotice}
      {feedbackNotice}

      {pending.shelves && <HomeSectionSkeleton section="shelves" />}
      {visible('shelves') && shelves.length > 0 && (
        <section>
          <SectionMark
            rule={false}
            title="Collections"
            action={
              <Link
                to="/library"
                className="text-xs font-medium text-accent transition-colors hover:text-accent-strong"
              >
                Browse all
              </Link>
            }
          />
          <div className="mt-7 grid gap-8 sm:grid-cols-2 lg:grid-cols-4">
            {shelves.map((shelf) => (
              <Link
                key={shelf.id}
                to={`/library?collection=${shelf.id}`}
                className="group block"
              >
                <div className="relative h-24">
                  {shelf.books.slice(0, 3).map((book, index) => (
                    <BookCover
                      key={book.id}
                      src={coverUrl(book.id)}
                      className="absolute top-0 aspect-[2/3] w-16 rounded-[3px] shadow-card transition-transform duration-200 ease-smooth group-hover:-translate-y-0.5"
                      style={{ left: `${index * 20}px`, zIndex: 3 - index }}
                    />
                  ))}
                </div>
                <p className="mt-4 font-display text-lg text-ink transition-colors group-hover:text-accent">
                  {shelf.name}
                </p>
                <MetaLine
                  className="mt-1"
                  items={[`${shelf.bookCount} ${shelf.bookCount === 1 ? 'book' : 'books'}`]}
                />
              </Link>
            ))}
          </div>
        </section>
      )}

      {pending.authors && <HomeSectionSkeleton section="authors" />}
      {visible('authors') && authors.length > 0 && (
        <section>
          <SectionMark
            rule={false}
            title="Authors"
            action={
              <Link
                to="/library?mode=authors"
                className="text-xs font-medium text-accent transition-colors hover:text-accent-strong"
              >
                Browse all
              </Link>
            }
          />
          <div data-browse-rail="Authors" className="rail-scroll -mx-4 mt-7 flex gap-6 overflow-x-auto px-4 pb-2 sm:mx-0 sm:px-0">
            {authors.slice(0, 16).map((author) => (
              <Link
                key={author.id}
                to={`/authors/${author.id}`}
                state={{ authorReturnTo: `${location.pathname}${location.search}${location.hash}` }}
                className="group flex w-32 shrink-0 flex-col items-center text-center"
              >
                <AuthorAvatar
                  authorId={author.id}
                  name={author.name}
                  className="h-14 w-14 text-lg"
                />
                <span className="mt-3 line-clamp-2 text-sm font-medium text-ink transition-colors group-hover:text-accent">
                  {author.name}
                </span>
                <MetaLine
                  className="mt-1"
                  items={[`${author.bookCount} ${author.bookCount === 1 ? 'book' : 'books'}`]}
                />
              </Link>
            ))}
          </div>
        </section>
      )}
      {loading && <p role="status" className="sr-only">{fromOnboarding ? 'Preparing your library' : 'Loading your library'}</p>}
    </div>
  )
}

function HomeSectionSkeleton({ section }: { section: HomeSection | 'series' }) {
  if (section === 'authors' || section === 'shelves') {
    return (
      <section aria-hidden>
        <div className="h-7 w-44 max-w-full animate-pulse rounded bg-surface-2" />
        <div className={section === 'authors'
          ? 'rail-scroll mt-7 flex gap-6 overflow-hidden'
          : 'mt-7 grid gap-8 sm:grid-cols-2 lg:grid-cols-4'}>
          {Array.from({ length: 4 }, (_, index) => (
            <div key={index} className={section === 'authors'
              ? 'flex w-32 shrink-0 animate-pulse flex-col items-center'
              : 'animate-pulse'}>
              <div className={section === 'authors'
                ? 'h-14 w-14 rounded-full bg-surface-2'
                : 'h-24 w-28 max-w-full rounded-[3px] bg-surface-2'} />
              <div className="mt-4 h-4 w-24 max-w-full rounded bg-surface-2" />
              <div className="mt-2 h-3 w-16 rounded bg-surface-2" />
            </div>
          ))}
        </div>
      </section>
    )
  }
  return (
    <section aria-hidden className={section === 'updates' ? 'home-shelf-section' : undefined}>
      <div className="home-shelf-heading"><div className="h-7 w-44 max-w-full animate-pulse rounded bg-surface-2" /></div>
      <ShelfRail label="Loading books" loading>
        {Array.from({ length: 6 }, (_, index) => <ShelfBookSkeleton key={index} />)}
      </ShelfRail>
    </section>
  )
}
