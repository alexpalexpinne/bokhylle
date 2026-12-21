import { useEffect, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { deleteBookAdmin, deleteBookFileAdmin } from '../../api/library'
import { resolveLibraryFile, type FileIssue, type FileDecision } from '../../api/settings'
import { ApiError } from '../../api/client'
import { Button } from '../../components/ui/Button'
import { Modal } from '../../components/ui/Modal'
import { invalidateHomeRecommendations } from '../../lib/homeSnapshot'

type Choice = { issue: FileIssue; action: FileDecision | 'delete' }

export function FileReview({ issues, refresh }: { issues: FileIssue[]; refresh: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null)
  const [choice, setChoice] = useState<Choice | null>(null)
  const [result, setResult] = useState<{ message: string; bookId?: number } | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    if (window.location.hash === '#file-issues') heading.current?.scrollIntoView({ block: 'center' })
  }, [])

  function choose(next: Choice | null) {
    if (busy) return
    setChoice(next)
    setError(null)
    setResult(null)
  }

  async function confirm({ issue, action }: Choice) {
    setBusy(true)
    setError(null)
    try {
      if (action === 'delete') {
        if (issue.deleteScope === 'book') await deleteBookAdmin(issue.bookId)
        else await deleteBookFileAdmin(issue.bookId, issue.fileId)
        setResult({ message: issue.deleteScope === 'book' ? 'Book and files deleted.' : 'File deleted.' })
      } else {
        if (!issue.replacementSha256) return
        const bookId = await resolveLibraryFile(issue.fileId, issue.replacementSha256, action)
        setResult({ bookId, message: action === 'revision' ? 'Revision accepted.' : 'Added to your private shelf.' })
      }
      invalidateHomeRecommendations()
      setChoice(null)
      refresh()
      heading.current?.focus()
    } catch (caught) {
      setError(caught instanceof ApiError ? caught.message : 'Could not complete this change. Check library health and try again.')
    } finally {
      setBusy(false)
    }
  }

  // A partial book deletion can include many paths. One retry covers them all.
  const visible = issues.filter((issue, index) => issue.deleteScope !== 'book' ||
    issues.findIndex((other) => other.deleteScope === 'book' && other.bookId === issue.bookId) === index)
  if (!visible.length && !result) return null
  return <section className="mt-5 border-y border-line py-4" id="file-issues">
    <h3 ref={heading} tabIndex={-1} className="font-display text-xl text-ink">File review</h3>
    {result && <p className="mt-2 text-sm text-ink-soft" role="status">{result.message} {result.bookId &&
      <Link className="text-accent underline" to={`/library/${result.bookId}`}>View book</Link>}</p>}
    {issues.length === 100 && <p className="text-sm text-ink-muted">Showing the first 100 files. More may appear as you resolve them.</p>}
    <ul className="divide-y divide-line">
      {visible.map((issue) => <li key={issue.fileId} className="space-y-2 py-4 text-sm">
        <p className="break-words font-medium">{issue.title}</p>
        <p className="break-all font-mono text-xs text-ink-muted">{issue.path}</p>
        {issue.deleteScope ? <>
          <p className="text-ink-soft">Deletion is incomplete. Check the library folder and its permissions before retrying.</p>
          <Button size="sm" variant="danger" onClick={() => choose({ issue, action: 'delete' })}>Retry {issue.deleteScope} deletion</Button>
        </> : <>
          <p className="break-words text-ink-soft">
            {issue.replacementTitle ? `The file now contains “${issue.replacementTitle}”.` : 'The changed file could not be read.'}
            {' '}Reading and sending are paused. Restore the original and scan again{issue.replacementTitle ? ', or decide how to index the replacement.' : '.'}
          </p>
          {issue.replacementTitle && issue.replacementSha256 && <div className="flex flex-wrap gap-2">
            <Button size="sm" onClick={() => choose({ issue, action: 'revision' })}>Review as a revision</Button>
            <Button size="sm" variant="ghost" onClick={() => choose({ issue, action: 'separate' })}>Index separately</Button>
          </div>}
        </>}
      </li>)}
    </ul>
    {choice && <Modal title={choice.action === 'delete' ? 'Retry deletion?' : choice.action === 'revision' ? 'Accept a revision?' : 'Create a separate book?'}
      onClose={() => choose(null)} footer={<>
        <Button variant="ghost" disabled={busy} onClick={() => choose(null)}>Cancel</Button>
        <Button variant={choice.action === 'delete' ? 'danger' : 'primary'} disabled={busy} onClick={() => void confirm(choice)}>
          {busy ? 'Working…' : choice.action === 'delete' ? 'Retry deletion' : choice.action === 'revision' ? 'Accept revision' : 'Create private book'}
        </Button>
      </>}>
      <p className="break-words font-medium">{choice.issue.title}</p>
      <p className="mt-2 break-all text-xs text-ink-muted">{choice.issue.path}</p>
      <p className="mt-4 text-sm leading-relaxed text-ink-soft">
        {choice.action === 'delete' ? choice.issue.deleteScope === 'book'
          ? 'Permanently delete this book and all its remaining files for everyone in the household?'
          : 'Permanently delete this file for everyone in the household?'
          : choice.action === 'revision'
            ? `Only accept if “${choice.issue.replacementTitle}” is the same book. Everyone with access, including children, can read the new file. Old reading positions won’t carry over.`
            : `“${choice.issue.replacementTitle}” will become a private book on your shelf. The original book keeps its shelf assignments and other files. This file will be detached from it.`}
      </p>
      {error && <p role="alert" className="mt-3 text-sm text-danger">{error}</p>}
    </Modal>}
  </section>
}
