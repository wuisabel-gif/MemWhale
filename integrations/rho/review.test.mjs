import assert from 'node:assert/strict'
import { mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import test from 'node:test'
import { reviewMemory } from './review.mjs'

const project = '/demo'
const current = () => project
const rows = [
  { id: 'note:1', snippet: 'first', detail: { reasons: ['private'] } },
  { id: 'note:2', snippet: 'second' }
]
const read = async () => ({ page: 0, items: rows })

test('only the displayed selection leaves the review, once', async () => {
  const sent = []
  const review = await reviewMemory(current, text => sent.push(text), { read })
  review.include('note:2', false)
  const approved = review.text
  assert.equal(approved, '[{"id":"note:1","snippet":"first"}]')
  assert.throws(() => review.include('note:3', true))
  assert.deepEqual(await Promise.all([review.confirm(), review.confirm()]), [true, false])
  assert.deepEqual(sent, [approved])
  assert.equal(review.text, '')
})

test('empty, cancelled, expired and switched reviews never send', async () => {
  for (const action of ['empty', 'cancel', 'expire', 'switch']) {
    let clock = 0
    let path = project
    const review = await reviewMemory(() => path, assert.fail, { read, now: () => clock })
    if (action === 'empty') for (const row of rows) review.include(row.id, false)
    if (action === 'cancel') review.cancel()
    if (action === 'expire') clock += 60_000
    if (action === 'switch') path = '/other'
    assert.equal(await review.confirm(), false)
    assert.equal(review.text, '')
  }
})

test('cancellation or expiry while rechecking prevents delivery', async () => {
  for (const cancel of [true, false]) {
    let clock = 0
    let review
    review = await reviewMemory(current, assert.fail, {
      now: () => clock,
      read: async () => {
        if (review) {
          if (cancel) review.cancel()
          else clock += 60_000
        }
        return read()
      }
    })
    assert.equal(await review.confirm(), false)
  }
})

test('private failures and malformed previews are not forwarded', async () => {
  for (const result of [
    null,
    { page: 0, items: [...rows, rows[0]] },
    { page: 0, items: [{}] },
    { page: 0, items: [{ id: '  ', snippet: 'private' }] }
  ]) {
    await assert.rejects(reviewMemory(current, assert.fail, { read: () => result }), /^Error: Preview unavailable$/)
  }
  const rejected = await reviewMemory(current, () => false, { read })
  assert.equal(await rejected.confirm(), false)
  let calls = 0
  const failed = await reviewMemory(current, assert.fail, { read: () => {
    if (++calls > 1) throw new Error('private child output')
    return read()
  } })
  await assert.rejects(failed.confirm(), /^Error: Preview unavailable$/)
  assert.equal(failed.text, '')
  const review = await reviewMemory(current, () => { throw new Error('private payload') }, { read })
  await assert.rejects(review.confirm(), /^Error: Delivery unconfirmed$/)
  assert.equal(await review.confirm(), false)
})

test('reordering while rechecking discards the review without sending', async () => {
  let calls = 0
  let delivered = 0
  const review = await reviewMemory(current, () => { delivered++ }, {
    read: async () => ({ page: 0, items: ++calls === 1 ? rows : [...rows].reverse() })
  })
  assert.equal(await review.confirm(), false)
  assert.equal(delivered, 0)
  assert.equal(review.text, '')
  assert.deepEqual(review.items, [])
  assert.equal(await review.confirm(), false)
  assert.equal(calls, 2)
  assert.equal(delivered, 0)
  assert.deepEqual(rows.map(row => row.id), ['note:1', 'note:2'])
})

test('real mw preview excludes hidden notes and refuses edited or retired selections', {
  skip: !process.env.MW_BIN
}, async t => {
  const { DatabaseSync } = await import('node:sqlite')
  const home = realpathSync(mkdtempSync(join(tmpdir(), 'rho-review-')))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  const options = { bin: resolve(process.env.MW_BIN), env: { ...process.env, HOME: home, MEMORYWHALE_DATA_DIR: home } }
  const sent = []
  const open = () => reviewMemory(() => home, text => sent.push(text), options)
  assert.equal(await (await open()).confirm(), false)
  const db = new DatabaseSync(join(home, 'memorywhale.sqlite3'))
  t.after(() => db.close())
  const add = db.prepare("INSERT INTO bookmarks(label,cwd,created_at,approved) VALUES (?,?,'2026-12-01T00:00:00Z',?)")
  add.run('hidden', home, 0)
  add.run('visible', home, 1)
  add.run('outside', tmpdir(), 1)
  const original = await open()
  assert.deepEqual(original.items.map(item => item.snippet), ['visible'])
  db.exec("UPDATE bookmarks SET label='edited' WHERE label='visible'")
  assert.equal(await original.confirm(), false)
  const approved = await open()
  const text = approved.text
  assert.equal(await approved.confirm(), true)
  const retired = await open()
  db.exec("UPDATE bookmarks SET approved=0 WHERE label='edited'")
  assert.equal(await retired.confirm(), false)
  assert.deepEqual(sent, [text])
  assert.match(text, /edited/)
  assert.doesNotMatch(text, /hidden|outside/)
})
