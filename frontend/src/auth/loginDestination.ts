type LocalRoute = { pathname: string; search: string; hash: string }

// Treat history state as untrusted. Only restore location data, never a
// nested background page or another profile's component state.
export function loginDestination(state: unknown): LocalRoute | '/' {
  const from = (state as { from?: Partial<LocalRoute> } | null)?.from
  if (!from || typeof from.pathname !== 'string') return '/'
  const { pathname, search = '', hash = '' } = from
  if (!pathname.startsWith('/') || pathname.startsWith('//') || /[\\?#]/.test(pathname) || [...pathname].some((char) => char.charCodeAt(0) < 32)) return '/'
  if (typeof search !== 'string' || (search && (!search.startsWith('?') || search.includes('#')))) return '/'
  if (typeof hash !== 'string' || (hash && !hash.startsWith('#'))) return '/'
  const local = new URL(pathname, 'https://bokhylle.invalid')
  if (local.pathname !== pathname || local.pathname === '/login') return '/'
  return { pathname, search, hash }
}
