// One preview per selection. Only the selected string crosses this boundary.
export function previewSelection(selection, project, callTool) {
  if (typeof selection !== 'string' || !selection.trim()) throw new Error('Select text first')
  if (typeof project !== 'string' || !project.trim()) throw new Error('Select a project first')

  let text = selection
  let status = 'editing'

  function cancel() {
    if (status !== 'editing') return
    text = ''
    status = 'cancelled'
  }

  return Object.freeze({
    project,
    get text() { return text },
    get status() { return status },
    edit(value) {
      if (status === 'editing' && typeof value === 'string') text = value
    },
    cancel,
    async confirm(activeProject) {
      if (status !== 'editing') return false
      if (activeProject !== project) {
        cancel()
        return false
      }
      if (!text.trim()) return false

      // Lock before dispatch. A lost reply does not mean the write failed.
      status = 'saving'
      try {
        const result = await callTool({
          name: 'remember',
          arguments: { text, project_path: project, cwd: project }
        })
        const receipt = result?.content?.[0]
        const ok = !result?.isError && receipt?.type === 'text' && /^Saved as memory #\d+\./.test(receipt.text)
        status = ok ? 'saved' : 'unconfirmed'
        return ok
      } catch {
        status = 'unconfirmed'
        return false
      } finally {
        text = ''
      }
    }
  })
}
