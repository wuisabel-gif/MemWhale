# Debug with previous evidence

Start with the exact current failure, then search for evidence that matches it:

```bash
mw context --last-error
mw search "distinctive error text"
mw git-fix
```

When a fix works, preserve the conclusion without replacing the original
evidence:

```bash
mw remember "the build needed PKG_CONFIG_PATH set to /opt/example/lib/pkgconfig"
```

Treat old lessons as leads rather than universal truth. Environments and
dependencies change; check the command, timestamp, project scope, and observed
output before reusing a fix.

## Go back to a GitHub CI failure offline

Suppose checks fail on pull request 245 of `octo/example`, a made-up
repository, and you want to look at that failure later without a network
connection. Save a snapshot while you are online, inside the checkout and with
your usual `gh` login:

```bash
mw github import-pr 245
```

The import stores metadata only: the title, commits, check results and review
states, but no logs, diffs or review text. It runs on Linux, macOS and WSL.

Later, even outside the checkout, search what you saved. This reads the local
database and does not contact GitHub:

```bash
mw github search "octo/example/pull/245"
```

Then print the saved result as a short handoff:

```bash
mw context --github-pr 'octo/example#245'
```

If you imported the pull request again after pushing a fix, both results are
saved: one for the commit that failed and one for the new commit. The short
form then stops with an error, because either commit could be the one you mean.
Copy the full head SHA from the search output and add it after `@`:

```bash
mw context --github-pr 'octo/example#245@0123456789abcdef0123456789abcdef01234567'
```

It has to be the full 40-character SHA, so that it names exactly one saved
commit.

Checks and statuses belong to that commit. The review summary does not: it
covers the whole pull request, so an approval listed there may have been given
before the commit you selected. Check the import time as well. The snapshot
shows what was true then, not what GitHub shows now.

The [CLI reference](../reference/cli.md) lists what is stored and the limits.

## Live autosave and interrupted-session recovery

`mw --live` writes the session row with status `recording` when the shell
starts, then a background thread refreshes it every 2 s — cleaned transcript,
byte count, and `ended_at` — so the dashboard stays current while you work.
A clean `exit` finalizes the row as `finished`. Without `--live`, nothing is
written until the shell exits normally.

If the parent process dies first — terminal closed, SSH drop, killed shell —
a watcher finalizes the row as `interrupted` immediately instead of waiting
for the dashboard's next startup. Linux uses `PR_SET_PDEATHSIG`; macOS and
BSD watch a pipe for EOF or fall back to polling `getppid()`. The tested
behavior lives in `crates/mw-cli/tests/parent_death.rs`. Session recording
works on Linux, macOS, WSL, and Windows 10 (1809 or later) and 11 (see
[known limitations](../limitations.md)). On Windows, if `mw` is killed, its
Job Object ends the shell and the row is marked `interrupted` (see the
"Native sessions" row in [the 0.39.0 release notes](../releases/0.39.0.md)).

### If the recording never wrote a row

If `mw` itself is cut off before it writes its row, the raw transcript still
survives in the `sessions/` folder of the data directory. Import it:

```bash
mw-recover              # import orphaned transcripts; also removes empty 0-byte files
mw-recover --quiet      # print only the recovered count
```

`mw-recover` is idempotent: already-imported transcripts are skipped, empty
ones deleted, so it is safe to rerun. `mw-serve` runs the same scan when it
starts. Recovered sessions are marked `interrupted` and carry the note
"recovered from transcript (recording was interrupted before saving)".

### Commands-only capture

A per-directory gate (`[capture.paths]` or `.mwignore`) can narrow capture to
`commands-only`: what ran and how it went — command, argv, cwd, exit code,
timestamps — but no output. Under this gate the `script` transcript goes to a
temp file that is deleted on exit, so no output survives anywhere;
`--live` finalizes an interrupted row the same way, without stored transcript
text. See [capture terminal work](terminal-capture.md) for choosing between
`mw-run`, `mw`, `mw --live`, and global hooks.

### Discard instead of save

While inside a recorded shell, `mw discard` marks the session so that on
`exit` both the transcript and its row are deleted — nothing is saved. Use it
when secrets or garbage hit the screen; `mw rm <id>` handles a session that
was already saved. Redaction is regex-based and not a security boundary, so
before recording sensitive work review the
[local data threat model](../SECURITY.md) and prefer narrowing capture over
relying on later deletion.
