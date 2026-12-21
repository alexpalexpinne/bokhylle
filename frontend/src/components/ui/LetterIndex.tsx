import { useEffect, useState } from 'react'
import { ChoiceMenu } from './ChoiceMenu'

/** Use the catalogue's own initials. A short window or a large alphabet
 * gets the same choices in a keyboard-accessible menu. */
export function LetterIndex({ active, available, onSelect, label = 'titles' }: {
  active: string
  available: Set<string>
  onSelect: (letter: string) => void
  label?: 'titles' | 'authors'
}) {
  const values = Array.from(available).filter(Boolean).sort((a, b) => a.localeCompare(b))
  const [height, setHeight] = useState(() => window.innerHeight)
  useEffect(() => {
    const resize = () => setHeight(window.innerHeight)
    window.addEventListener('resize', resize)
    return () => window.removeEventListener('resize', resize)
  }, [])

  if (!active && !values.length) return null
  const reset = `All ${label}`
  const fits = height >= Math.max(840, 240 + (values.length + 1) * 28)
  return <>
    <div className={`mt-2 ${fits ? 'lg:hidden' : ''}`}>
      <ChoiceMenu label="Jump to letter" title="Jump to letter" value={active} onChange={onSelect} active={!!active}
        choices={[
          { value: '', label: reset },
          ...values.map((value) => ({ value, label: value.toUpperCase() })),
          ...(active && !available.has(active) ? [{ value: active, label: active.toUpperCase() }] : []),
        ]} />
    </div>
    {fits && <div role="group" aria-label="Jump to letter" className="fixed right-1 top-1/2 z-30 hidden w-7 -translate-y-1/2 flex-col items-center rounded-full bg-surface/95 py-2 ring-1 ring-line lg:flex">
      {['', ...values].map((value) => (
        <button key={value} type="button" aria-label={value ? `Jump to ${value.toUpperCase()}` : reset}
          aria-pressed={active === value} onClick={() => onSelect(value)}
          className="inline-flex size-7 shrink-0 items-center justify-center rounded-full text-xs font-medium text-ink-soft hover:bg-surface-2 aria-pressed:bg-accent aria-pressed:text-accent-ink">
          {value ? value.toUpperCase() : 'All'}
        </button>
      ))}
    </div>}
  </>
}
