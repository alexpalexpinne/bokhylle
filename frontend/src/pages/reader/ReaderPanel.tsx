import { useEffect, useRef, useState, type ReactNode } from 'react'
import { X } from 'lucide-react'
import { Modal } from '../../components/ui/Modal'
import { IconButton } from '../../components/ui/IconButton'

const compact = '(max-width: 56rem), (max-height: 28rem)'

export function ReaderPanel({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
  const [sheet, setSheet] = useState(() => matchMedia(compact).matches)
  const heading = useRef<HTMLHeadingElement>(null)

  useEffect(() => {
    const media = matchMedia(compact)
    const resize = () => setSheet(media.matches)
    media.addEventListener('change', resize)
    return () => media.removeEventListener('change', resize)
  }, [])

  useEffect(() => {
    if (sheet) return
    const trigger = document.activeElement
    heading.current?.focus()
    return () => {
      if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus({ preventScroll: true })
    }
  }, [sheet])

  if (sheet) return <Modal title={title} onClose={close}>{children}</Modal>

  return (
    <aside className="flex min-h-0 w-[min(22rem,45vw)] shrink-0 flex-col border-r border-line bg-surface" aria-label={title}>
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-line py-2 pl-5 pr-3">
        <h2 ref={heading} tabIndex={-1} className="font-display text-2xl outline-none">{title}</h2>
        <IconButton label="Close" onClick={close}><X size={18} aria-hidden /></IconButton>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain p-5">{children}</div>
    </aside>
  )
}
