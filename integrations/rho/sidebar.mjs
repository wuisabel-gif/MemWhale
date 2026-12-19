// Mock panel state. Inject a direct MCP tools/call client, never a chat client.
export function createSidebar(callTool) {
  let generation = 0
  let state = { status: 'idle', items: [] }

  async function load(project, query = '', page = 0) {
    const request = ++generation
    state = { project, query, page, items: [], status: project ? 'loading' : 'idle' }
    if (!project) return
    try {
      const response = await callTool({
        name: 'search_memory',
        arguments: { project_path: project, query, view: 'sidebar', page }
      })
      if (request !== generation) return
      if (response.isError) throw new Error('Search failed')
      const result = JSON.parse(response.content[0].text)
      if (result.page !== page || !Array.isArray(result.items)) throw new Error('Unexpected page')
      state = { ...state, items: result.items, hasMore: result.has_more, status: result.items.length ? 'ready' : 'empty' }
    } catch {
      if (request === generation) state = { ...state, status: 'unavailable' }
    }
  }

  return {
    get state() { return state },
    setProject: project => load(project),
    search: query => load(state.project, query),
    next: () => state.hasMore && load(state.project, state.query, state.page + 1),
    previous: () => state.page > 0 && load(state.project, state.query, state.page - 1),
    toggle(id) {
      if (state.items.some(item => item.id === id)) {
        state = { ...state, expanded: state.expanded === id ? undefined : id }
      }
    }
  }
}
