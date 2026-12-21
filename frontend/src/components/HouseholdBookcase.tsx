import { useEffect, useRef } from 'react'
import { mountBookcase } from '../illustrations/household-bookcase.js'

export function HouseholdBookcase() {
  const host = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (host.current) return mountBookcase(host.current)
  }, [])
  return <div ref={host} data-bookcase-guide />
}
