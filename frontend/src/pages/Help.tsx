import { lazy, Suspense, useState } from 'react'
import { Link } from 'react-router-dom'
import { useAuth } from '../auth/useAuth'
import { PageHeader } from '../components/ui/PageHeader'
import { LoadingState } from '../components/ui/LoadingState'

const HouseholdBookcase = lazy(() => import('../components/HouseholdBookcase').then((module) => ({ default: module.HouseholdBookcase })))

export function Help() {
  const { user } = useAuth()
  const child = user?.profileType === 'child'
  const [sharingGuideOpen, setSharingGuideOpen] = useState(false)

  const topics = child
    ? [
        { title: 'Find your books', body: 'Your Library shows books an administrator has approved for you. Approved requests are sent to your reader when a copy is ready.', to: '/library', action: 'Open my library' },
        { title: 'Read a book', body: 'Open an assigned EPUB, PDF, or CBZ and choose Read in Bokhylle. Your place is saved to your profile so you can continue on another browser.', to: '/library', action: 'Open my library' },
        ...(user?.canRequest ? [{ title: 'Ask for another book', body: user.canDiscover ? 'Explore Discover or search Requests by title, author or ISBN, then tap Ask an adult. An administrator must approve a book before it appears on your shelf.' : 'Heard about a book? Search Requests by title, author or ISBN, then tap Ask an adult. An administrator must approve it before it appears on your shelf.', to: user.canDiscover ? '/discover' : '/requests', action: user.canDiscover ? 'Explore books' : 'Search and ask' }] : user?.canDiscover ? [{ title: 'Explore books', body: 'Explore Discover and suggestions. If you find a book you want, ask an adult to add it to your shelf.', to: '/discover', action: 'Explore books' }] : []),
        { title: 'Make it yours', body: 'Open My settings from the account menu to choose Paper or Ink, change EPUB text size, and set a profile picture.', to: '/profile', action: 'Open my settings' },
      ]
    : [
        { title: 'Find and get a book', body: user?.canAcquire === false ? 'Search Discover by title, author, or ISBN. Existing shared books can go straight to your shelf. For a new book, ask an administrator to approve adding it.' : 'Search Discover by title, author, or ISBN. Open a result to check availability and add it to your shelf. You can keep it in the library or send it to a configured reader.', to: '/discover', action: 'Open Discover' },
        { title: 'Read what you own', body: 'Only you can browse your personal shelf. The household view contains books available to adult readers, including books that are not yet on your shelf.', to: '/library', action: 'Open Library' },
        { title: 'Choose book sharing', body: 'Choose a default for new books in Reading preferences. A lock means Private; a household icon means Shared. On a book you acquired, select that icon to change sharing. Your shelf’s More menu changes several owned books. Borrowing a shared book gives no sharing controls; independent owners keep their access.', to: '/profile/preferences', action: 'Choose your default' },
        { title: 'Remove a book', body: user?.role === 'admin' ? 'Open a book and toggle On my shelf to remove it from your own shelf, or use More → Delete book to remove it and its files from the shared library for everyone. On mobile, the shelf control is a book with a check mark.' : 'Open a book and toggle On my shelf to remove it from your shelf. On mobile, use the book icon with a check mark. Your independently acquired ownership stays unchanged. Shared books borrowed from someone else still depend on that owner’s sharing.', to: '/library', action: 'Open Library' },
        { title: 'Read or send a book', body: 'Open an EPUB, PDF, or CBZ and choose Read in Bokhylle or Send to my reader. To save the file to your device, choose More → Download. On mobile, More is the three-dot icon. Add an email destination or reader app token in Profile.', to: '/profile/readers', action: 'Set up a reader' },
        { title: 'Choose your preferences', body: 'Set your preferred languages and format in Profile. These choices guide discovery and new acquisitions.', to: '/profile/preferences', action: 'Open preferences' },
        ...(user?.role === 'admin' || user?.canAcquire !== false ? [{ title: 'Download selection', body: 'In Reading preferences, choose Let Bokhylle choose or Show available versions. Review the proposed version on the book and use Change version for alternatives. Possible matches need review before Get. More → Find another version keeps existing files and reading progress. An active shared download keeps its original choice.', to: '/profile/preferences', action: 'Set download preferences' }] : []),
      ]

  return (
    <section>
      <PageHeader eyebrow="Help" title="Using Bokhylle" description="A short guide to the everyday tasks in your library." />
      {!child && <details className="mt-8 border-y border-line" onToggle={(event) => setSharingGuideOpen(event.currentTarget.open)}>
        <summary className="flex min-h-12 cursor-pointer items-center gap-3 py-3 text-sm font-medium text-accent"><span aria-hidden>{sharingGuideOpen ? '−' : '+'}</span>Explore household sharing and personal shelves</summary>
        {sharingGuideOpen && <div className="pb-6 pt-3">
          <h2 className="sr-only">Household sharing</h2>
          <Suspense fallback={<LoadingState label="Opening sharing guide…" className="min-h-80" />}><HouseholdBookcase /></Suspense>
        </div>}
      </details>}
      <div className="mt-10 grid gap-x-12 gap-y-10 md:grid-cols-2">
        {topics.map((topic) => (
          <article key={topic.title} className="border-t border-line pt-5">
            <h2 className="font-display text-title text-ink">{topic.title}</h2>
            <p className="mt-3 max-w-prose text-sm leading-relaxed text-ink-muted">{topic.body}</p>
            <Link to={topic.to} className="mt-4 inline-flex min-h-11 items-center text-sm font-medium text-accent hover:text-accent-strong">
              {topic.action} →
            </Link>
          </article>
        ))}
      </div>
      {user?.role === 'admin' && (
        <p className="mt-8 text-sm text-ink-muted">
          Managing the household? Configure optional connections in <Link to="/settings" className="text-accent hover:text-accent-strong">Administration</Link>.
        </p>
      )}
      <section aria-labelledby="source-license-heading" className="mt-10 border-t border-line pt-6">
        <h2 id="source-license-heading" className="font-display text-lg text-ink">Source and license</h2>
        <p className="mt-2 text-sm leading-relaxed text-ink-muted">
          © 2026 Bokhylle contributors. Bokhylle is free software under the GNU Affero General Public License v3.0 only. You may share and modify it under that license. It comes without warranty.
        </p>
        <div className="mt-3 flex flex-wrap gap-x-5 gap-y-2 text-sm">
          <a href="https://github.com/alexpalexpinne/bokhylle" className="font-medium text-accent hover:text-accent-strong">Get source code →</a>
          <a href="https://github.com/alexpalexpinne/bokhylle/blob/main/LICENSE" className="font-medium text-accent hover:text-accent-strong">Read the license →</a>
        </div>
      </section>
    </section>
  )
}
