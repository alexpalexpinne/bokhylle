import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { useAuth } from './useAuth'
import { LoadingState } from '../components/ui/LoadingState'

function Loading() {
  return (
    <LoadingState label="Loading your profile…" className="flex min-h-dvh items-center justify-center" />
  )
}

export function RequireAuth() {
  const { user, loading } = useAuth()
  const location = useLocation()

  if (loading) {
    return <Loading />
  }

  if (!user) {
    return <Navigate to="/login" replace state={{ from: location }} />
  }

  return <Outlet />
}

// Authors, activity and reader management belong to adults. Optional child
// catalogue exploration has its own RequireDiscover guard and child screen.
export function RequireAdult() {
  const { user, loading } = useAuth()

  if (loading) {
    return <Loading />
  }

  if (user?.profileType === 'child') {
    return <Navigate to="/library" replace />
  }

  return <Outlet />
}

export function RequireDiscover() {
  const { user, loading } = useAuth()

  if (loading) return <Loading />
  if (user?.profileType === 'child' && !user.canDiscover) {
    return <Navigate to="/library" replace />
  }
  return <Outlet />
}

export function RequireAdmin() {
  const { user, loading } = useAuth()

  if (loading) {
    return <Loading />
  }

  if (user?.role !== 'admin') {
    return <Navigate to="/" replace />
  }

  return <Outlet />
}
