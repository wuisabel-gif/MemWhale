# Move memory between machines

MemoryWhale is local-first and does not silently synchronize its database.
Use the documented export and import commands when moving selected memory:

```bash
mw export --help
mw import --help
```

Over SSH, `mw push <host>` sends this machine's memory to another and
`mw pull <host>` brings another machine's memory here. Both merge; neither
replaces a store. Keep the same MemoryWhale version on both machines: `push`
refuses to send to an older one, and `import` refuses a store from a newer
one. `mw snapshot <file>` writes a clean copy of a store that is in use.

Keep independent backups before transferring or replacing a database. Do not
copy a live SQLite database while another process is writing to it. Review
exports for secrets and proprietary output before moving them between trust
zones.

See the [CLI reference](../reference/cli.md) for exact options and the
[storage reference](../reference/storage.md) for data locations.
