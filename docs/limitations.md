# Limitations

- Secret scrubbing recognizes common patterns but cannot guarantee that all
  sensitive output is removed.
- MCP access does not automatically capture ordinary terminal or agent
  execution.
- Client integrations differ in automatic capture and memory-use guidance.
- A remembered lesson may become stale as environments and dependencies change.
- On native Windows, `mw` records a session when you start it, but
  `mw global on` wires per-command PowerShell capture rather than recording
  every new terminal as a session. Full-screen programs leave noisy cleaned
  transcripts there.
- On native Windows, the Codex, Gemini CLI, and Cursor capture hooks were
  tested through PowerShell 5.1 but not in a live session of each client, and
  the Claude Code hook needs Git Bash.
- MemoryWhale is local-first and does not silently synchronize between machines.

Use the [integration matrix](../integrations/README.md) for client-specific
capabilities and the [security guide](SECURITY.md) for the local threat model.
