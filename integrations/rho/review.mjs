import { execFile } from 'node:child_process'
import { promisify } from 'node:util'

const run = promisify(execFile)

async function localPage(project, { bin = 'mw', env }) {
  const args = { project_path: project, view: 'sidebar', query: '', page: 0 }
  const { stdout } = await run(bin, ['preview', 'search_memory', JSON.stringify(args)], {
    env, timeout: 10_000, maxBuffer: 256 * 1024, windowsHide: true
  })
  return JSON.parse(stdout)
}

async function snapshot(project, options) {
  try {
    const result = await (options.read ?? localPage)(project, options)
    if (result.page !== 0 || !Array.isArray(result.items) || result.items.length > 10) throw new Error()
    const seen = new Set()
    return result.items.map(({ id, snippet }) => {
      if (typeof id !== 'string' || !id.trim() || seen.has(id) ||
          typeof snippet !== 'string' || !snippet.trim()) throw new Error()
      seen.add(id)
      return { id, snippet }
    })
  } catch {
    // Child process errors can contain the full command and captured output.
    throw new Error('Preview unavailable')
  }
}

// One review per conversation. The host supplies the active workspace and
// a one-shot delivery function. Neither callback should log memory content.
export async function reviewMemory(activeProject, deliver, options = {}) {
  const project = activeProject()
  if (typeof project !== 'string' || !project.trim()) throw new Error('Select a project first')
  const now = options.now ?? Date.now
  const deadline = now() + 60_000
  let items = await snapshot(project, options)
  const chosen = new Set(items.map(item => item.id))
  let checking = false
  let closed = false

  function cancel() {
    closed = true
    chosen.clear()
    items = []
  }

  function valid() {
    if (!closed && (now() >= deadline || activeProject() !== project)) cancel()
    return !closed
  }

  function text() {
    return valid() && chosen.size ? JSON.stringify(items.filter(item => chosen.has(item.id))) : ''
  }

  return {
    get items() { return valid() ? structuredClone(items) : [] },
    get text() { return text() },
    cancel,
    include(id, enabled) {
      if (!valid() || checking || !items.some(item => item.id === id)) throw new Error('Review unavailable')
      if (enabled) chosen.add(id)
      else chosen.delete(id)
    },
    async confirm() {
      if (checking) return false
      const approved = text()
      if (!approved) {
        cancel()
        return false
      }
      checking = true
      try {
        const latest = await snapshot(project, options)
        if (!valid() || JSON.stringify(latest) !== JSON.stringify(items)) return false
      } finally {
        // Consume before dispatch, including failed or uncertain attempts.
        cancel()
      }
      try {
        return (await deliver(approved)) !== false
      } catch {
        throw new Error('Delivery unconfirmed')
      }
    }
  }
}
