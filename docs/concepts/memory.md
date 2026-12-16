# Memory

MemoryWhale stores two related forms of developer memory:

- **Evidence:** observed commands, arguments, output, exit status, working
  directory, timestamps, and transcripts.
- **Lessons:** conclusions saved by a person or an agent, with provenance and
  review state where applicable. A lesson can be what fixed a failure, or how
  something is done in one repository: the test that must run before a push,
  the directory generated code goes in.

Local SQLite is the durable source of truth. Search indexes, views, graphs, and
agent responses are interfaces over that stored evidence; they should not erase
the distinction between an observed event and a later conclusion.

The lessons saved for one repository can be given to an agent before it
starts work, as a [project playbook](../reference/playbook.md). That is a
view of the same lessons, not another kind of memory.

See the [storage reference](../reference/storage.md) for locations and data
ownership.
