// Both controllers request the sidebar view as JSON in the first MCP text block.
export function readSidebarResponse(response) {
  const block = Array.isArray(response?.content) ? response.content[0] : undefined
  if (response?.isError || block?.type !== 'text' || typeof block.text !== 'string') {
    throw new Error('Invalid sidebar response')
  }
  return JSON.parse(block.text)
}
