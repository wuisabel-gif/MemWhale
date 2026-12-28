import { readSidebarResponse } from './sidebar-response.mjs'

// Local picker for a direct MCP client. No chat call or persistence.
export function createHandoff(callTool) {
  let generation = 0
  let project
  let items = []
  const checked = new Set()

  function clear() {
    generation++
    project = undefined
    items = []
    checked.clear()
  }

  async function search(path, query = '', agent) {
    clear()
    const request = generation
    if (typeof path !== 'string' || !path.trim() || typeof query !== 'string' ||
        (agent !== undefined && (typeof agent !== 'string' || !agent.trim()))) {
      throw new Error('Invalid project, query or agent')
    }
    const groups = new Map()
    const seen = new Set()
    // Sidebar searches rank again per page. Keep the first occurrence of an ID.
    for (let page = 0; page < 10; page++) {
      const args = { project_path: path, view: 'sidebar', query, page }
      if (agent !== undefined) args.agent = agent
      let result
      try {
        const response = await callTool({ name: 'search_memory', arguments: args })
        result = readSidebarResponse(response)
      } catch {
        if (request !== generation) return
        throw new Error('Memory search unavailable')
      }
      if (request !== generation) return
      if (result?.page !== page || !Array.isArray(result.items) || result.items.length > 10 ||
          typeof result.has_more !== 'boolean') throw new Error('Invalid sidebar page')
      for (const row of result.items) {
        const producer = row?.detail?.agent
        if (![row?.id, row?.snippet, row?.date, row?.source, producer].every(s => typeof s === 'string' && s.trim()) ||
            (agent !== undefined && producer !== agent)) throw new Error('Invalid sidebar entry')
        if (seen.has(row.id)) continue
        seen.add(row.id)
        const { id, snippet, date, source } = row
        if (!groups.has(snippet)) groups.set(snippet, { id, snippet, origins: [] })
        groups.get(snippet).origins.push({ agent: producer, date, source })
      }
      if (!result.has_more) break
    }
    project = path
    items = [...groups.values()]
  }

  return {
    search,
    clear,
    get items() { return structuredClone(items) },
    select(id, enabled) {
      if (!items.some(item => item.id === id)) throw new Error('Unknown excerpt')
      if (enabled) checked.add(id)
      else checked.delete(id)
    },
    selected(activeProject) {
      if (!project || project !== activeProject) throw new Error('Review the current project first')
      return structuredClone(items.filter(item => checked.has(item.id)))
    }
  }
}
