import test from 'node:test'
import assert from 'node:assert/strict'
import { parseLibraryView, libraryParams, initial } from '../../src/pages/library/view.ts'

const admin = { isChild: false, isAdmin: true, canBrowseChild: true }
const adult = { isChild: false, isAdmin: false, canBrowseChild: false }

test('library links retain the complete intended view and support Unicode initials', () => {
  const params = new URLSearchParams('scope=user-3&mode=authors&category=books&sort=title&authors_letter=海&page=2&format=pdf&subject=Art+%26+music&q=Day%7Cnight&letter=é&missing=cover')
  const parsed = parseLibraryView(params, admin)
  assert.equal(parsed.member, 3)
  assert.equal(parsed.mine, false)
  assert.equal(parsed.letter, 'e')
  assert.equal(parsed.authorLetter, '海')
  assert.equal(parsed.subject, 'Art & music')
  assert.deepEqual(parseLibraryView(libraryParams(parsed), admin), parsed)
  assert.equal(initial('Åskväder'), 'a')
  assert.equal(initial('  Журнал'), 'ж')
})

test('child and member links cannot initialize an unauthorized profile scope', () => {
  for (const scope of ['user-3', 'user-0', 'user-1e9', 'user-9007199254740992']) {
    const params = new URLSearchParams(`scope=${scope}&page=1.5&missing=language`)
    const parsed = parseLibraryView(params, adult)
    assert.equal(parsed.mine, true)
    assert.equal(parsed.member, null)
    assert.equal(parsed.page, 1)
    assert.equal(parsed.missing, '')
  }
  const child = parseLibraryView(new URLSearchParams('scope=household&mode=authors&following=1'), { ...adult, isChild: true })
  assert.equal(child.mine, true)
  assert.equal(child.mode, 'books')
  assert.equal(child.followingOnly, false)
})
