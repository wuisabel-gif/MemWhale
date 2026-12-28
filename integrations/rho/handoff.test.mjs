import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import test from 'node:test'
import { createHandoff } from './handoff.mjs'

const row = (id, snippet, agent = 'claude') => ({
  id, snippet, date: '2026-11-15T00:00:00Z', source: 'note', detail: { agent, reasons: ['private'] }
})
const reply = (items, page = 0, has_more = false) => ({
  content: [{ type: 'text', text: JSON.stringify({ page, items, has_more }) }]
})

test('collapse equal excerpts across pages and export only checked rows', async () => {
  const picker = createHandoff(async ({ arguments: args }) => {
    assert.equal(args.project_path, '/demo')
    assert.equal(args.query, 'SDK')
    assert.equal(args.view, 'sidebar')
    return args.page ? reply([row('c', 'SDK', 'cursor'), row('d', 'other')], 1)
      : reply([row('a', 'SDK'), row('b', 'private', 'codex')], 0, true)
  })
  await picker.search('/demo', 'SDK')
  assert.equal(picker.items.length, 3)
  assert.deepEqual(picker.items[0].origins.map(o => o.agent), ['claude', 'cursor'])
  assert.deepEqual(picker.selected('/demo'), [])
  picker.select('a', true)
  const selected = picker.selected('/demo')
  assert.equal(selected.length, 1)
  assert.equal(selected[0].snippet, 'SDK')
  assert.ok(!JSON.stringify(selected).includes('private'))
  assert.throws(() => picker.selected('/other'))
  picker.select('a', false)
  assert.deepEqual(picker.selected('/demo'), [])
})

test('keep the first result when a handoff ID repeats across pages', async () => {
  const pages = []
  const picker = createHandoff(async ({ arguments: args }) => {
    pages.push(args.page)
    return args.page === 0
      ? reply([row('dup', 'first snippet', 'claude')], 0, true)
      : reply([row('dup', 'later snippet', 'cursor'), row('other', 'distinct snippet', 'codex')], 1, false)
  })
  await picker.search('/demo', 'repeat')
  assert.deepEqual(pages, [0, 1])
  assert.equal(picker.items.length, 2)
  assert.ok(!JSON.stringify(picker.items).includes('later snippet'))
  assert.equal(picker.items[0].id, 'dup')
  assert.equal(picker.items[0].snippet, 'first snippet')
  assert.deepEqual(picker.items[0].origins.map(o => o.agent), ['claude'])
  assert.equal(picker.items[1].id, 'other')
  assert.equal(picker.items[1].snippet, 'distinct snippet')
  assert.deepEqual(picker.items[1].origins.map(o => o.agent), ['codex'])
  picker.select('dup', true)
  const onlyDup = picker.selected('/demo')
  assert.equal(onlyDup.length, 1)
  assert.equal(onlyDup[0].id, 'dup')
  assert.equal(onlyDup[0].snippet, 'first snippet')
  assert.deepEqual(onlyDup[0].origins.map(o => o.agent), ['claude'])
  assert.ok(!JSON.stringify(onlyDup).includes('later snippet'))
  picker.select('other', true)
  const both = picker.selected('/demo')
  assert.deepEqual(both.map(item => [item.id, item.snippet]), [
    ['dup', 'first snippet'],
    ['other', 'distinct snippet']
  ])
  assert.ok(!JSON.stringify(both).includes('later snippet'))
})

test('changing project invalidates the selection and late results', async () => {
  let finish
  const picker = createHandoff(({ arguments: args }) => args.query === 'slow'
    ? new Promise(resolve => { finish = resolve }) : reply([row('a', args.project_path)]))
  await picker.search('/one')
  picker.select('a', true)
  const pending = picker.search('/one', 'slow')
  assert.deepEqual(picker.items, [])
  await picker.search('/two')
  finish(reply([row('a', 'stale')]))
  await pending
  assert.deepEqual(picker.selected('/two'), [])
  assert.equal(picker.items[0].snippet, '/two')
  picker.clear()
  assert.throws(() => picker.select('a', true))
})

test('clearing while a later page is loading leaves nothing to select or export', async () => {
  let finish
  let started
  const secondPage = new Promise(resolve => { started = resolve })
  let calls = 0
  const picker = createHandoff(({ arguments: { page, query } }) => {
    calls++
    if (query !== 'paged') return reply([row('old', 'kept earlier')])
    if (page === 0) return reply([row('a', 'first page')], 0, true)
    if (page > 1) return reply([], page)
    started()
    return new Promise(resolve => { finish = resolve })
  })
  await picker.search('/demo')
  picker.select('old', true)
  assert.equal(picker.selected('/demo').length, 1)
  const pending = picker.search('/demo', 'paged')
  await secondPage
  picker.clear()
  finish(reply([row('b', 'second page')], 1, true))
  await pending
  assert.deepEqual(picker.items, [])
  assert.throws(() => picker.selected('/demo'))
  for (const id of ['old', 'a', 'b']) assert.throws(() => picker.select(id, true))
  assert.equal(calls, 3)
})

test('reject invalid scope, failed pages and a mismatched producer', async () => {
  for (const result of [reply([row('a', 'x')]), { isError: true }, reply([], 3), reply([{}])]) {
    const picker = createHandoff(() => result)
    await assert.rejects(picker.search('', '', 'codex'))
    await assert.rejects(picker.search('/demo', '', 'codex'))
    assert.deepEqual(picker.items, [])
  }
})

