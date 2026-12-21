import type { ReactNode } from 'react'
import { MoreHorizontal } from 'lucide-react'
import { PopoverSheet } from './PopoverSheet'

/** A compact desktop popover and a mobile sheet for occasional book actions. */
export function ActionMenu({ children, label, title, className = '', triggerText }: { children: (close: () => void) => ReactNode; label: string; title: string; className?: string; triggerText?: ReactNode }) {
  return <PopoverSheet
    title={title}
    triggerLabel={label}
    trigger={<><MoreHorizontal size={20} aria-hidden />{triggerText}</>}
    triggerClassName={`pressable inline-flex min-h-12 min-w-12 items-center justify-center gap-2 rounded-[3px] px-3 text-sm font-medium text-ink-soft transition-[background-color,color,transform] duration-150 ease-smooth hover:bg-surface-2 hover:text-ink sm:min-h-11 ${className}`}
  >
    {children}
  </PopoverSheet>
}
