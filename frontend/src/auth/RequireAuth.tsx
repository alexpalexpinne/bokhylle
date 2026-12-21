import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { useAuth } from './useAuth'
import { AppLoadingState } from '../components/ContentSkeletons'

function Loading() {
  return (
    <AppLoadingState label="Loading your profile…" />
  )
}

export function RequireAuth() {
  const { user, loading } = useAuth()
  const location = useLocation()

  if (loading) {
    return <Loading />
  }

  if (!user) {
    const { pathname, search, hash } = location
    return <Navigate to="/login" replace state={{ from: { pathname, search, hash } }} />
  }

  return <Outlet key={`${user.id}:${user.profileType}:${user.role}`} />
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
