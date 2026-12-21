import type { KeyboardEvent } from 'react'
import { Check, ChevronDown } from 'lucide-react'
import { PopoverSheet } from './PopoverSheet'

export type Choice = {
  value: string
  label: string
  /** Shorter text for the closed control, such as "All". */
  short?: string
  count?: number
}

/** Moves focus between a menu's choices with the arrow, Home and End keys. */
function moveFocus(event: KeyboardEvent<HTMLElement>) {
  const keys = ['ArrowDown', 'ArrowUp', 'Home', 'End']
  if (!keys.includes(event.key)) return
  const choices = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>('button[aria-pressed]'))
  const index = choices.indexOf(document.activeElement as HTMLButtonElement)
  const next = event.key === 'Home' ? 0
    : event.key === 'End' ? choices.length - 1
      : event.key === 'ArrowDown' ? Math.min(choices.length - 1, index + 1)
        : Math.max(0, index - 1)
  event.preventDefault()
  choices[next]?.focus()
}

/**
 * A compact browse choice: a quiet label and the current value open a short
 * menu, or a sheet on phones, with the current choice checked.
 */
export function ChoiceMenu({
  label,
  title,
  value,
  choices,
  onChange,
  active = false,
  className = '',
}: {
  label: string
  /** The menu heading, read by screen readers and shown on phones. */
  title: string
  value: string
  choices: Choice[]
  onChange: (value: string) => void
  /** Marks a filter that narrows the results. */
  active?: boolean
  className?: string
}) {
  const current = choices.find((choice) => choice.value === value) ?? choices[0]
  return (
    <PopoverSheet
      title={title}
      menuWidth="sm:w-60"
      triggerClassName={`pressable inline-flex min-h-12 min-w-0 items-center gap-1.5 rounded-[3px] px-3 text-sm transition-[background-color,color,transform] duration-150 ease-smooth hover:bg-surface-2 sm:min-h-10 sm:px-2.5 sm:text-xs ${className}`}
      trigger={<>
        <span className="shrink-0 text-ink-muted">{label}</span>
        <span className={`truncate font-medium ${active ? 'text-accent' : 'text-ink'}`}>{current?.short ?? current?.label}</span>
        <ChevronDown size={14} aria-hidden className="shrink-0 text-ink-muted" />
      </>}
    >
      {(close) => (
        <div role="group" aria-label={title} onKeyDown={moveFocus} className="space-y-0.5">
          {choices.map((choice) => {
            const selected = choice.value === current?.value
            return (
              <button
                key={choice.value}
                type="button"
                aria-pressed={selected}
                data-autofocus={selected || undefined}
                onClick={() => {
                  if (!selected) onChange(choice.value)
                  close()
                }}
                className={`flex w-full items-center gap-3 rounded-[3px] px-3 text-left text-sm transition-colors hover:bg-surface-2 ${selected ? 'font-medium text-ink' : 'text-ink-soft'}`}
              >
                <Check size={15} aria-hidden className={`shrink-0 ${selected ? 'text-accent' : 'invisible'}`} />
                <span className="min-w-0 flex-1 truncate">{choice.label}</span>
                {choice.count !== undefined && <span className="shrink-0 tabular-nums text-ink-faint">{choice.count}</span>}
              </button>
            )
          })}
        </div>
      )}
    </PopoverSheet>
  )
}
