import { useEffect, useId, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { Bell, Check, ChevronRight, X } from 'lucide-react'
import { type Notification } from '../api/notifications'
import { coverUrl } from '../api/library'
import {
  type BookRequest,
  approveBookRequest,
  declineBookRequest,
} from '../api/requests'
import { useMutation } from '../lib/useMutation'
import { decideDemoRequest } from '../api/demo'
import { useAuth } from '../auth/useAuth'
import { decisionMessage, requestsChanged } from '../lib/requestDecision'
import { BookCover } from './BookCover'
import { Button } from './ui/Button'

function notificationDestination(item: Notification, isChild: boolean, demo: boolean): string | null {
  const request = ['request', 'approved', 'declined'].includes(item.kind)
  if ((request && !(demo && !isChild)) || (isChild && !['ready', 'sent'].includes(item.kind))) {
    if (item.requestId != null) return `/requests?request=${item.requestId}`
    const params = new URLSearchParams()
    if (item.bookId != null) params.set('book', String(item.bookId))
    if (item.acquisitionId) params.set('acquisition', item.acquisitionId)
    return params.size ? `/requests?${params}` : '/requests'
  }
  if (!isChild && !demo && item.acquisitionId && !['ready', 'sent'].includes(item.kind)) {
    const params = new URLSearchParams({ acquisition: item.acquisitionId })
    if (item.kind === 'needs_selection') params.set('choose', item.acquisitionId)
    return `/activity?${params}`
  }
  if (item.bookId != null) return `/library/${item.bookId}`
  if (!isChild && !demo && item.acquisitionId) {
    return `/activity?${new URLSearchParams({ acquisition: item.acquisitionId })}`
  }
  return null
}

function formatWhen(seconds: number): string {
  const date = new Date(seconds * 1000)
  const minutes = Math.round((Date.now() - date.getTime()) / 60000)
  if (minutes < 1) {
    return 'just now'
  }
  if (minutes < 60) {
    return `${minutes} min ago`
  }
  const hours = Math.round(minutes / 60)
  if (hours < 24) {
    return `${hours} h ago`
  }
  return date.toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

export function NotificationMenu({
  items,
  unread,
  pendingRequestItems,
  canDecide,
  markRead,
  dismiss,
  onDecided,
}: {
  items: Notification[]
  unread: number
  pendingRequestItems: BookRequest[]
  /// Administrators decide requests; other readers track their own.
  canDecide: boolean
  markRead: () => Promise<void>
  dismiss: (id: number) => Promise<void>
  onDecided: (id: number, message: string) => void
}) {
  const [open, setOpen] = useState(false)
  const { demo, user } = useAuth()
  const isChild = user?.profileType === 'child'
  const containerRef = useRef<HTMLDivElement>(null)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const panelId = useId()
  const decision = useMutation()
  const [outcome, setOutcome] = useState<{ id: number, message: string } | null>(null)
  const decisionFocus = useRef<number | 'bell' | null>(null)
  const alerts = useMutation()
  const focusAfterMutation = useRef<{ id: number | null } | null>(null)

  function dismissAlert(id: number) {
    const buttons = [...containerRef.current?.querySelectorAll<HTMLButtonElement>('[data-dismiss-notification]') ?? []]
    const index = buttons.findIndex((button) => Number(button.dataset.dismissNotification) === id)
    const next = buttons[index + 1] ?? buttons[index - 1]
    void alerts.run(`dismiss-${id}`, () => dismiss(id), 'Could not dismiss that notification', () => {
      if (items.some((item) => item.id === id && item.requestId === outcome?.id)) setOutcome(null)
      focusAfterMutation.current = { id: next ? Number(next.dataset.dismissNotification) : null }
    })
  }

  useEffect(() => {
    if (!focusAfterMutation.current || alerts.busyKey !== null) return
    if (!open) {
      focusAfterMutation.current = null
      return
    }
    const { id } = focusAfterMutation.current
    focusAfterMutation.current = null
    const next = id === null ? null : containerRef.current?.querySelector<HTMLButtonElement>(`[data-dismiss-notification="${id}"]`)
    const target = next ?? triggerRef.current
    target?.focus({ preventScroll: true })
  }, [items, alerts.busyKey, open])

  useEffect(() => {
    if (decision.busyKey !== null || !decisionFocus.current) return
    const nextId = decisionFocus.current
    decisionFocus.current = null
    if (!open) return
    const next = containerRef.current?.querySelector<HTMLButtonElement>(`[data-approve-request="${nextId}"]`)
    const target = next ?? containerRef.current?.querySelector<HTMLButtonElement>('[data-approve-request]') ?? triggerRef.current
    target?.focus()
  }, [pendingRequestItems, decision.busyKey, open])

  function decide(request: BookRequest, approve: boolean) {
    void decision.run(
      `request-${request.id}`,
      () =>
        demo
          ? decideDemoRequest(request.id, approve ? 'approve' : 'decline')
          : approve ? approveBookRequest(request.id) : declineBookRequest(request.id),
      approve ? 'Could not approve that request' : 'Could not decline that request',
      (result) => {
        const message = decisionMessage(result.request)
        const index = pendingRequestItems.findIndex((item) => item.id === request.id)
        decisionFocus.current = pendingRequestItems[index + 1]?.id ?? pendingRequestItems[index - 1]?.id ?? 'bell'
        setOutcome({ id: request.id, message })
        onDecided(request.id, message)
        window.dispatchEvent(new Event(requestsChanged))
      },
    )
  }

  useEffect(() => {
    if (!open) {
      return
    }

    function onPointerDown(event: PointerEvent) {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setOpen(false)
      }
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape') {
        setOpen(false)
        triggerRef.current?.focus({ preventScroll: true })
      }
    }

    document.addEventListener('pointerdown', onPointerDown)
    document.addEventListener('keydown', onKeyDown)
    return () => {
      document.removeEventListener('pointerdown', onPointerDown)
      document.removeEventListener('keydown', onKeyDown)
    }
  }, [open])

  return (
    <div ref={containerRef} className="relative">
      <button
        ref={triggerRef}
        type="button"
        onClick={() => { setOutcome(null); setOpen((current) => !current) }}
        aria-expanded={open}
        aria-controls={panelId}
        aria-label={unread > 0 ? `Notifications, ${unread} unread` : 'Notifications'}
        className="pressable relative flex size-[48px] items-center justify-center rounded-[3px] text-ink-soft transition-[background-color,color,transform] duration-150 ease-smooth hover:bg-surface-2 hover:text-ink sm:size-[40px]"
      >
        <Bell size={18} aria-hidden />
        {unread > 0 && (
          <span
            key={unread}
            className="animate-pop absolute right-[4px] top-[4px] flex h-[16px] min-w-[16px] items-center justify-center rounded-full bg-accent px-[4px] text-[10px] font-semibold text-accent-ink"
          >
            {unread > 9 ? '9+' : unread}
          </span>
        )}
      </button>

      {open && (
        <div
          id={panelId}
          role="region"
          aria-label="Notifications"
          className="fixed left-[max(1rem,env(safe-area-inset-left))] right-[max(1rem,env(safe-area-inset-right))] top-[var(--app-header-height)] z-50 max-h-[calc(100dvh-6rem-env(safe-area-inset-top)-env(safe-area-inset-bottom))] overflow-y-auto overscroll-contain rounded-panel bg-surface shadow-modal sm:absolute sm:inset-x-auto sm:right-0 sm:top-full sm:mt-2 sm:w-80"
        >
          <div className="flex items-center justify-between border-b border-line px-4 py-3">
            <p className="text-sm font-medium text-ink">Notifications</p>
            {unread > 0 && (
              <button
                type="button"
                disabled={alerts.busyKey !== null}
                onClick={() => void alerts.run('read', markRead, 'Could not mark notifications read', () => {
                  focusAfterMutation.current = { id: items[0]?.id ?? null }
                })}
                className="inline-flex min-h-12 items-center gap-1 px-2 text-xs text-ink-muted transition-colors hover:text-ink disabled:opacity-50 sm:min-h-8"
              >
                <Check size={13} aria-hidden />
                Mark all read
              </button>
            )}
          </div>

          {alerts.error && <p role="alert" className="px-4 py-2 text-xs text-danger">{alerts.error}</p>}

          <p role="status" className={outcome && !items.some((item) => item.requestId === outcome.id)
            ? 'border-b border-line px-4 py-3 text-sm text-ink' : 'sr-only'}>{outcome?.message}</p>

          <div>
            {canDecide && pendingRequestItems.length > 0 && (
              <div className="border-b border-line bg-surface-2/40 px-4 py-3">
                <p className="text-xs font-semibold uppercase tracking-[0.14em] text-ink-muted">
                  {pendingRequestItems.length === 1
                    ? '1 request awaiting you'
                    : `${pendingRequestItems.length} requests awaiting you`}
                </p>
                <ul className="mt-2 space-y-2">
                  {pendingRequestItems.map((request) => (
                    <li key={request.id} className="flex flex-wrap items-center gap-2">
                      <Link
                        to={demo ? `/library/${request.bookId}` : `/requests?request=${request.id}`}
                        onClick={() => setOpen(false)}
                        className="group flex min-w-0 flex-1 basis-full items-center gap-3 rounded-[2px]"
                      >
                        <BookCover
                          src={coverUrl(request.bookId)}
                          sizes="32px"
                          loading="lazy"
                          className="h-12 w-8 shrink-0 rounded-[2px] object-cover"
                        />
                        <div className="min-w-0 flex-1">
                          <p className="text-sm font-medium text-ink [overflow-wrap:anywhere] group-hover:text-accent">{request.title}</p>
                          <p className="text-xs text-ink-muted [overflow-wrap:anywhere]">
                            Asked by {request.requester} · {request.authors[0] ?? 'Unknown author'}
                          </p>
                        </div>
                      </Link>
                      <div className="ml-auto flex shrink-0 gap-1">
                        <Button
                          variant="primary"
                          size="sm"
                          disabled={decision.busyKey !== null}
                          data-approve-request={request.id}
                          onClick={() => decide(request, true)}
                        >
                          Approve
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          disabled={decision.busyKey !== null}
                          onClick={() => decide(request, false)}
                        >
                          Decline
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
                {decision.error && (
                  <p className="mt-2 text-xs text-danger" role="alert">
                    {decision.error}
                  </p>
                )}
              </div>
            )}
            {items.length === 0 ? !outcome && pendingRequestItems.length === 0 && (
              <p className="px-4 py-8 text-center text-sm text-ink-muted">
                Nothing new. Books you request will report back here.
              </p>
            ) : (
              items.map((item) => {
                const to = notificationDestination(item, isChild, !!demo)
                const className = 'block min-w-0 px-4 py-3'
                const content = (
                  <div className="flex items-center gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
                        <p className="text-sm font-medium text-ink [overflow-wrap:anywhere]">{item.requestId === outcome?.id && outcome ? outcome.message : item.title}</p>
                        <span className="shrink-0 text-xs text-ink-faint">
                          {formatWhen(item.createdAt)}
                        </span>
                      </div>
                      {item.body && (
                        <p className="mt-0.5 line-clamp-2 text-xs text-ink-muted">{item.body}</p>
                      )}
                    </div>
                    {to && <ChevronRight size={15} className="shrink-0 text-ink-faint" aria-hidden />}
                  </div>
                )
                return (
                  <div key={item.id} className={`grid grid-cols-[minmax(0,1fr)_auto] border-b border-line/60 last:border-0 ${item.read ? '' : 'bg-surface-2/40'}`}>
                    {to ? (
                      <Link
                        to={to}
                        onClick={() => setOpen(false)}
                        className={`${className} transition-colors hover:bg-surface-2 focus-visible:-outline-offset-2`}
                      >
                        {content}
                      </Link>
                    ) : <div className={className}>{content}</div>}
                    <button
                      type="button"
                      data-dismiss-notification={item.id}
                      aria-label={`Dismiss notification: ${item.title}`}
                      title="Dismiss notification"
                      disabled={alerts.busyKey !== null}
                      onClick={() => dismissAlert(item.id)}
                      className="pressable mr-2 flex h-12 w-12 self-center items-center justify-center rounded-[3px] text-ink-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:opacity-50 sm:h-8 sm:w-8"
                    >
                      <X size={16} aria-hidden />
                    </button>
                  </div>
                )
              })
            )}
          </div>

          <div className="flex items-center justify-between gap-2 border-t border-line px-4 py-2.5">
            {canDecide && !demo ? (
              <Link
                to="/requests"
                onClick={() => setOpen(false)}
                className="inline-flex min-h-12 items-center text-xs text-ink-muted transition-colors hover:text-ink sm:min-h-8"
              >
                View all requests
              </Link>
            ) : (
              <span />
            )}
            <Button variant="ghost" size="sm" onClick={() => setOpen(false)}>
              Close
            </Button>
          </div>
        </div>
      )}
    </div>
  )
}
