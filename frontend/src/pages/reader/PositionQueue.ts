// One queue per open file. A draft never carries a revision. The writer reads
// the last acknowledgement when it starts, even after the reader unmounts.
export type SaveResult = 'saved' | 'retry' | 'stop'
const RETRY_MS = [1500, 3000, 6000, 12000]

export class PositionQueue<T> {
  private readonly write: (value: T) => Promise<SaveResult>
  private pending: T | undefined
  private timer: ReturnType<typeof setTimeout> | undefined
  private running: Promise<void> | undefined
  private attempts = 0
  private closed = false

  constructor(write: (value: T) => Promise<SaveResult>) {
    this.write = write
  }

  offer(value: T) {
    if (this.closed) return
    this.pending = value
    if (!this.running && (!this.timer || !this.attempts)) {
      this.attempts = 0
      this.schedule(1500)
    }
  }

  clear() {
    clearTimeout(this.timer)
    this.timer = undefined
    this.pending = undefined
    this.attempts = 0
  }

  get saving() {
    return this.running !== undefined
  }

  retry() {
    this.attempts = 0
    return this.flush()
  }

  flush(): Promise<void> {
    clearTimeout(this.timer)
    this.timer = undefined
    if (this.running) return this.running
    if (this.pending === undefined) return Promise.resolve()
    this.running = this.drain()
    return this.running
  }

  finish() {
    this.closed = true
    return this.flush()
  }

  private schedule(delay: number) {
    clearTimeout(this.timer)
    this.timer = setTimeout(() => void this.flush(), delay)
  }

  private async drain() {
    try {
      while (this.pending !== undefined) {
        const sent = this.pending
        this.pending = undefined
        const result = await this.write(sent)
        if (result === 'stop') {
          this.clear()
          break
        }
        if (result === 'retry') {
          // On exit make one last attempt with a newer draft, without
          // keeping a detached reader alive on a timer.
          if (this.closed) continue
          this.pending ??= sent
          if (this.attempts < RETRY_MS.length) this.schedule(RETRY_MS[this.attempts++])
          break
        }
        this.attempts = 0
      }
    } finally {
      this.running = undefined
    }
  }
}

// A rapid return to the same file should see the very last acknowledged
// location. Unrelated profiles and files can still open immediately.
const closing = new Map<string, Promise<void>>()

export function finishPositionSaves(key: string, task: Promise<void>) {
  const done = Promise.all([closing.get(key), task]).then(() => {
    if (closing.get(key) === done) closing.delete(key)
  })
  closing.set(key, done)
}

export function waitForPositionSaves(key: string) {
  return closing.get(key)
}
