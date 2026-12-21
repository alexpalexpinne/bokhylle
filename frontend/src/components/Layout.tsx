import { NavLink, Outlet, type NavigationType } from 'react-router-dom'
import { Suspense, useRef } from 'react'
import { BookOpen, Compass, Download, Home as HomeIcon, Inbox } from 'lucide-react'
import { AccountMenu } from './AccountMenu'
import { BrandLockup } from './BrandLockup'
import { NotificationMenu } from './NotificationMenu'
import { useAuth } from '../auth/useAuth'
import { useNotifications } from '../lib/useNotifications'
import { shelfFinish } from '../lib/appearance'
import { BrowseNavigation } from './BrowseNavigation'
import { RouteLoadingState } from './ContentSkeletons'

const navigation = [
  { to: '/', label: 'Home', icon: HomeIcon, end: true },
  { to: '/discover', label: 'Discover', icon: Compass, end: false },
  { to: '/library', label: 'Library', icon: BookOpen, end: false },
  { to: '/activity', label: 'Activity', icon: Download, end: false },
  { to: '/requests', label: 'Requests', icon: Inbox, end: false },
]

export function Layout({ navigation: historyAction }: { navigation: NavigationType }) {
  const { user, demo } = useAuth()
  const mainRef = useRef<HTMLElement>(null)
  const profile = JSON.stringify([user?.id, user?.role, user?.profileType, user?.canDiscover])
  const notifications = useNotifications(profile)
  const isChild = user?.profileType === 'child'
  // Requests is the child's ask flow; adults approve from the bell instead
  // and reach the full list through "View all requests".
  const items = navigation.filter((item) => {
    if (demo && item.to === '/requests') return false
    if (isChild && item.to === '/activity') {
      return false
    }
    if (isChild && item.to === '/discover' && !user?.canDiscover) return false
    return isChild || (item.to === '/requests' ? user?.canAcquire === false && user.role !== 'admin' : true)
  })

  return (
    <div data-shelf-finish={shelfFinish(user?.shelfFinish)} className="app-layout min-h-dvh bg-canvas pb-[calc(6rem+env(safe-area-inset-bottom))] md:pb-0">
      <a href="#main-content" onClick={() => mainRef.current?.focus()} className="fixed left-4 top-3 z-[60] -translate-y-[200%] rounded-[3px] bg-surface px-4 py-3 text-sm text-ink focus:translate-y-0">Skip to content</a>
      <header className="sticky top-0 z-40 border-b border-line bg-canvas pt-[env(safe-area-inset-top)]">
        <div className="page-gutters mx-auto flex max-w-content items-center justify-between gap-[8px] py-[16px] sm:gap-[24px]">
          <div className="flex items-center gap-[40px] lg:gap-[64px]">
            <NavLink to="/" className="flex items-center" aria-label="Bokhylle home">
              <BrandLockup />
            </NavLink>

            <nav aria-label="Main navigation" className="hidden items-center gap-[28px] md:flex">
              {items.map((item) => (
                <NavLink
                  key={item.to}
                  to={item.to}
                  end={item.end}
                  className={({ isActive }) =>
                    `border-b-2 px-[4px] pb-1 pt-0.5 font-sans text-[13px] font-medium transition-colors ${
                      isActive
                        ? 'border-accent text-ink'
                        : 'border-transparent text-ink-muted hover:text-ink'
                    }`
                  }
                >
                  {item.label}
                </NavLink>
              ))}
            </nav>
          </div>

          <div className="flex items-center gap-[4px]">
            <NotificationMenu
              key={profile}
              items={notifications.items}
              unread={notifications.unread}
              pendingRequestItems={notifications.pendingRequestItems}
              canDecide={user?.role === 'admin' || (demo === true && !isChild)}
              markRead={notifications.markRead}
              dismiss={notifications.dismiss}
              onDecided={notifications.removePendingRequest}
            />
            <AccountMenu />
          </div>
        </div>
      </header>

      {demo && <div role="region" aria-label="Public demo" className="border-b border-line bg-surface-2 px-4 py-2 text-center text-xs text-ink-muted">Public demo · Get and Send use sample books · No outside download or email · Changes may reset at any time</div>}

      <main id="main-content" ref={mainRef} tabIndex={-1} className="page-gutters mx-auto w-full max-w-content py-6 outline-none sm:py-10">
        <Suspense fallback={<RouteLoadingState />}><Outlet /></Suspense>
      </main>
      <BrowseNavigation profile={profile} main={mainRef} navigation={historyAction} />

      <nav aria-label="Main navigation" className="fixed inset-x-0 bottom-0 z-40 border-t border-line bg-canvas pb-[env(safe-area-inset-bottom)] md:hidden">
        <div
          className="grid pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]"
          style={{ gridTemplateColumns: `repeat(${items.length}, minmax(0, 1fr))` }}
        >
          {items.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) =>
                `@container/tab flex min-h-12 flex-col items-center justify-center gap-1 py-2.5 text-xs font-medium transition-colors ${
                  isActive ? 'text-accent' : 'text-ink-muted'
                }`
              }
            >
              <item.icon size={20} strokeWidth={1.8} />
              <span className="@max-[3.5rem]/tab:sr-only">{item.label}</span>
            </NavLink>
          ))}
        </div>
      </nav>
    </div>
  )
}
