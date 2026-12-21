// A single session-expiry signal: the API client notifies, the auth provider
// reacts. Kept tiny so any 401 from an authenticated endpoint invalidates the
// frontend session without page-by-page handlers.

type Listener = () => void

const listeners = new Set<Listener>()

export function onSessionExpired(listener: Listener): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function notifySessionExpired(): void {
  for (const listener of listeners) {
    listener()
  }
}

// Cookies are shared across tabs. Keep only an opaque change marker in
// storage so even a page restored from the back/forward cache can notice
// a successful sign-in, sign-out or demo switch in another tab.
const changeKey = 'bokhylle.session-change'

function readMarker() {
  try { return localStorage.getItem(changeKey) } catch { return null }
}

let marker = readMarker()

export function announceSessionChange() {
  try {
    const value = crypto.getRandomValues(new Uint32Array(2)).join('-')
    localStorage.setItem(changeKey, value)
    marker = value
  } catch {
    // A storage restriction must not undo a successful server-side change.
  }
}

export function onOtherTabSessionChange(listener: Listener) {
  function check() {
    const latest = readMarker()
    if (latest === marker) return
    marker = latest
    listener()
  }
  function onStorage(event: StorageEvent) {
    if (event.key === changeKey) check()
  }
  window.addEventListener('storage', onStorage)
  window.addEventListener('pageshow', check)
  document.addEventListener('visibilitychange', check)
  return () => {
    window.removeEventListener('storage', onStorage)
    window.removeEventListener('pageshow', check)
    document.removeEventListener('visibilitychange', check)
  }
}
