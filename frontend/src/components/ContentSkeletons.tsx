import { BrandMark } from './BrandMark'
import { CoverField } from './CoverField'
import { LoadingState } from './ui/LoadingState'

function Lines() {
  return <div className="space-y-3">
    <div className="h-3 w-full rounded-[3px] bg-surface-2" />
    <div className="h-3 w-5/6 rounded-[3px] bg-surface-2" />
    <div className="h-3 w-2/3 rounded-[3px] bg-surface-2" />
  </div>
}

/** Placeholder blocks that read on canvas and on a cover-tinted field alike. */
function Bar({ className = '' }: { className?: string }) {
  return <div className={`animate-pulse rounded-[3px] bg-ink/[0.07] motion-reduce:animate-none ${className}`} />
}

function CompactBookSkeleton() {
  return <LoadingState label="Loading book…">
    <div className="flex items-start gap-5">
      <div className="aspect-[2/3] w-24 shrink-0 rounded-[3px] bg-surface-2 sm:w-28" />
      <div className="min-w-0 flex-1 space-y-5">
        <div className="h-5 w-4/5 rounded-[3px] bg-surface-2" />
        <div className="h-4 w-1/2 rounded-[3px] bg-surface-2" />
        <div className="h-3 w-1/3 rounded-[3px] bg-surface-2" />
        <div className="pt-3"><Lines /></div>
      </div>
    </div>
  </LoadingState>
}

/** Mirrors the book header: cover field, title block, reading actions and personal actions. */
export function BookDetailSkeleton({ bookId, compact = false }: { bookId?: number; compact?: boolean }) {
  if (compact) return <CompactBookSkeleton />
  return <LoadingState label="Loading book…" heading pulse={false}>
    <div className="space-y-12">
      <section className="relative -mx-4 overflow-hidden sm:-mx-6 lg:-mx-8">
        {/* The field appears at once; its tone comes from the cover, not the book request. */}
        <div className="visible absolute inset-0">{bookId ? <CoverField bookId={bookId} /> : <div className="absolute inset-0 bg-surface" />}</div>
        <div className="relative mx-auto grid max-w-content grid-cols-[5.5rem_minmax(0,1fr)] items-start gap-x-5 gap-y-3 px-4 py-6 sm:grid-cols-[13rem_minmax(0,1fr)] sm:gap-x-8 sm:px-6 sm:py-8 lg:px-8">
          <div className="flex aspect-[2/3] w-full items-center justify-center rounded-[3px] bg-surface-2 sm:row-span-3">
            <BrandMark className="h-16 w-16 text-ink-faint" />
          </div>
          <div className="min-w-0">
            <div className="flex h-6 items-center"><Bar className="h-3 w-16" /></div>
            <Bar className="mt-3 h-8 w-4/5 sm:h-12 sm:w-3/5" />
            <Bar className="mt-4 h-4 w-36" />
            <Bar className="mt-3 h-3 w-2/3 max-w-md" />
          </div>
          <div className="col-span-2 flex min-h-6 items-center gap-4 sm:col-span-1 sm:col-start-2">
            <Bar className="h-2.5 w-20" /><Bar className="h-2.5 w-24" /><Bar className="h-2.5 w-16" />
          </div>
          <div className="col-span-2 min-w-0 space-y-4 sm:col-span-1 sm:col-start-2">
            <div className="grid gap-2 sm:flex sm:gap-3">
              <Bar className="h-12 sm:w-56" /><Bar className="h-12 sm:w-56" />
            </div>
            <div className="flex w-full gap-1 border-y border-line py-1 sm:w-fit sm:gap-2 sm:border-0 sm:py-0">
              <Bar className="h-12 flex-1 sm:h-11 sm:w-32 sm:flex-none" />
              <Bar className="h-12 flex-1 sm:h-11 sm:w-20 sm:flex-none" />
              <Bar className="h-12 flex-1 sm:h-11 sm:w-20 sm:flex-none" />
            </div>
          </div>
        </div>
      </section>
      <div className="max-w-3xl">
        <Bar className="h-7 w-48" />
        <div className="mt-4 space-y-3 border-t border-line pt-6">
          <Bar className="h-3 w-full" /><Bar className="h-3 w-11/12" /><Bar className="h-3 w-2/3" />
        </div>
      </div>
    </div>
  </LoadingState>
}

export function AuthorDetailSkeleton() {
  return <LoadingState label="Loading author…" heading className="min-h-[20rem]">
    <div className="h-3 w-24 rounded-[3px] bg-surface-2" />
    <div className="mt-4 flex items-center gap-4">
      <div className="h-16 w-16 shrink-0 rounded-full bg-surface-2" />
      <div className="h-9 w-64 max-w-[65%] rounded-[3px] bg-surface-2" />
    </div>
    <div className="mt-8 max-w-2xl border-l-2 border-line pl-5"><Lines /></div>
  </LoadingState>
}

export function SeriesDetailSkeleton() {
  return <LoadingState label="Loading series…" heading className="min-h-[24rem]">
    <div className="h-3 w-16 rounded-[3px] bg-surface-2" />
    <div className="mt-10 h-3 w-16 rounded-[3px] bg-surface-2" />
    <div className="mt-4 h-10 w-80 max-w-full rounded-[3px] bg-surface-2" />
    <div className="mt-4 h-3 w-48 rounded-[3px] bg-surface-2" />
    <div className="mt-10 flex gap-5">
      <div className="aspect-[2/3] w-24 shrink-0 rounded-[3px] bg-surface-2" />
      <div className="w-72 max-w-[60%] space-y-5 pt-2"><Lines /></div>
    </div>
  </LoadingState>
}

export function ReaderChoicesSkeleton() {
  return <LoadingState label="Loading your readers…" className="min-h-36">
    <div className="space-y-5 px-4 py-3">
      {[0, 1].map((index) => <div key={index} className="flex items-center gap-3">
        <div className="h-4 w-4 shrink-0 rounded-full bg-surface-2" />
        <div className="w-2/3 space-y-2"><div className="h-4 w-1/2 rounded-[3px] bg-surface-2" /><div className="h-3 w-full rounded-[3px] bg-surface-2" /></div>
      </div>)}
    </div>
  </LoadingState>
}

export function RouteLoadingState() {
  return <LoadingState label="Loading page…" heading className="min-h-[50vh]">
    <div className="h-3 w-20 rounded-[3px] bg-surface-2" />
    <div className="mt-4 h-10 w-72 max-w-full rounded-[3px] bg-surface-2" />
    <div className="mt-5 max-w-xl"><Lines /></div>
  </LoadingState>
}

/** Full-screen opening state before the app shell exists, using the bookshelf mark. */
export function AppLoadingState({ label }: { label: string }) {
  return <LoadingState label={label} pulse={false} className="flex min-h-dvh items-center justify-center">
    <BrandMark size={48} shelving className="text-ink-muted" />
  </LoadingState>
}
