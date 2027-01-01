import { readSidebarResponse } from './sidebar-response.mjs'

// The MCP sidebar_page contract accepts pages 0 through 9.
const MAX_SIDEBAR_PAGE = 9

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
      const result = readSidebarResponse(response)
      if (result?.page !== page || !Array.isArray(result.items) || result.items.length > 10 ||
          typeof result.has_more !== 'boolean' ||
          result.items.some(item => typeof item?.id !== 'string' || !item.id.trim())) {
        throw new Error('Unexpected page')
      }
      state = { ...state, items: result.items, hasMore: page < MAX_SIDEBAR_PAGE && result.has_more, status: result.items.length ? 'ready' : 'empty' }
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
