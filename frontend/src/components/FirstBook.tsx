import { useEffect, useState } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { ArrowRight, BookOpen, FolderOpen } from 'lucide-react'
import { ApiError } from '../api/client'
import { coverUrl, fetchBook, fetchBooks, type BookDetail } from '../api/library'
import { completeOnboarding } from '../api/profile'
import { useAuth } from '../auth/useAuth'
import { useLibraryScan } from '../lib/useLibraryScan'
import { BookCover } from './BookCover'
import { Button } from './ui/Button'
import { LoadingState } from './ui/LoadingState'
import { RetryNotice } from './ui/RetryNotice'

export function FirstBook({ welcome = false, firstId }: { welcome?: boolean; firstId?: number }) {
  const { user, demo } = useAuth()
  if (user?.role !== 'admin' || user.profileType === 'child' || demo !== false) return null
  return <AdminFirstBook welcome={welcome} firstId={firstId} />
}

function AdminFirstBook({ welcome, firstId }: { welcome: boolean; firstId?: number }) {
  const navigate = useNavigate()
  const scan = useLibraryScan()
  const [help, setHelp] = useState(false)
  const [retry, setRetry] = useState(0)
  const [reading, setReading] = useState(false)
  const [openError, setOpenError] = useState<string | null>(null)
  const [lookup, setLookup] = useState<{ book?: BookDetail; total?: number; error?: string } | null>(null)
  const summary = scan.completed
  const findBook = firstId != null || summary != null

  useEffect(() => {
    if (!findBook) return
    let cancelled = false
    async function lookupBook() {
      try {
        const page = firstId ? null : await fetchBooks('recent', 1, 1, { mine: false })
        const id = firstId ?? page?.items[0]?.id
        const book = id ? await fetchBook(id) : undefined
        if (!cancelled) setLookup({ book, total: page?.total })
      } catch {
        if (!cancelled) setLookup({ error: 'We couldn’t check the library.' })
      }
    }
    void lookupBook()
    return () => { cancelled = true }
  }, [findBook, firstId, summary, retry])

  async function open(path: string) {
    setReading(true)
    setOpenError(null)
    try {
      if (welcome) await completeOnboarding()
      navigate(path, { replace: welcome })
    } catch (caught) {
      setOpenError(caught instanceof ApiError ? caught.message : 'Could not save setup. Please try again.')
    } finally {
      setReading(false)
    }
  }

  const Heading = welcome ? 'h1' : 'h2'
  const book = lookup?.book
  const file = book?.files.find((item) => ['epub', 'pdf', 'cbz'].includes(item.format))
  const checking = scan.checking || (findBook && lookup === null && !scan.scanning)
  const attention = summary && (summary.errors > 0 || summary.needsReview > 0)
  const eyebrow = 'text-[11px] font-medium uppercase tracking-[0.18em] text-accent'

  if (checking) return <LoadingState label="Checking your library…" className="py-10" heading={welcome} />
  if (lookup?.error) return <RetryNotice message={lookup.error} onRetry={() => { setLookup(null); setRetry((value) => value + 1) }} />

  return (
    <section className="mx-auto w-full max-w-xl py-3 sm:py-10" aria-live="polite">
      {book && file ? <>
        <p className={eyebrow}>{summary?.indexed && lookup?.total ? `${lookup.total} ${lookup.total === 1 ? 'book' : 'books'} ${lookup.total === summary.indexed ? 'added' : 'in the library'}` : 'Ready to read'}</p>
        <div className="mt-5 flex items-center gap-5 border-y border-line py-6 sm:gap-8">
          <BookCover src={coverUrl(book.id)} loading="eager" className="aspect-[2/3] w-[30%] max-w-36 shrink-0 rounded-[2px] shadow-md" />
          <div className="min-w-0">
            <Heading className="break-words font-display text-3xl leading-tight text-ink sm:text-4xl">{book.title}</Heading>
            {book.authors.length > 0 && <p className="mt-2 break-words text-ink-soft">{book.authors.join(', ')}</p>}
            <p className="mt-3 text-xs uppercase tracking-[0.12em] text-ink-muted">{[file.format, book.language].filter(Boolean).join(' · ')}</p>
          </div>
        </div>
        <div className="mt-6 flex flex-wrap items-center gap-2">
          <Button variant="primary" size="lg" className="w-full sm:w-auto" disabled={reading} onClick={() => void open(`/read/${book.id}/${file.id}`)}>
            <BookOpen size={17} aria-hidden />Read in Bokhylle
          </Button>
          <Button variant="ghost" className="w-full sm:w-auto" disabled={reading} onClick={() => void open('/library?scope=household')}>Browse household library</Button>
        </div>
        {openError && <p role="alert" className="mt-3 text-sm text-danger">{openError}</p>}
      </> : <>
        <p className={eyebrow}>{scan.scanning ? 'Scan in progress' : summary ? 'Scan complete' : 'Household library'}</p>
        <Heading className="mt-3 text-balance font-display text-4xl leading-tight text-ink sm:text-5xl">
          {scan.scanning ? 'Scanning your library…' : summary ? summary.filesFound ? 'No readable books yet' : 'No books found yet' : 'Bring in your first book'}
        </Heading>
        <p className="mt-3 max-w-md leading-relaxed text-ink-soft">
          {scan.scanning ? 'You can leave this page while the scan runs.' : summary
            ? 'Check the folder mapping and make sure Bokhylle can read the EPUB, PDF or CBZ files inside.'
            : 'Put an EPUB, PDF or CBZ in your library folder. You can read it here as soon as the scan finishes.'}
        </p>
        {scan.folder && <div className="mt-5 flex flex-wrap items-center gap-x-3 gap-y-1 border-y border-line py-4 text-sm">
          <FolderOpen size={18} className="text-ink-muted" aria-hidden />
          <span className="text-ink-muted">Server folder</span>
          <code className="min-w-0 break-all text-ink">{scan.folder}</code>
        </div>}
        {scan.error && <p role="alert" className="mt-4 break-words text-sm text-danger">{scan.error}</p>}
        <div className="mt-6 flex flex-wrap items-center gap-2">
          <Button variant="primary" size="lg" className="w-full sm:w-auto" disabled={scan.scanning}
            onClick={() => { setLookup(null); void scan.start() }}>
            {scan.scanning ? 'Scanning…' : summary || scan.error ? 'Scan again' : 'Scan library'}<ArrowRight size={16} aria-hidden />
          </Button>
          <Button variant="ghost" className="w-full sm:w-auto" aria-expanded={help} aria-controls="folder-help" onClick={() => setHelp(!help)}>Where do files go?</Button>
        </div>
        <p id="folder-help" hidden={!help} className="mt-3 border-l-2 border-accent pl-4 text-sm leading-relaxed text-ink-soft">
          With the default Docker Compose setup, copy the file into <code>./data/library</code> next to the Compose file.
          If you changed the volume mapping, use the host folder mapped to the server folder shown here.
        </p>
      </>}
      {attention && <p className="mt-3 text-sm text-ink-soft">Some files need attention. <Link className="text-accent underline" to="/settings/library#file-issues">Check library health</Link></p>}
    </section>
  )
}
