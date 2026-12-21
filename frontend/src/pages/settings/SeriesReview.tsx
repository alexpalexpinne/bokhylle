import { useEffect, useRef, useState } from 'react'
import { ApiError } from '../../api/client'
import { previewSeries, repairSeries, type SeriesRepair } from '../../api/settings'
import { Button } from '../../components/ui/Button'
import { Modal } from '../../components/ui/Modal'
import { withHomeInvalidation } from '../../lib/homeSnapshot'

function describe({ name, number }: SeriesRepair['before']) {
  if (!name && !number) return 'No series'
  return [name ?? 'Unknown series', number && `Book ${number}`].filter(Boolean).join(' · ')
}

type Preview = Awaited<ReturnType<typeof previewSeries>>
const initial: Preview = { changes: [], checked: 0, unreadable: 0, nextAfter: 0 }

export function SeriesReview() {
  const run = useRef(0)
  const [open, setOpen] = useState(false)
  const [preview, setPreview] = useState(initial)
  const [busy, setBusy] = useState<'checking' | 'applying' | null>(null)
  const [selected, setSelected] = useState<number[]>([])
  const [error, setError] = useState<string | null>(null)
  const [applied, setApplied] = useState(0)

  function cancel() { run.current++ }
  useEffect(() => cancel, [])

  async function check(previous = initial) {
    const id = ++run.current
    setOpen(true)
    setBusy('checking')
    setSelected([])
    setError(null)
    if (previous === initial) setApplied(0)
    let page = { ...previous, changes: [] as SeriesRepair[] }
    setPreview(page)
    try {
      // Stop at the first batch with decisions. Closing the dialog also
      // stops the scan before another group of EPUBs is read.
      while (page.nextAfter != null && !page.changes.length) {
        const next = await previewSeries(page.nextAfter)
        if (id !== run.current) return
        page = { ...next, checked: page.checked + next.checked, unreadable: page.unreadable + next.unreadable }
        setPreview(page)
      }
    } catch (caught) {
      if (id === run.current) setError(caught instanceof ApiError ? caught.message : 'Could not check the series. Please try again.')
    } finally {
      if (id === run.current) setBusy(null)
    }
  }

  async function apply() {
    const id = ++run.current
    setBusy('applying')
    setError(null)
    for (const change of preview.changes.filter((item) => selected.includes(item.bookId))) {
      try {
        await withHomeInvalidation(repairSeries(change))
        if (id !== run.current) return
        setApplied((count) => count + 1)
        setPreview((current) => ({ ...current, changes: current.changes.filter((item) => item !== change) }))
        setSelected((ids) => ids.filter((book) => book !== change.bookId))
      } catch (caught) {
        if (id !== run.current) return
        setError(caught instanceof ApiError ? caught.message : 'Could not apply this correction. Preview the series again.')
        break
      }
    }
    setBusy(null)
  }

  function close() {
    if (busy === 'applying') return
    cancel()
    setOpen(false)
  }

  const { checked, unreadable, changes, nextAfter } = preview
  const applying = busy === 'applying'
  const all = selected.length === changes.length
  return <section className="mt-3 border-t border-line pt-4">
    <h3 className="text-sm font-medium text-ink">EPUB series</h3>
    <p className="mt-1 max-w-lg text-sm text-ink-muted">
      Check whether reading lists were filed as series. Only series taken from unchanged EPUBs are checked. Manual edits stay in place.
    </p>
    <Button variant="secondary" size="sm" className="mt-3" onClick={() => void check()}>Preview series corrections</Button>
    {open && <Modal title="Review EPUB series" onClose={close}
      description="Choose which corrections to apply. This updates the library catalogue and leaves your EPUBs unchanged."
      footer={<>
        <Button variant="ghost" disabled={applying} onClick={close}>{busy === 'checking' ? 'Stop checking' : 'Done'}</Button>
        {error ? <Button disabled={!!busy} onClick={() => void check()}>Preview again</Button>
          : selected.length ? <Button variant="primary" disabled={!!busy} onClick={() => void apply()}>
            {applying ? 'Applying…' : `Apply ${selected.length} ${selected.length === 1 ? 'correction' : 'corrections'}`}
          </Button>
          : nextAfter != null && !busy && <Button onClick={() => void check(preview)}>{changes.length ? 'Skip and continue' : 'Check more books'}</Button>}
      </>}>
      <div role="status" className="text-sm text-ink-soft">
        <p>{busy === 'checking' ? 'Checking EPUBs… ' : ''}{checked} checked · {applied} applied</p>
        {unreadable > 0 && <p className="mt-2">{unreadable} could not be verified. Scan the library to check for missing or changed files.</p>}
        {!busy && !error && !changes.length && nextAfter === null && <p className="mt-3">{applied ? 'Review complete.' : 'No series corrections found.'}</p>}
      </div>
      {error && <p role="alert" className="mt-3 text-sm text-danger">{error}</p>}
      {changes.length > 0 && <fieldset disabled={!!busy || !!error} className="mt-3 min-w-0">
        <legend className="sr-only">Corrections</legend>
        <Button size="sm" variant="ghost" onClick={() => setSelected(all ? [] : changes.map((item) => item.bookId))}>
          {all ? 'Clear selection' : 'Select all shown'}
        </Button>
        {changes.map((change) => (
          <label key={change.bookId} className="flex cursor-pointer items-start gap-3 border-t border-line py-4 text-sm">
            <input type="checkbox" className="mt-0.5 size-5 shrink-0 accent-accent" checked={selected.includes(change.bookId)}
              onChange={({ target }) => setSelected(target.checked ? [...selected, change.bookId] : selected.filter((book) => book !== change.bookId))} />
            <span className="min-w-0 break-words">
              <strong className="block font-medium text-ink">{change.title}</strong>
              <span className="mt-1 block text-ink-muted">Current · {describe(change.before)}</span>
              <span className="mt-1 block text-accent">Proposed · {describe(change.after)}</span>
            </span>
          </label>
        ))}
      </fieldset>}
    </Modal>}
  </section>
}
