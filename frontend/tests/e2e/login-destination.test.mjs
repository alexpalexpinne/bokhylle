import assert from 'node:assert/strict'
import test from 'node:test'
import { loginDestination } from '../../src/auth/loginDestination.ts'

test('login restores a local destination, without copying other history state', () => {
  const route = { pathname: '/library', search: '?scope=user-3&q=North%20Sea', hash: '#shelf' }
  assert.deepEqual(loginDestination({ from: { ...route, state: { secret: 1234 } } }), route)
  for (const pathname of ['//example.org', '/\\example.org', 'https://example.org', '/..//example.org', '/login', 'javascript:alert(1)', '/book#bad']) {
    assert.equal(loginDestination({ from: { pathname } }), '/')
  }
  assert.equal(loginDestination({ from: { pathname: '/library', search: 'https://example.org' } }), '/')
})
