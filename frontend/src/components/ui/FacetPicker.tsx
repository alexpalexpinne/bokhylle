import { useId, useState } from 'react'
import { Check } from 'lucide-react'
import { SearchField } from './SearchField'

export type FacetOption = {
  value: string
  label: string
  count?: number
}

type FacetPickerProps = {
  label: string
  value: string
  options: FacetOption[]
  onChange: (value: string) => void
}

/** Lists shorter than this need no search. */
const SEARCH_FROM = 13
/** The most common choices show first; Show all reveals the rest. */
const PREVIEW = 6
/** Search finds anything past the expanded list. */
const EXPANDED = 100

/**
 * One choice from a facet, inside a panel that does its own scrolling. The
 * current choice is checked and stays visible; choosing it again clears it.
 */
export function FacetPicker({ label, value, options, onChange }: FacetPickerProps) {
  const [filter, setFilter] = useState('')
  const [expanded, setExpanded] = useState(false)
  const headingId = useId()
  const needle = filter.trim().toLowerCase()
  const ranked = options
    .filter((option) => (option.count ?? 1) > 0)
    .sort((left, right) => (right.count ?? 0) - (left.count ?? 0))
  const matches = needle ? ranked.filter((option) => option.label.toLowerCase().includes(needle)) : ranked
  const limit = needle || expanded ? EXPANDED : PREVIEW
  let visible = matches.slice(0, limit)
  const selected = options.find((option) => option.value === value)
  if (selected && !needle && !visible.includes(selected)) {
    visible = [selected, ...(visible.length >= limit ? visible.slice(0, -1) : visible)]
  }
  const more = needle ? 0 : ranked.length - Math.min(ranked.length, PREVIEW)

  return (
    <section aria-labelledby={headingId}>
      <div className="flex min-h-6 items-center justify-between gap-3">
        <h3 id={headingId} className="text-xs font-normal uppercase tracking-[0.14em] text-ink-faint">{label}</h3>
        {value && (
          <button
            type="button"
            onClick={() => onChange('')}
            className="-my-3 inline-flex min-h-12 items-center text-xs font-medium text-accent transition-colors hover:text-accent-strong sm:my-0 sm:min-h-6"
          >
            Clear<span className="sr-only"> {label.toLowerCase()}</span>
          </button>
        )}
      </div>

      {ranked.length >= SEARCH_FROM && (
        <div className="mt-2">
          <SearchField
            variant="compact"
            value={filter}
            onChange={setFilter}
            placeholder={`Search ${label.toLowerCase()}`}
            ariaLabel={`Search ${label.toLowerCase()}`}
          />
        </div>
      )}

      <ul className="-mx-2 mt-1">
        {visible.map((option) => {
          const chosen = option.value === value
          return (
            <li key={option.value}>
              <button
                type="button"
                aria-pressed={chosen}
                onClick={() => onChange(chosen ? '' : option.value)}
                className={`flex min-h-12 w-full items-center gap-2.5 rounded-[3px] px-2 py-1.5 text-left text-sm transition-colors hover:bg-surface-2 sm:min-h-9 sm:text-[13px] ${
                  chosen ? 'font-medium text-ink' : 'text-ink-soft'
                }`}
              >
                <Check size={14} aria-hidden className={`shrink-0 ${chosen ? 'text-accent' : 'invisible'}`} />
                <span className="line-clamp-2 min-w-0 flex-1">{option.label}</span>
                {option.count !== undefined && <span className="shrink-0 tabular-nums text-ink-faint">{option.count}</span>}
              </button>
            </li>
          )
        })}
        {visible.length === 0 && (
          <li className="px-2 py-2 text-sm text-ink-faint sm:text-xs">No matches</li>
        )}
      </ul>

      {more > 0 && (
        <button
          type="button"
          aria-expanded={expanded}
          onClick={() => setExpanded((current) => !current)}
          className="mt-1 inline-flex min-h-12 items-center text-sm font-medium text-accent transition-colors hover:text-accent-strong sm:min-h-8 sm:text-xs"
        >
          {expanded ? 'Show fewer' : ranked.length > EXPANDED ? `Show top ${EXPANDED}` : `Show all ${ranked.length}`}
        </button>
      )}
    </section>
  )
}
