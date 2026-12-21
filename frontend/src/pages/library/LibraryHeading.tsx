import { ChevronDown, Ellipsis } from 'lucide-react'
import { Link } from 'react-router-dom'
import { PageHeader } from '../../components/ui/PageHeader'
import { PopoverSheet } from '../../components/ui/PopoverSheet'
import { libraryParams, type LibraryView } from './view'

export function LibraryHeading({ view, title, description, child, admin, scope, scopes, changeScope, sharing }: {
  view: LibraryView
  title: string
  description: string
  child: boolean
  admin: boolean
  scope: string
  scopes: { value: string; label: string }[]
  changeScope: (value: string) => void
  sharing?: { label: string; toggle: () => void }
}) {
  const authors = view.mode === 'authors'
  const alternate = libraryParams({ ...view, mode: authors ? 'books' : 'authors', page: 1 })
  const canSwitch = !child && !view.followingOnly
  const actions = (close?: () => void) => <>
    {admin && <Link onClick={close} to="/library/review" className="inline-flex min-h-12 items-center px-3 text-sm text-accent hover:text-accent-strong sm:min-h-9 sm:text-xs">Review imports</Link>}
    <Link onClick={close} to={`/library?${alternate}`} className="inline-flex min-h-12 items-center px-3 text-sm text-accent hover:text-accent-strong sm:min-h-9 sm:text-xs">
      {authors ? 'Browse library' : 'Browse authors'}
    </Link>
  </>
  return <>
    <div className="hidden break-words sm:block">
      <PageHeader eyebrow="Library" title={authors ? 'Authors' : title} description={description} actions={!child && actions()} />
    </div>
    <div className="sm:hidden">
      <div className="flex min-w-0 items-center justify-between gap-2">
        <h1 className="min-w-0 flex-1 font-display text-3xl leading-tight max-[359px]:text-2xl">
          {canSwitch ? <PopoverSheet title="Choose a shelf" triggerClassName="inline-flex min-h-12 max-w-full items-center gap-2"
            trigger={<><span className="truncate">{authors ? `Authors · ${title}` : title}</span><ChevronDown className="shrink-0 text-accent" size={18} aria-hidden /></>}>
            {(close) => <div role="group" aria-label="Scope">
              {scopes.map((item) => (
                <button type="button" key={item.value} aria-pressed={item.value === scope} data-autofocus={item.value === scope || undefined}
                  onClick={() => { changeScope(item.value); close() }}
                  className="flex min-h-12 w-full items-center break-words rounded-[3px] px-3 text-left text-sm text-ink-soft aria-pressed:bg-surface-2 aria-pressed:font-medium aria-pressed:text-accent">
                  {item.label}
                </button>
              ))}
            </div>}
          </PopoverSheet> : authors ? 'Authors' : title}
        </h1>
        {!child && <PopoverSheet title="Library options" triggerLabel="Library options" trigger={<Ellipsis size={20} aria-hidden />}
          triggerClassName="inline-flex size-12 shrink-0 items-center justify-center rounded-[3px] text-ink-soft hover:bg-surface-2">
          {(close) => <div className="flex flex-col">
            {actions(close)}
            {sharing && <button type="button" className="min-h-12 px-3 text-left text-sm text-ink-soft" onClick={() => { sharing.toggle(); close() }}>{sharing.label}</button>}
          </div>}
        </PopoverSheet>}
      </div>
      <p aria-live="polite" className={`break-words text-sm text-ink-muted ${view.query || authors ? '' : 'sr-only'}`}>{description}</p>
    </div>
  </>
}
