import { useEffect, useEffectEvent, useState } from 'react'
import { ApiError } from '../api/client'
import { fetchScanStatus, triggerScan, type ScanStatus, type ScanSummary } from '../api/library'
import { invalidateHomeRecommendations } from './homeSnapshot'

export function scanSummary(summary: ScanSummary) {
  const counts = [
    `${summary.filesFound} ${summary.filesFound === 1 ? 'file' : 'files'}`,
    `${summary.indexed} added`, `${summary.updated} updated`,
    `${summary.moved ?? 0} moved`,
    `${summary.duplicates} ${summary.duplicates === 1 ? 'duplicate' : 'duplicates'}`,
    `${summary.errors} ${summary.errors === 1 ? 'error' : 'errors'}`,
  ]
  if (summary.needsReview) counts.push(`${summary.needsReview} ${summary.needsReview === 1 ? 'replacement needs' : 'replacements need'} review`)
  return counts.join(' · ')
}

// Follow a running server-side scan even after a reload. Polling ends on
// unmount. Starting a second scan while another tab is busy simply joins it.
export function useLibraryScan(onComplete?: (summary: ScanSummary) => void) {
  const [status, setStatus] = useState<ScanStatus | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [completed, setCompleted] = useState<ScanSummary | null>(null)
  const finished = useEffectEvent((summary: ScanSummary) => {
    setCompleted(summary)
    invalidateHomeRecommendations()
    onComplete?.(summary)
  })

  useEffect(() => {
    let active = true
    let timer: ReturnType<typeof setTimeout> | undefined
    let observed = attempt > 0
    async function poll() {
      try {
        const next = await fetchScanStatus()
        if (!active) return
        setStatus(next)
        if (next.running) {
          observed = true
          timer = setTimeout(poll, 1000)
          return
        }
        setBusy(false)
        if (next.error) setError(next.error)
        else if (observed && next.summary) finished(next.summary)
      } catch (caught) {
        if (!active) return
        setBusy(false)
        setError(caught instanceof ApiError ? caught.message : 'Could not check the scan. Please try again.')
      }
    }
    void poll()
    return () => {
      active = false
      clearTimeout(timer)
    }
  }, [attempt])

  async function start() {
    setError(null)
    setBusy(true)
    setCompleted(null)
    try {
      await triggerScan()
    } catch (caught) {
      if (!(caught instanceof ApiError && caught.status === 409)) {
        setBusy(false)
        setError(caught instanceof ApiError ? caught.message : 'Could not start the scan. Please try again.')
        return
      }
    }
    setAttempt((value) => value + 1)
  }

  return {
    folder: status?.libraryFolder,
    checking: status === null && !error,
    scanning: busy || (!!status?.running && !error),
    completed, error, start,
  }
}