test('do not expose a partial page or reuse a selection on refresh', async () => {
  let fail = false
  const picker = createHandoff(({ arguments: { page } }) =>
    page ? { isError: true } : reply([row('a', 'visible')], 0, fail))
  await picker.search('/one')
  picker.items[0].snippet = 'edited'
  picker.select('a', true)
  assert.equal(picker.selected('/one')[0].snippet, 'visible')
  fail = true
  await assert.rejects(picker.search('/one'))
  assert.deepEqual(picker.items, [])
  assert.throws(() => picker.selected('/one'))
})

test('stop after pages 0 through 9 when every page advertises more results', async () => {
  const pages = []
  const picker = createHandoff(async ({ arguments: { page } }) => {
    if (pages.length >= 10) throw new Error(`Unexpected search call for page ${page}`)
    pages.push(page)
    return reply([row(`p${page}`, `page ${page}`)], page, true)
  })
  await picker.search('/demo')
  assert.deepEqual(pages, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9])
  assert.equal(picker.items.length, 10)
  picker.select('p9', true)
  const selected = picker.selected('/demo')
  assert.equal(selected.length, 1)
  assert.equal(selected[0].id, 'p9')
  assert.equal(selected[0].snippet, 'page 9')
})

test('keep selections independent of edits to returned data', async () => {
  const picker = createHandoff(() => reply([row('a', 'visible')]))
  const expected = [{
    id: 'a',
    snippet: 'visible',
    origins: [{ agent: 'claude', date: '2026-11-15T00:00:00Z', source: 'note' }]
  }]
  await picker.search('/demo')
  picker.select('a', true)
  const items = picker.items
  items[0].id = 'other'
  items[0].snippet = 'edited'
  items[0].origins[0].agent = 'codex'
  items[0].origins[0].date = '2026-12-01T00:00:00Z'
  items[0].origins[0].source = 'edited-source'
  items[0].origins.push({ agent: 'cursor', date: '2026-12-02T00:00:00Z', source: 'extra' })
  items.push({ id: 'b', snippet: 'extra', origins: [] })
  const selected = picker.selected('/demo')
  assert.deepEqual(selected, expected)
  assert.deepEqual(picker.items, expected)
  selected[0].id = 'changed'
  selected[0].snippet = 'changed-snippet'
  selected[0].origins[0].agent = 'cursor'
  selected[0].origins[0].date = '2026-12-03T00:00:00Z'
  selected[0].origins[0].source = 'changed-source'
  selected[0].origins.push({ agent: 'codex', date: '2026-12-04T00:00:00Z', source: 'extra' })
  selected.pop()
  assert.deepEqual(picker.selected('/demo'), expected)
  assert.deepEqual(picker.items, expected)
})

test('local MCP filters two projects and three agents before selection', {
  skip: !process.env.MW_MCP_BIN
}, async t => {
  const { DatabaseSync } = await import('node:sqlite')
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'rho-handoff-')))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const project = join(root, 'one')
  const other = join(root, 'two')
  mkdirSync(project)
  mkdirSync(other)
  function callTool(params) {
    const messages = [
      { id: 1, method: 'initialize', params: {
        protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'rho', version: '1' }
      } },
      { method: 'notifications/initialized' },
      { id: 2, method: 'tools/call', params }
    ]
    const result = spawnSync(resolve(process.env.MW_MCP_BIN), [], {
      cwd: project, encoding: 'utf8', env: { ...process.env, HOME: root, MEMORYWHALE_DATA_DIR: root },
      input: messages.map(m => JSON.stringify({ jsonrpc: '2.0', ...m })).join('\n') + '\n'
    })
    assert.equal(result.status, 0)
    return result.stdout.trim().split('\n').map(line => JSON.parse(line)).find(m => m.id === 2).result
  }
  const picker = createHandoff(callTool)
  await picker.search(project)
  const db = new DatabaseSync(join(root, 'memorywhale.sqlite3'))
  try {
    const add = db.prepare(`INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at,agent)
      VALUES (?, '[]', ?, 0, '2026-11-15T00:00:00Z', ?)`)
    for (const agent of ['claude', 'codex', 'cursor']) {
      add.run('quasar shared', project, agent)
      add.run('quasar excluded', other, agent)
    }
    add.run('quasar private', project, 'cursor')
  } finally {
    db.close()
  }
  for (const agent of ['claude', 'codex', 'cursor']) {
    await picker.search(project, 'quasar', agent)
    assert.equal(picker.items.length, agent === 'cursor' ? 2 : 1)
    const hit = picker.items.find(item => item.snippet.includes('shared'))
    assert.equal(hit.origins[0].agent, agent)
    assert.match(hit.origins[0].date, /^2026-11-15T/)
    picker.select(hit.id, true)
    assert.doesNotMatch(JSON.stringify(picker.selected(project)), /private|excluded/)
  }
  await picker.search(project, 'quasar')
  assert.equal(picker.items.length, 2)
  assert.equal(picker.items.find(item => item.snippet.includes('shared')).origins.length, 3)
})

test('reject a non-text second page even when it carries valid JSON', async () => {
  const picker = createHandoff(({ arguments: { page } }) => {
    if (!page) return reply([row('a', 'first')], 0, true)
    const response = reply([row('b', 'second')], 1)
    response.content[0].type = 'resource'
    return response
  })
  await assert.rejects(picker.search('/demo'), /Memory search unavailable/)
  assert.deepEqual(picker.items, [])
  assert.throws(() => picker.selected('/demo'))
})
