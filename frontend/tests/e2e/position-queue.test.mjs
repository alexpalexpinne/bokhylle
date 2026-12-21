import { test } from 'node:test'
import assert from 'node:assert/strict'
import { PositionQueue, finishPositionSaves, waitForPositionSaves } from '../../src/pages/reader/PositionQueue.ts'

test('leaving with a save in flight drains only the last page using the acknowledged revision', async () => {
  const calls = []
  const hold = Promise.withResolvers()
  let revision = 7
  const queue = new PositionQueue(async (page) => {
    calls.push([page, revision])
    if (page === 4) revision = await hold.promise
    return 'saved'
  })
  queue.offer(5)
  queue.offer(4)
  void queue.flush()
  queue.offer(2)
  queue.offer(3)
  finishPositionSaves('a', queue.finish())
  assert.equal(waitForPositionSaves('b'), undefined)
  assert.deepEqual(calls, [[4, 7]])
  hold.resolve(8)
  await waitForPositionSaves('a')
  assert.deepEqual(calls, [[4, 7], [3, 8]])
  assert.equal(waitForPositionSaves('a'), undefined)
})

test('bounded backoff, replacement drafts and an explicit retry after an outage', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  const calls = []
  let offline = true
  const queue = new PositionQueue(async (page) => {
    calls.push(page)
    return offline ? 'retry' : 'saved'
  })
  queue.offer(1)
  for (const delay of [1500, 1500, 3000, 6000, 12000]) {
    const count = calls.length
    t.mock.timers.tick(delay - 1)
    assert.equal(calls.length, count)
    if (count === 1) queue.offer(2)
    t.mock.timers.tick(1)
    await Promise.resolve()
    assert.equal(calls.length, count + 1)
  }
  t.mock.timers.tick(60000)
  assert.deepEqual(calls, [1, 2, 2, 2, 2])
  offline = false
  await queue.retry()
  await queue.finish()
  assert.deepEqual(calls, [1, 2, 2, 2, 2, 2])
})

test('a conflict stops pending writes and never retries until a decision', async () => {
  const calls = []
  const queue = new PositionQueue(async (page) => {
    calls.push(page)
    return 'stop'
  })
  queue.offer(1)
  void queue.flush()
  queue.offer(2)
  await queue.flush()
  await queue.retry()
  assert.deepEqual(calls, [1])
  queue.offer(3)
  await queue.finish()
  assert.deepEqual(calls, [1, 3])
})
