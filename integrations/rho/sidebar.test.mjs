import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createSidebar } from './sidebar.mjs'

function reply(items, page = 0, has_more = false) {
  return { content: [{ type: 'text', text: JSON.stringify({ items, page, has_more }) }] }
}

test('browse and expand locally, page with the current query, reset on search', async () => {
  const calls = []
  const panel = createSidebar(async request => {
    calls.push(request)
    const { page, query } = request.arguments
    return reply(query ? [{ id: String(page), detail: { agent: 'rho' } }] : [], page, page === 0 && !!query)
  })
  await panel.setProject('/a')
  assert.equal(panel.state.status, 'empty')
  await panel.search('test')
  panel.toggle('0')
  assert.equal(panel.state.expanded, '0')
  assert.equal(calls.length, 2)
  await panel.next()
  assert.equal(panel.state.expanded, undefined)
  assert.deepEqual(calls[2], {
    name: 'search_memory',
    arguments: { project_path: '/a', query: 'test', page: 1, view: 'sidebar' }
  })
  await panel.next()
  assert.equal(calls.length, 3)
  await panel.previous()
  assert.equal(panel.state.page, 0)
})

test('project change clears old rows immediately and ignores stale responses and errors', async () => {
  const pending = []
  const panel = createSidebar(() => new Promise((resolve, reject) => pending.push({ resolve, reject })))
  const initial = panel.setProject('/a')
  pending.shift().resolve(reply([{ id: 'a' }]))
  await initial
  panel.toggle('a')
  const second = panel.setProject('/b')
  assert.deepEqual(panel.state.items, [])
  assert.equal(panel.state.expanded, undefined)
  const third = panel.search('slow')
  const latest = panel.setProject('/c')
  pending[2].resolve(reply([{ id: 'c' }]))
  await latest
  pending[0].resolve(reply([{ id: 'b' }]))
  pending[1].reject(new Error('offline'))
  await Promise.all([second, third])
  assert.deepEqual(panel.state.items, [{ id: 'c' }])
  await panel.setProject(null)
  assert.equal(panel.state.status, 'idle')
  assert.deepEqual(panel.state.items, [])
})

test('transport and MCP errors are distinct from empty results', async () => {
  const panel = createSidebar(async ({ arguments: args }) => {
    if (!args.query) throw new Error('offline')
    return { isError: true, ...reply([]) }
  })
  await panel.setProject('/a')
  assert.equal(panel.state.status, 'unavailable')
  await panel.search('again')
  assert.equal(panel.state.status, 'unavailable')
})

test('reject malformed MCP content before showing sidebar rows', async () => {
  const { text } = reply([{ id: 'a' }]).content[0]
  for (const content of [
    [{ type: 'image', text }],
    [{ text }],
    [{ type: 'text', text: [text] }],
    { 0: { type: 'text', text } }
  ]) {
    const panel = createSidebar(() => ({ content }))
    await panel.setProject('/demo')
    assert.equal(panel.state.status, 'unavailable')
    assert.deepEqual(panel.state.items, [])
  }
})

test('reject malformed pages before expanding rows or requesting the next page', async () => {
  for (const response of [
    reply([{ id: 'valid' }, null]),
    reply([{ id: 1 }]),
    reply([{ id: '  ' }]),
    reply([{ id: 'a' }], 0, 'false'),
    reply(Array.from({ length: 11 }, (_, i) => ({ id: String(i) })))
  ]) {
    let calls = 0
    const panel = createSidebar(() => {
      calls++
      return response
    })
    await panel.setProject('/demo')
    assert.equal(panel.state.status, 'unavailable')
    assert.deepEqual(panel.state.items, [])
    panel.toggle('valid')
    await panel.next()
    assert.equal(panel.state.expanded, undefined)
    assert.equal(calls, 1)
  }
})

test('a reply with the wrong page clears the rows, and a new search recovers', async () => {
  const replies = [
    reply([{ id: 'first' }], 0, true),
    reply([{ id: 'first' }], 0, true),
    reply([{ id: 'found' }])
  ]
  const calls = []
  const panel = createSidebar(async request => {
    calls.push(request.arguments)
    return replies[calls.length - 1]
  })
  await panel.setProject('/demo')
  panel.toggle('first')
  assert.equal(panel.state.expanded, 'first')

  await panel.next()
  assert.equal(calls[1].page, 1)
  assert.equal(panel.state.status, 'unavailable')
  assert.deepEqual(panel.state.items, [])
  assert.equal(panel.state.expanded, undefined)
  await panel.next()
  assert.equal(calls.length, 2)

  await panel.search('again')
  assert.deepEqual(calls[2], { project_path: '/demo', query: 'again', view: 'sidebar', page: 0 })
  assert.equal(panel.state.status, 'ready')
  assert.deepEqual(panel.state.items, [{ id: 'found' }])
})

test('the last supported page cannot request page 10 even when the server reports more', async () => {
  const pages = []
  const panel = createSidebar(async ({ arguments: { page } }) => {
    pages.push(page)
    if (page > 9) throw new Error('Unsupported sidebar page')
    return reply([{ id: String(page) }], page, true)
  })
  await panel.setProject('/demo')
  for (let page = 1; page <= 9; page++) {
    await panel.next()
    assert.equal(panel.state.page, page)
  }
  assert.equal(panel.state.hasMore, false)
  const last = panel.state
  await panel.next()
  assert.equal(panel.state, last)
  assert.deepEqual(panel.state.items, [{ id: '9' }])
  assert.deepEqual(pages, Array.from({ length: 10 }, (_, i) => i))
  await panel.previous()
  assert.equal(panel.state.page, 8)
  assert.equal(panel.state.hasMore, true)
  assert.deepEqual(panel.state.items, [{ id: '8' }])
  assert.equal(pages.at(-1), 8)
})
