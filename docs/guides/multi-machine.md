# Move memory between machines

MemoryWhale is local-first. Each machine keeps its own SQLite database, and
nothing syncs automatically in the background. When you move memory with
`mw push`, `mw pull`, or `mw import`, MemoryWhale merges new records into the
destination store and skips records that are already there. It never
replaces a store.

## Transfer one project

```sh
mw push teammate project:atlas --dry-run
mw push teammate project:atlas
mw pull teammate project:atlas
```

A final `--dry-run` lists the outgoing tables and counts without starting SSH
or SCP. The project preview also lists source IDs for commands, sessions,
bookmarks and knowledge. It excludes their contents from the display.
For the whole database use `mw push teammate --dry-run`. This inventory is a
point-in-time view. A subsequent push reads the store again and the receiver
can skip duplicates.

**Check the sender before sharing.** Older clients can ignore extra push
arguments and send the entire store. Confirm that `mw --help` lists both
`project:NAME` and `--dry-run` on the push line before using either option.
Use the updated CLI at both ends. The sender creates a fresh SQLite
transfer file with just the selected records. A failed remote project snapshot
stops the pull. Never substitute a full database path for a project selector.

Names are case-sensitive. Use up to 128 letters, numbers, dots, hyphens or
underscores. Tag command notes and bookmark labels with a standalone
`project:atlas` word. Sessions can also use the project column. Conflicting
tags, untagged rows and similar names such as `project:atlas-old` stay out.
A tagged command includes its output. A tagged session includes its transcript.
Check these for sensitive content before sharing.

Only approved active bookmarks without expiry and internal approved or archived
project knowledge qualify. Global and private knowledge, source excerpts,
feedback, links, GitHub snapshots and unrelated tables are omitted. This is
a selective import bundle, not a restorable checkpoint. Without a selector,
the **entire database file** travels to the destination, even for tables the
importer does not merge. Use only trusted hosts and accounts.

## Rho UI SSH sessions

When Rho UI connects to a host, run `mw-mcp` on that host; do not launch a
local copy and do not add a cross-host SSH wrapper. The Rho daemon starts the
remote binary, so use `command -v mw-mcp` on the host and configure an absolute
path if the daemon's `PATH` does not include it.

Set `MW_MACHINE` to a stable Rho UI label when the hostname is unstable or does
not match the label. `MEMORYWHALE_EXPECT_MACHINE` or
`mw-mcp --expect-machine NAME` prevents a mismatched daemon from opening any
database. The CLI flag wins over the environment variable.

Call `stats` after connection and display `machine`, `workspace`, and `db`.
Stdio Rho sessions may receive one workspace root and use it as the default
`project_path`; current HTTP MCP deployments must pass `project_path`
explicitly. Wait for one valid root before making memory calls.
The [Rho integration guide](../../integrations/rho/README.md#rho-ui-over-ssh)
has an example `stats` request and response plus a manual two-host check. The
automated regression uses two local data directories and covers disconnect,
reconnect, and host switching; it is simulated, not a live Rho UI SSH run.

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
mw: sending whole store: 1 commands, 0 sessions, 0 notes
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

## Whole-store transfers and import limits

Without a selector, `mw push` and `mw pull` transfer the terminal-memory store (recorded
commands, sessions, notes, retrieval feedback, and `mw link` edges). Because they move
the whole store, review what is recorded before pushing to a shared machine.

The receiving importer does not merge recipes. Keep your own
backups of the local data directory if you rely on them across machines.

## Knowledge import from a whole store

`push`, `pull`, and `import` also carry knowledge memory (`mw knowledge`),
but only the statements you have made a decision about, and each arrives in
the state you put it in:

- a statement you **approved** arrives approved, so you do not review it twice
- a statement you **rejected** arrives rejected, so it is not proposed again
  on the other machine

The importer skips three kinds of data, including statements still waiting for review,
statements you kept **private** with `mw knowledge keep` or `add --private`
(the other machine may be shared), and anything that still looks like a
secret after masking. If both machines already hold the same statement, the
receiving machine's decision stands.

```text
mw: knowledge: 2 statement(s) arrived as decided there (1 approved, 1 rejected, 0 archived); 1 already here and left as they are. Private and undecided statements were not copied.
```

Without a project selector, the snapshot is the whole store file, so a
private statement is inside it while it is in transit; it is not merged, and
the copy is deleted afterward. A machine running MemoryWhale 0.37.0
or older ignores knowledge memory when it receives a push.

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

## Give an agent another machine's memory

An agent uses the memory of the machine it runs on. When you drive a session
on one computer from another (Claude Code Remote Control, an SSH session, a
robot you work on from your laptop), the memory on the machine in front of
you is out of its reach.

MCP servers talk over stdin and stdout, so the fix is to register the other
machine's `mw-mcp` through `ssh` as a second server. From the machine where
the agent runs, with an SSH key already set up for `laptop`:

```bash
mw integrate claude --on laptop
```

It reaches `laptop` with the key, finds `mw-mcp` there, and registers
`memorywhale-laptop` with the command `ssh laptop /home/you/.local/bin/mw-mcp`.
Run it again and nothing changes; `--revert` unregisters it. The same by hand,
or for a client that takes JSON:

```bash
claude mcp add memorywhale-laptop -- ssh laptop ~/.local/bin/mw-mcp
```

```json
{
  "mcpServers": {
    "memorywhale-laptop": {
      "command": "ssh",
      "args": ["laptop", "~/.local/bin/mw-mcp"]
    }
  }
}
```

The agent now has two memory servers, each named for its machine, and the
same six tools on each. `search_memory` on `memorywhale-laptop` answers from
the laptop's store, and `remember` on it writes a note there.

Four things to know:

- **Spell out the path.** A non-interactive `ssh` command does not read your
  shell startup files, so `~/.local/bin` is often not on `PATH` there. Use
  `~/.local/bin/mw-mcp`, or the path `command -v mw-mcp` prints on that
  machine when installed another way.
- **It needs a key, not a password.** The agent cannot type one. Check with
  `ssh -o BatchMode=yes laptop true` first.
- **Capture stays local.** Commands the agent runs are still recorded on the
  machine it runs on. To bring them home later, `mw pull` from the other
  side, or `mw push` to it.
- **Nothing is copied.** The store stays on the other machine; results are
  what you would see with `mw search --on laptop`, which does the same over
  SSH for a person at a prompt.

To bring the two stores together instead, use `mw pull` or `mw push`
(above); the agent then needs no second server.

See the [CLI reference](../reference/cli.md) for all flags on `mw`, `mw-serve`,
and remote search, and the [storage reference](../reference/storage.md) for data
file locations.
