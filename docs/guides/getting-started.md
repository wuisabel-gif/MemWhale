# Getting started

## 1. Install

```bash
curl -fsSL https://raw.githubusercontent.com/wuisabel-gif/MemWhale/main/install.sh | sh
```

The installer uses `~/.local/bin` by default. Ensure that directory is on
`PATH`, then verify the installation:

```bash
mw --version
mw doctor
```

Cargo and Homebrew installation commands are available in the root README.
On Windows, `scoop bucket add memorywhale https://github.com/wuisabel-gif/MemWhale`
then `scoop install memorywhale` installs the native helpers for your user, with
no admin rights and `mw` on PATH. Without Scoop, unzip
`memorywhale-<version>-x86_64-pc-windows-msvc.zip` from the release page and add
its `bin` folder to your user PATH. The store lives in
`%LOCALAPPDATA%\MemoryWhale`.

On Windows 10 (1809 or later) and 11, `mw` records sessions natively: it runs
the shell you started it from (PowerShell 7, Windows PowerShell or cmd) inside
the Windows pseudo-console. Pick another with `mw --shell cmd` (or a path to a
shell). Type `exit` to stop recording. WSL works too, and is what you want for
Linux toolchains.

## 2. Capture one command

```bash
mw-run -- cargo check
```

## 3. Find it

```bash
mw search "cargo check"
mw context --last-error
```

### Inspect a saved lesson's evidence

To see how a saved lesson has held up, use its lesson ID. Here we use
a fictional lesson numbered 42.

```bash
mw memory evidence 42
```

This read-only report shows six counts and a verdict. A lesson with
`no evidence` has no feedback or qualifying outcomes yet. A count of
`doubted 1` means someone gave negative feedback once. If that is the only
observation, the verdict is still `thin`. Add `--json` for machine-readable
output. See the [lesson evidence reference](../reference/lesson-evidence.md)
for the thresholds.

## 4. Enable ongoing capture

```bash
mw global on
mw doctor
```

Open a new shell after enabling the hook. On native Windows, `mw global on`
turns on per-command capture in PowerShell (Windows PowerShell, and PowerShell 7
when installed); open a new PowerShell window afterwards. Review the
[terminal-capture guide](terminal-capture.md) before enabling capture in
sensitive environments.

### PowerShell tab completion

Use the `mw-completion.ps1` file at the root of the Windows zip, or save
[mw-completion.ps1](../../crates/mw-cli/shell/mw-completion.ps1) to a
permanent location. Add this line to your PowerShell profile (`$PROFILE`),
using the path where you saved the file. Keep the dot and space at the start.

```powershell
. "$HOME\Documents\mw-completion.ps1"
```

Open a new PowerShell window, type `mw sea`, and press Tab to complete
`mw search`. For Claude Code, press Tab after `mw integrate claude ` to choose
`--on` or `--revert`. PowerShell 7 also completes a bare `--`. On Windows
PowerShell 5.1, type `--o` or `--r` to narrow the choices. After `--on `, Tab suggests simple host aliases from
`~/.ssh/config` without connecting. Wildcards, negated patterns, and included files
are skipped. The same works with `claude-code`. Completion works independently of command capture.

## 5. Connect an agent

Run `mw onboard` to see which clients MemoryWhale detects. Run `mw preview`
to inspect the local context an agent could request before you choose an
integration. Neither command connects an agent. See the
[daily review and setup commands](../reference/cli.md#daily-review-and-agent-setup)
for scoped previews, `mw recap` and `mw health`.

Follow the [agent-memory guide](agent-memory.md) and select a verified client
from the [integration matrix](../../integrations/README.md). To give the
agents you already use a shared set of your preferences and decisions, see
the [knowledge-memory guide](knowledge-memory.md).

## 6. Review one project's week

A weekly report can include work from several projects. To check just one
project before you share it, scope the recap by its exact project name:

```sh
mw recap --week --project atlas --markdown
```

`--week` covers today and the six previous local dates. Matching is exact,
so work tagged `atlas-old` stays out of the `atlas` report, and activity
with no project metadata is excluded too. The report includes **folder
paths** and activity counts, so read the paths before sharing it; command
arguments, terminal output and chat content are not included. A report for
one recorded command looks like this (made-up path, dates and counts):

```markdown
# Weekly recap · 2026-01-05 through 2026-01-11 · project atlas · local time

## /home/you/work/atlas

- Sessions started 0 · Agent turns 0 · Commands 1 · Failed 0
```

See the [daily review reference](../reference/cli.md#daily-review-and-agent-setup)
for how activity is mapped to a project and the other recap formats.
