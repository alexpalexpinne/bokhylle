import { useEffect, useState } from 'react'
import { claimShelf, fetchBooks, type BookSummary } from '../../api/library'
import { setBookShelf } from '../../api/users'
import { useAuth } from '../../auth/useAuth'
import { FirstBook } from '../../components/FirstBook'
import { Button, ButtonLink } from '../../components/ui/Button'
import { EmptyState } from '../../components/ui/EmptyState'
import { LoadingState } from '../../components/ui/LoadingState'
import { Modal } from '../../components/ui/Modal'
import { RetryNotice } from '../../components/ui/RetryNotice'
import { useMutation } from '../../lib/useMutation'
import { invalidateHomeRecommendations } from '../../lib/homeSnapshot'
import { ChildStartingBooks } from '../settings/ChildStartingBooks'

type OnAdded = (message: string) => void

function AssignBooks({ id, name, onAdded }: { id: number; name: string; onAdded: OnAdded }) {
  const [open, setOpen] = useState(false)
  const [selected, setSelected] = useState<BookSummary[]>([])
  const [busy, setBusy] = useState(false)
  const [added, setAdded] = useState(0)
  const [failed, setFailed] = useState(false)

  function close(count: number) {
    setOpen(false)
    setSelected([])
    setFailed(false)
    if (count) {
      invalidateHomeRecommendations()
      onAdded(`Added ${count} ${count === 1 ? 'book' : 'books'} to ${name}'s shelf.`)
    }
  }

  async function assign() {
    setBusy(true)
    setFailed(false)
    const remaining = []
    for (const book of selected) {
      try {
        await setBookShelf(id, book.id, true)
      } catch {
        remaining.push(book)
      }
    }
    const count = added + selected.length - remaining.length
    setBusy(false)
    if (remaining.length) {
      setFailed(true)
      setAdded(count)
      setSelected(remaining)
    } else close(count)
  }

  return <>
    <Button variant="primary" className="max-w-full break-words" onClick={() => setOpen(true)}>Choose books for {name}</Button>
    {open && <Modal title={`Choose books for ${name}`} onClose={() => { if (!busy) close(added) }}
      footer={<>
        <Button variant="ghost" disabled={busy} onClick={() => close(added)}>{added ? 'Done' : 'Cancel'}</Button>
        <Button variant="primary" disabled={busy || !selected.length} onClick={() => void assign()}>{busy ? 'Adding…' : 'Add to shelf'}</Button>
      </>}>
      {failed && <p role="alert" className="mb-4 text-sm text-danger">{added} added. We couldn’t add the remaining books. They’re still selected for retry.</p>}
      <ChildStartingBooks selected={selected} onChange={setSelected} disabled={busy} />
    </Modal>}
  </>
}

export function EmptyLibrary({ mine, member, memberName, onAdded, browse }: {
  mine: boolean
  member: number | null
  memberName: string | null
  onAdded: OnAdded
  browse: () => void
}) {
  const { user, demo } = useAuth()
  const isChild = user?.profileType === 'child'
  const [count, setCount] = useState<number | null>(null)
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const claim = useMutation()
  useEffect(() => {
    if (!mine || isChild) return
    let active = true
    fetchBooks('recent', 1, 1, { mine: false })
      .then((page) => { if (active) setCount(page.total) })
      .catch(() => { if (active) setFailed(true) })
    return () => { active = false }
  }, [mine, isChild, attempt])

  if (isChild) return <EmptyState title="Your shelf is empty" message="Ask an adult to add a book to your shelf."
    action={user?.canRequest && <ButtonLink variant="primary" to="/requests">Request a book</ButtonLink>} />
  if (member && memberName) return <EmptyState title={`${memberName}'s shelf is empty`}
    message="Choose books from the household library to make them available on this shelf."
    action={<AssignBooks id={member} name={memberName} onAdded={onAdded} />} />
  if (mine && failed) return <RetryNotice message="We couldn’t check the library." onRetry={() => { setFailed(false); setAttempt((value) => value + 1) }} />
  if (mine && count === null) return <LoadingState label="Checking your household library…" />
  if (mine && count) return <EmptyState title="Your shelf is empty" message="Choose from the books already at home."
    action={<div className="flex flex-wrap items-center justify-center gap-3">
      <Button variant="primary" onClick={browse}>Browse household library</Button>
      {!demo && <Button disabled={!!claim.busyKey}
        onClick={() => void claim.run('claim', claimShelf, 'Could not add the household books', ({ claimed }) => {
          onAdded(claimed ? `Added ${claimed} ${claimed === 1 ? 'book' : 'books'} to your shelf.` : 'No new books were added to your shelf.')
        })}>
        {claim.busyKey ? 'Adding…' : `Add all ${count} ${count === 1 ? 'book' : 'books'} to my shelf`}
      </Button>}
      {claim.error && <p role="alert" className="w-full text-sm text-danger">{claim.error}</p>}
    </div>} />
  if (user?.role === 'admin' && !demo) return <FirstBook />
  return <EmptyState title="The household library is empty" message="Ask an administrator to add a book to the library."
    action={user?.canRequest ? <ButtonLink to="/requests">Request a book</ButtonLink> :
      user?.canAcquire ? <ButtonLink to="/discover">Discover books</ButtonLink> : undefined} />
}
