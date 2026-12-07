# Move memory between machines

MemoryWhale is local-first. Each machine keeps its own SQLite database, and
nothing syncs automatically in the background. When you move memory with
`mw push`, `mw pull`, or `mw import`, MemoryWhale merges new records into the
destination store and skips records that are already there. It never
replaces a store.

## A two-machine workflow

Suppose you work on a laptop and a server named `server` in `~/.ssh/config`,
and both run the same version of MemoryWhale.

Back up your store before transferring anything:

```bash
mw snapshot ~/memorywhale-backup.sqlite3
```

```text
mw: wrote a snapshot of this store to /home/you/memorywhale-backup.sqlite3
```

Pull new records from the server into your laptop store:

```bash
mw pull server
```

```text
mw: asking server for a snapshot of its store …
mw: copying server:/tmp/mw-pull-20261206-025113.sqlite3 …
mw: imported 1 new command run(s) and 0 new session(s) from /tmp/mw-pull-20261206-025113.sqlite3
```

`mw pull` asks the remote machine to write a clean snapshot, copies that
snapshot instead of touching the live database, imports it locally, and
deletes the temporary snapshot on both machines.

Push records from your laptop to the server:

```bash
mw push server
```

```text
mw: copying snapshot to server:/tmp/mw-push-20261206-025114.sqlite3 …
mw: running `mw import` on server …
mw: imported 1 new command run(s) and 0 new session(s) from /tmp/mw-push-20261206-025114.sqlite3
mw: pushed memory to server.
```

You can also export and import files manually when SSH is not available:

```bash
mw export
```

```bash
mw import ~/memorywhale-backup.sqlite3
```

## Version checks

Both machines should run the same version of MemoryWhale.

- When you run `mw push <host>`, MemoryWhale runs `mw --version` on `<host>`
  before copying anything. If `<host>` runs an older version (or `mw` is missing
  from its `PATH`), `mw push` exits with a message telling you to upgrade
  `<host>` first and sends nothing.
- When you run `mw pull <host>`, MemoryWhale runs `mw snapshot` on `<host>`. If
  `<host>` is older and has no `mw snapshot` command, pull stops and suggests
  upgrading `<host>` or passing the remote file path explicitly with
  `mw pull <host> <path-to-its-memorywhale.sqlite3>`.
- When you run `mw import <file>`, MemoryWhale checks the store format version
  and refuses a store written by a newer version, importing nothing.

## What does not travel yet

`mw push`, `mw pull`, and `mw import` move the terminal-memory store (recorded
commands, sessions, notes, retrieval feedback, and `mw link` edges). Because they move
the whole store, review what is recorded before pushing to a shared machine.

Knowledge memory (`mw knowledge`) and recipes are not moved by `push`, `pull`,
or `import` yet. Keep your own backups of the local data directory if you
rely on them across machines.

## Search or view without copying

To search another machine over SSH without copying its store:

```bash
mw search --on server "linker error"
```

Results print under the remote host name, and result ids belong to that
machine's store rather than your local database.

To inspect a machine's dashboard read-only across your local network, serve it
with a bearer token:

```bash
mw-serve --lan --token YOUR_SECRET_TOKEN
```

See the [CLI reference](../reference/cli.md) for all flags on `mw`, `mw-serve`,
and remote search, and the [storage reference](../reference/storage.md) for data
file locations.
