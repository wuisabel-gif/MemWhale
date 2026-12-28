import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, realpathSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { test } from 'node:test'
import { previewSelection } from './selection.mjs'

const saved = { content: [{ type: 'text', text: 'Saved as memory #1.' }] }

test('empty input, cleared edits, cancellation and project changes never call remember', async () => {
  let calls = 0
  const preview = text => previewSelection(text, '/demo', () => { calls++ })
  assert.throws(() => preview(' \n '))
  assert.throws(() => previewSelection('text', '', () => {}))
  const draft = preview('one line')
  draft.edit('  ')
  assert.equal(await draft.confirm('/demo'), false)
  draft.edit('another line')
  draft.cancel()
  assert.equal(await draft.confirm('/demo'), false)
  assert.equal(draft.text, '')
  const stale = preview('old')
  assert.equal(await stale.confirm('/other'), false)
  assert.equal(await stale.confirm('/demo'), false)
  assert.equal(calls, 0)
})

test('only the edited snapshot can leave the preview, even on double click', async () => {
  let finish
  const calls = []
  const draft = previewSelection('old', '/demo', request => {
    calls.push(request)
    return new Promise(resolve => { finish = resolve })
  })
  assert.equal(draft.project, '/demo')
  draft.edit('new\nline')
  const first = draft.confirm('/demo')
  assert.equal(draft.status, 'saving')
  draft.edit('too late')
  draft.cancel()
  assert.equal(await draft.confirm('/demo'), false)
  finish(saved)
  assert.equal(await first, true)
  assert.equal(draft.status, 'saved')
  assert.equal(await draft.confirm('/demo'), false)
  assert.deepEqual(calls, [{ name: 'remember', arguments: {
    text: 'new\nline', project_path: '/demo', cwd: '/demo'
  } }])
})

test('a failed or uncertain save is never replayed automatically', async () => {
  for (const result of [{ isError: true }, null, {}]) {
    let calls = 0
    const draft = previewSelection('selected', '/demo', async () => {
      calls++
      if (!result) throw new Error('lost response')
      return result
    })
    assert.equal(await draft.confirm('/demo'), false)
    assert.equal(draft.status, 'unconfirmed')
    assert.equal(await draft.confirm('/demo'), false)
    assert.equal(calls, 1)
  }
})

test('a receipt that only looks like a save stays unconfirmed', async () => {
  const text = saved.content[0].text
  for (const result of [
    { ...saved, isError: true },
    { ...saved, isError: 0 },
    { content: { 0: { type: 'text', text } } },
    { content: [{ type: 'text', text: [text] }] },
    { content: [{ type: 'text', text: 'Saved as memory #0.' }] },
    { content: [{ type: 'text', text: 'Saved as memory #1.failed' }] },
    { content: [...saved.content, { type: 'text', text: 'Write failed' }] },
    { content: [{ type: 'resource', text }] },
    { content: [{ type: 'image', data: text }] },
    { content: [{ type: 'text', text: 'Saved as memory #.' }] },
    { content: [{ type: 'text', text: 'Saved as memory #one.' }] },
    { content: [{ type: 'text', text: 'Saved as memory #-1.' }] },
    { content: [{ type: 'text', text: `Not stored. ${text}` }] }
  ]) {
    let calls = 0
    const draft = previewSelection('selected', '/demo', async () => { calls++; return result })
    assert.equal(await draft.confirm('/demo'), false, JSON.stringify(result))
    assert.equal(draft.status, 'unconfirmed')
    assert.equal(draft.text, '')
    draft.edit('again')
    assert.equal(draft.text, '')
    assert.equal(await draft.confirm('/demo'), false)
    assert.equal(calls, 1)
  }
})

test('local stdio saves only the confirmed excerpt with Rho attribution', {
  skip: !process.env.MW_MCP_BIN
}, async t => {
  const { DatabaseSync } = await import('node:sqlite')
  const project = realpathSync(mkdtempSync(join(tmpdir(), 'rho-selection-')))
  t.after(() => rmSync(project, { recursive: true, force: true }))
  const conversation = 'private before\nselected line\nprivate after'
  const draft = previewSelection(conversation.split('\n')[1], project, params => {
    const messages = [
      { id: 1, method: 'initialize', params: {
        protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'rho', version: '1' }
      } },
      { method: 'notifications/initialized' },
      { id: 2, method: 'tools/call', params }
    ]
    const result = spawnSync(resolve(process.env.MW_MCP_BIN), [], {
      cwd: project, encoding: 'utf8',
      env: { ...process.env, HOME: project, MEMORYWHALE_DATA_DIR: project },
      input: messages.map(m => JSON.stringify({ jsonrpc: '2.0', ...m })).join('\n') + '\n'
    })
    assert.equal(result.status, 0)
    return result.stdout.trim().split('\n').map(line => JSON.parse(line)).find(m => m.id === 2).result
  })
  draft.edit(draft.text + '\nreviewed')
  assert.equal(await draft.confirm(project), true)
  assert.equal(await draft.confirm(project), false)
  const db = new DatabaseSync(join(project, 'memorywhale.sqlite3'), { readOnly: true })
  try {
    const rows = db.prepare('SELECT label, cwd, author_kind, author_name FROM bookmarks').all()
    assert.deepEqual(rows.map(row => ({ ...row })), [{
      label: 'selected line\nreviewed', cwd: project, author_kind: 'agent', author_name: 'rho'
    }])
  } finally {
    db.close()
  }
})
