import { LoadingState } from './ui/LoadingState'

function Lines() {
  return <div className="space-y-3">
    <div className="h-3 w-full rounded-[3px] bg-surface-2" />
    <div className="h-3 w-5/6 rounded-[3px] bg-surface-2" />
    <div className="h-3 w-2/3 rounded-[3px] bg-surface-2" />
  </div>
}

export function BookDetailSkeleton({ compact = false }: { compact?: boolean }) {
  return <LoadingState label="Loading book…" heading={!compact} className={compact ? '' : 'min-h-[28rem]'}>
    <div className={compact ? 'flex items-start gap-5' : 'grid grid-cols-[5.5rem_minmax(0,1fr)] items-start gap-x-5 gap-y-6 py-6 sm:grid-cols-[13rem_minmax(0,1fr)] sm:gap-x-8 sm:py-8'}>
      <div className={`aspect-[2/3] rounded-[3px] bg-surface-2 ${compact ? 'w-24 shrink-0 sm:w-28' : 'sm:row-span-2'}`} />
      <div className="min-w-0 flex-1 space-y-5">
        {!compact && <div className="h-3 w-16 rounded-[3px] bg-surface-2" />}
        <div className={`${compact ? 'h-5' : 'h-8 sm:h-10'} w-4/5 rounded-[3px] bg-surface-2`} />
        <div className="h-4 w-1/2 rounded-[3px] bg-surface-2" />
        <div className="h-3 w-1/3 rounded-[3px] bg-surface-2" />
        {compact && <div className="pt-3"><Lines /></div>}
      </div>
      {!compact && <div className="col-span-2 min-w-0 space-y-7 sm:col-span-1">
        <div className="flex gap-3"><div className="h-12 w-36 rounded-[3px] bg-surface-2" /><div className="h-12 w-28 rounded-[3px] bg-surface-2" /></div>
        <div className="max-w-2xl"><Lines /></div>
      </div>}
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
