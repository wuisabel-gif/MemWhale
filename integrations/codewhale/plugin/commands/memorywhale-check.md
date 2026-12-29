---
name: memorywhale-check
description: Explicitly check the reviewed MemoryWhale MCP connection; this does not enable capture or write memory.
---

Inspect the discovered MemoryWhale plugin server identity and call its `stats`
tool only after confirming the user intends to access the configured store.
Report these states separately:

- **Configured:** report `yes` only when the active Codewhale plugin/MCP
  configuration is visible; otherwise `unknown`.
- **Connected:** report `yes` only when this `stats` call succeeds; report
  `no` on a connection/tool error.
- **Capture-enabled:** report `yes` or `no` only when the active state of the
  separate `memorywhale-capture` plugin is visible; otherwise `unknown`.

Configuration does not prove connectivity, and connectivity does not prove
capture is enabled. Report the selected store and returned counters when
available. Numeric-exit error counts do not include every tool failure whose
exit is unknown.

Do not save a note, execute shell commands, connect an unrelated memory server,
enable capture, or change plugin trust/enablement. Checking is read-only. Keep
Codewhale native memory distinct.
