import { useEffect, useState } from 'react'
import { fetchContinueReading, type ContinueReadingItem } from '../api/library'
import { fetchSeriesContinuations, type SeriesContinuation } from '../api/recommendations'
import { HOME_PROGRESS_CHANGED, HOME_RECOMMENDATIONS_CHANGED, homeSnapshotGeneration } from '../lib/homeSnapshot'

type Shelf<T> = { items: T[]; error?: string }

// Reader locations and completion belong to the active session. Never replay
// yesterday's percentage from a saved recommendation or wait for a catalogue
// refresh to make the current book actionable.
export function useReadingShelves() {
  const [reading, setReading] = useState<Shelf<ContinueReadingItem> | null>(null)
  const [series, setSeries] = useState<Shelf<SeriesContinuation> | null>(null)
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    const session = homeSnapshotGeneration()
    let request = 0
    function refresh() {
      if (session !== homeSnapshotGeneration()) return
      const sequence = ++request
      const current = () => sequence === request && session === homeSnapshotGeneration()
      void fetchContinueReading()
        .then((items) => { if (current()) setReading({ items }) })
        .catch(() => { if (current()) setReading({ items: [], error: 'Could not check your reading progress.' }) })
      void fetchSeriesContinuations()
        .then((items) => { if (current()) setSeries({ items }) })
        .catch(() => { if (current()) setSeries({ items: [], error: 'Could not check your series.' }) })
    }
    let timer: ReturnType<typeof setTimeout> | undefined
    function visible() {
      // Restoring a tab often fires both visibilitychange and focus.
      if (document.visibilityState !== 'visible') return
      clearTimeout(timer)
      timer = setTimeout(refresh, 50)
    }
    refresh()
    window.addEventListener(HOME_PROGRESS_CHANGED, refresh)
    window.addEventListener(HOME_RECOMMENDATIONS_CHANGED, refresh)
    window.addEventListener('focus', visible)
    document.addEventListener('visibilitychange', visible)
    return () => {
      request++
      clearTimeout(timer)
      window.removeEventListener(HOME_PROGRESS_CHANGED, refresh)
      window.removeEventListener(HOME_RECOMMENDATIONS_CHANGED, refresh)
      window.removeEventListener('focus', visible)
      document.removeEventListener('visibilitychange', visible)
    }
  }, [attempt])

  return {
    reading: reading?.items ?? [],
    series: series?.items ?? [],
    seriesPending: series === null,
    pending: reading === null || series === null,
    error: reading?.error ?? series?.error,
    retry: () => setAttempt((count) => count + 1),
  }
}
