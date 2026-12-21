import { useEffect, useState, type ReactNode } from 'react'

/** Reserve the content's space immediately; reveal feedback only for slower loads. */
export function LoadingState({ label, children, heading = false, pulse = true, className = '' }: {
  label: string
  children?: ReactNode
  heading?: boolean
  /** Turn off when placeholders animate themselves or carry their own motion. */
  pulse?: boolean
  className?: string
}) {
  const [visible, setVisible] = useState(false)
  useEffect(() => {
    const timer = window.setTimeout(() => setVisible(true), 200)
    return () => window.clearTimeout(timer)
  }, [])
  const StatusText = heading ? 'h1' : 'span'

  return <div role="status" className={className}>
    {children ? <>
      <StatusText className="sr-only">{visible ? label : null}</StatusText>
      <div aria-hidden="true" className={`${pulse ? 'animate-pulse motion-reduce:animate-none' : ''} ${visible ? '' : 'invisible'}`}>{children}</div>
    </> : <p className={`text-sm text-ink-muted ${visible ? '' : 'invisible'}`}>{label}</p>}
  </div>
}
