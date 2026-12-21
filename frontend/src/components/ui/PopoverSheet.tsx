import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { X } from 'lucide-react'
import { Button } from './Button'

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), summary, [tabindex]:not([tabindex="-1"])'

function Content({ children, close }: { children: (close: () => void) => ReactNode; close: () => void }) {
  return children(close)
}

type PopoverSheetProps = {
  /** The dialog heading. A menu shows it only on phones. */
  title: string
  trigger: ReactNode
  /** Accessible name for a trigger without visible text. */
  triggerLabel?: string
  triggerClassName: string
  /**
   * `menu` is a short list of actions. `panel` has a visible heading, its own
   * scrolling body, and an optional footer that stays in view.
   */
  layout?: 'menu' | 'panel'
  /** Wide-screen width of a menu. */
  menuWidth?: string
  children: (close: () => void) => ReactNode
  footer?: (close: () => void) => ReactNode
}

/** A popover beside its trigger on wider screens and a bottom sheet on phones. */
export function PopoverSheet({ title, trigger, triggerLabel, triggerClassName, layout = 'menu', menuWidth = 'sm:w-80', children, footer }: PopoverSheetProps) {
  const [open, setOpen] = useState(false)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const panelRef = useRef<HTMLDivElement>(null)
  const restoreFocusRef = useRef(true)
  const previousOverflowRef = useRef<string | null>(null)
  const previousInertRef = useRef<boolean | null>(null)
  const panelId = useId()
  const titleId = useId()

  // Keep the content mounted when this panel closes: dialogs it opens are
  // portalled separately and must survive the transition out of the panel.
  function closeForAction() {
    restoreFocusRef.current = false
    // Hand scroll and focus back before the next dialog captures them.
    if (previousOverflowRef.current !== null) {
      document.body.style.overflow = previousOverflowRef.current
      previousOverflowRef.current = null
    }
    const root = document.getElementById('root')
    if (root && previousInertRef.current !== null) { root.inert = previousInertRef.current; previousInertRef.current = null }
    triggerRef.current?.focus()
    setOpen(false)
  }

  useEffect(() => {
    if (!open) return
    restoreFocusRef.current = true
    const trigger = triggerRef.current
    const previousOverflow = document.body.style.overflow
    previousOverflowRef.current = previousOverflow
    document.body.style.overflow = 'hidden'
    const root = document.getElementById('root')
    previousInertRef.current = root?.inert ?? false
    if (root) root.inert = true

    function position() {
      const panel = panelRef.current
      const trigger = triggerRef.current
      if (!panel || !trigger) return
      const bounds = trigger.getBoundingClientRect()
      const below = Math.max(0, window.innerHeight - bounds.bottom - 24)
      const above = Math.max(0, bounds.top - 24)
      const openBelow = below >= Math.min(panel.scrollHeight, 240) || below >= above
      const availableHeight = Math.max(44, openBelow ? below : above)
      const height = Math.min(panel.scrollHeight, availableHeight)
      const left = Math.max(16, Math.min(bounds.right - panel.offsetWidth, window.innerWidth - panel.offsetWidth - 16))
      const top = openBelow
        ? bounds.bottom + 8
        : Math.max(16, bounds.top - height - 8)
      panel.style.setProperty('--book-menu-left', `${left}px`)
      panel.style.setProperty('--book-menu-top', `${top}px`)
      panel.style.setProperty('--book-menu-max-height', `${availableHeight}px`)
    }

    position()
    // Content can mark the control to start on, such as the current choice.
    const preferred = panelRef.current?.querySelector<HTMLElement>('[data-autofocus]')
    ;(preferred ?? panelRef.current)?.focus()
    const observer = new ResizeObserver(position)
    if (panelRef.current) observer.observe(panelRef.current)
    window.addEventListener('resize', position)

    function onKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape') {
        event.preventDefault()
        setOpen(false)
        return
      }
      if (event.key !== 'Tab') return
      const panel = panelRef.current
      if (!panel) return
      const controls = Array.from(panel.querySelectorAll<HTMLElement>(FOCUSABLE))
        .filter((control) => control.getClientRects().length > 0)
      const first = controls[0]
      const last = controls.at(-1)
      if (!first || !last) {
        event.preventDefault()
      } else if (event.shiftKey && (document.activeElement === first || document.activeElement === panel)) {
        event.preventDefault()
        last.focus()
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault()
        first.focus()
      }
    }

    window.addEventListener('keydown', onKeyDown)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', position)
      window.removeEventListener('keydown', onKeyDown)
      if (previousOverflowRef.current !== null) {
        document.body.style.overflow = previousOverflowRef.current
        previousOverflowRef.current = null
      }
      if (root && previousInertRef.current !== null) { root.inert = previousInertRef.current; previousInertRef.current = null }
      if (restoreFocusRef.current && trigger?.isConnected) trigger.focus({ preventScroll: true })
    }
  }, [open])

  const close = <Button variant="ghost" size="sm" className={`min-h-12 min-w-12 ${layout === 'menu' ? 'sm:hidden' : '-mr-2 sm:min-h-9 sm:min-w-9 sm:px-2'}`} aria-label={`Close ${title.toLowerCase()}`} onClick={() => setOpen(false)}><X size={18} aria-hidden /></Button>

  return <>
    <button
      ref={triggerRef}
      type="button"
      aria-label={triggerLabel}
      title={triggerLabel}
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-controls={panelId}
      onClick={() => setOpen((current) => !current)}
      className={triggerClassName}
    >
      {trigger}
    </button>
    {createPortal(<div className={open ? 'fixed inset-0 z-50' : 'hidden'}>
      <div className="absolute inset-0 bg-overlay backdrop-blur-sm sm:bg-transparent sm:backdrop-blur-none" onClick={() => setOpen(false)} aria-hidden />
      <div
        ref={panelRef}
        id={panelId}
        role={open ? 'dialog' : undefined}
        aria-modal={open || undefined}
        aria-labelledby={titleId}
        tabIndex={-1}
        className={`fixed inset-x-0 bottom-0 max-h-[85dvh] rounded-t-panel bg-surface shadow-modal outline-none sm:inset-x-auto sm:bottom-auto sm:left-[var(--book-menu-left)] sm:top-[var(--book-menu-top)] sm:max-h-[var(--book-menu-max-height)] sm:rounded-panel ${
          layout === 'menu'
            ? `overflow-y-auto overscroll-contain p-4 pb-[max(1rem,env(safe-area-inset-bottom))] sm:p-2 ${menuWidth}`
            : 'flex flex-col sm:w-[22rem]'
        }`}
      >
        {layout === 'menu' ? <>
          <div className="mb-2 flex items-center justify-between sm:mb-0">
            <h2 id={titleId} className="font-display text-xl text-ink sm:sr-only">{title}</h2>
            {close}
          </div>
          <div className="space-y-1 [&_a]:min-h-12 [&_button]:min-h-12 sm:[&_a]:min-h-11 sm:[&_button]:min-h-11">
            <Content close={closeForAction}>{children}</Content>
          </div>
        </> : <>
          <div className="flex shrink-0 items-center justify-between gap-3 px-4 pt-2 sm:px-5 sm:pt-3">
            <h2 id={titleId} className="font-display text-xl text-ink sm:text-lg">{title}</h2>
            {close}
          </div>
          <div className={`min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pt-2 sm:px-5 ${footer ? 'pb-5' : 'pb-[max(1.25rem,env(safe-area-inset-bottom))]'}`}>
            <Content close={closeForAction}>{children}</Content>
          </div>
          {footer && <div className="shrink-0 border-t border-line px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:px-5">
            <Content close={closeForAction}>{footer}</Content>
          </div>}
        </>}
      </div>
    </div>, document.body)}
  </>
}
