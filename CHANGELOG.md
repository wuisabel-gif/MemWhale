# Changelog

All notable changes to MemoryWhale are documented here. This project follows
[Semantic Versioning](https://semver.org/).

## [0.46.0] — Words in Context — December 29, 2026

Product `0.46.0` · `memorywhale-core` `0.15.0` · SQLite schema `18`.

See [release notes](docs/releases/0.46.0.md).

- Polish text locally with `mw prompt`. Get definitions and example sentences for 93 starter phrases in seven languages.
- Search the glossary, choose which phrases to save and practice up to five terms at a time. Practice answers and scores stay out of storage.
- Optionally use an installed Ollama model for free-form edits. Append matching approved project lessons after editing with `--memory`.
- Report clipboard errors when copying Knowledge in the desktop app. Complete `mw recap --markdown` in Bash.
- Document weekly project recaps and ranking hints. Test Rho recovery after a wrong page, filtering feedback by memory ID and grouping commands with unreadable dates.

## [0.45.0] — Find the Right Fix — December 28, 2026

Product `0.45.0`; `memorywhale-core` `0.15.0`; SQLite schema `18`.

See [release notes](docs/releases/0.45.0.md).

- Rank matching memories with local project, session and command outcome hints. Explicit hints stay out of keyword matching and query embeddings.
- Combine keyword and semantic evidence in desktop search. Reject malformed local vectors and limit each Ollama embedding request to ten seconds.
- Check every saved copy with `mw checkpoint verify` and read one checkpoint’s metadata with `mw checkpoint inspect NAME --json`.
- Validate Rho sidebar pages, preview IDs and save receipts. Test pagination limits and repeated IDs across pages.
- Add a [retrieval comparison](benchmarks/HYBRID.md) and a [local model handoff experiment](benchmarks/agent_eval/transfer/README.md).
- Update the desktop lockfile to zbus 5.19.1. The SQLite schema stays at 18.

## [0.44.0] — Safe to Undo — December 25, 2026

Product `0.44.0`; `memorywhale-core` `0.14.2`; SQLite schema `18`.

See [release notes](docs/releases/0.44.0.md).

- Save a verified checkpoint before an import with `mw import --checkpoint` and `mw knowledge import --checkpoint`; compare a restore's impact with `mw checkpoint compare`; list names as JSON; delete a checkpoint with `--yes`; complete the actions in four shells.
- Compare recorded CI results between two heads of an imported PR with `mw github compare`; delete one local revision with `mw github delete --yes`; complete the GitHub actions in four shells.
- Push or pull one tagged project with `mw push <host> project:NAME` and `mw pull <host> project:NAME`; preview the outgoing inventory with `mw push <host> --dry-run`.
- Review lesson verdicts and observation bars at `/lessons` on the local dashboard.
- Recognise Arabic, French and Brazilian Portuguese statements in knowledge imports.
- Rho: deduplicate project excerpts across agents and confirm an expiring preview before insertion.
- Document checkpoints and the offline GitHub workflow in `mw(1)`, the debugging guide and getting started; add tests for checkpoint name limits, literal `_` and `%` in PR searches, Rho receipts and handoffs, and `mw health --json`.
- No schema change; `memorywhale-core` stays at 0.14.2.

## [0.43.0] — Lessons You Can Weigh — December 20, 2026

Product `0.43.0`; `memorywhale-core` `0.14.2`; SQLite schema `18`.

See [release notes](docs/releases/0.43.0.md).

- Show what was observed about each lesson with `mw memory evidence`: helpful, doubted, quoted, worked, failed, delivered, and one verdict word.
- Carry the verdict into `mw playbook` (block, `--explain`, `--json`), the desktop Lessons page, and `mw memory suggest`, which lists doubted lessons to retire or replace.
- Run the playbook eval with doubted out-of-date lessons; the large model stopped following them.
- Export a Markdown standup with `mw recap --markdown`, narrow a recap with `--project`, and read `mw doctor --json`.
- Preview a knowledge import with `--dry-run`; find unpacked exports with numbered conversation files.
- Add `mw integrate pi`; tell integrated agents to read the repository's playbook at the start of a task.
- Page through project memory and preview selected text before saving it in Rho; scope MCP memory over SSH to its machine and workspace.
- Filter desktop search by agent, source and dates; clear it with a button; announce pending searches.
- Recognise German statements in knowledge imports; complete `mw integrate` clients, Claude flags and SSH hosts in PowerShell; document `mw handoff` in `mw(1)`.
- Bump `memorywhale-core` to 0.14.2 for rusqlite 0.44; no API change.

## [0.42.0] — Lessons Up Front — December 15, 2026

Product `0.42.0`; `memorywhale-core` `0.14.1`; SQLite schema `18`.

See [release notes](docs/releases/0.42.0.md).

- Print a repository's approved lessons as one short block for an agent with `mw playbook`, with `--explain` and `--json`.
- Keep the block current in `AGENTS.md`, `CLAUDE.md` or any file with `mw playbook --into <file>`.
- Serve the block over MCP with `get_context` and `view: "playbook"`.
- Record which lessons an agent was given, and which lesson a note, warning or stop quoted (schema 18).
- Add a playbook reference page and an eval of a block of lessons, including out-of-date ones.

## [0.41.0] — Pick Up Where You Left Off — December 15, 2026

Product `0.41.0`; `memorywhale-core` `0.14.1`; SQLite schema `17`.

See [release notes](docs/releases/0.41.0.md).

- Resume a project in Rho with approved notes, explicitly recorded tasks and previous fixes.
- Use MCP prompts for search, recall, save, handoff and failure lookup.
- Lessons an agent saves with the MCP `remember` tool belong to the directory the server runs in, or to a `cwd` it passes, so project handoff and publishing include them.
- Install Codex, Gemini CLI and Cursor capture on native Windows, and capture Claude Code's PowerShell tool.
- Export local activity and client setup with `mw recap --json` and `mw onboard --json`.
- Import chat ZIPs directly, including mixed-case extensions, and review Persian statement suggestions.
- Keep desktop searches, Recall and Lessons current, distinguish command dates across years and shorten Windows home paths.
- Save lessons once per shortcut and get more accurate shell completions and CLI input errors.

## [0.40.0] — Know Your Memory — December 12, 2026

Product `0.40.0`; `memorywhale-core` `0.14.1`; SQLite schema `17`.

See [release notes](docs/releases/0.40.0.md).

- Review local activity with `mw recap`, including yesterday and seven-day summaries.
- Inspect older notes, duplicates and possible conflicts with `mw health` or `mw health --json`.
- Discover agent setup commands with `mw onboard` and inspect local responses with `mw preview`.
- Preview an entire debugging prompt with `mw ask --preview` before copying it.
- Exclude unapproved, stale and superseded lessons from context, ask and git-fix.
- Ship optional PowerShell completion in Windows archives and check helper flags and environment documentation in CI.

## [0.39.1] — One Window at a Time — December 11, 2026

Product `0.39.1`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.39.1.md).

### Fixed

- Opening the desktop app while it is already running brings back the running window instead of starting a second copy; a `--hidden` launch, as Start at Login uses, stays hidden. (#759, #760)

## [0.39.0] — At Home on Windows — December 11, 2026

Product `0.39.0`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.39.0.md).

### Added

- `mw` records whole PowerShell and cmd sessions natively on Windows through the pseudo-console (ConPTY), with `--shell` to pick the shell; `mw doctor` checks it. (#742)
- On Windows, `mw global on|off|status` and first-run onboarding manage always-on PowerShell capture in the Windows PowerShell and PowerShell 7 profiles. (#743)
- The PowerShell hook stores the errors a failed command raised as its stderr, so `mw search` and `mw context --last-error` find PowerShell failures. (#746)
- `mw hooks install|uninstall|status cmd` captures cmd.exe commands through Clink, chaining and restoring the HKCU `AutoRun` value; `mw hooks status` works for every shell; `mw-remember --command-from-env`. (#747)
- A Windows x64 CLI zip in every release, and a Scoop bucket in the repository for per-user installs. (#745)
- The desktop app builds and ships on Windows as an NSIS installer; the tray gains opt-in Start at Login, and Ctrl+Alt+Shift+M opens the window. (#748)
- `mw integrate claude --on <host>` adds another machine's memory as a second MCP server over ssh. (#728, #731)
- CI runs formatting, clippy, and the tests on Windows, failing if a test touches the real profile. (#744)

### Fixed

- Native Windows: `HOME` is honored, the `/graph` page renders under its security policy, each PowerShell gets its own profile folder, PSReadLine history imports (with or without a byte-order mark), `mw replay` and `mw-view` accept search IDs, `mw ask` copies exact UTF-8, the agent skill installs, and `mw-mcp` accepts a leading byte-order mark. (#732–#740)
- The PowerShell hook no longer garbles every record on Windows, and no longer reuses a stale exit code from an earlier native program. (#746)
- The release smoke test runs on Windows. (#745)

## [0.38.0] — Memory Travels — December 11, 2026

Product `0.38.0`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.38.0.md).

### Added

- `mw push`, `mw pull`, and `mw import` carry decided knowledge statements: approved arrives approved, rejected arrives rejected; private and undecided statements stay behind. (#716)
- `mw knowledge import` recognizes statements written in Japanese, Korean, Spanish, and Traditional Chinese. (#717, #718, #719, #720)
- Ctrl-X then M at the prompt opens the memory browser and puts the chosen command on the command line, bound by `mw hooks install` in bash, zsh, and fish; `mw tui --pick` behind it. (#721)
- `man mw-view` and the completions cover `--output` and `--help`. Thanks @hyinorbit-code. (#726)

### Changed

- ureq 3.6.0, lucide-react 1.88.0, the Vite React plugin 6.3.1, and the pullfrog action 0.1.168. (#723, #724, #725)

## [0.37.0] — Say It in Chinese — December 8, 2026

Product `0.37.0`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.37.0.md).

### Added

- `mw knowledge import` recognizes statements written in Simplified Chinese, split on `。`, `！`, and `？`. Thanks @NginxL. (#707)
- Fish completion for `mw-run`, `mw-remember`, `mw-serve`, `mw-view`, `mw-screenshot`, and `mw-recover`. Thanks @Ryuto-dev. (#703)
- `mw memory` completes all nine actions in bash and zsh. Thanks @jay23606. (#699)
- `mw-remember` completes all eight `--from-hook` clients and `--before-hook`. Thanks @Ryuto-dev. (#705)
- CI checks: every `mw --help` command is in all three completion files, fish files pass a syntax check, and the Homebrew formula test checks the man page and completions. Thanks @Ryuto-dev. (#700, #701, #702)

### Fixed

- `mw-remember.1` and the usage text list all eight clients `--from-hook` accepts. Thanks @NginxL. (#698)
- Knowledge sentence splitting handles a sentence mark longer than one byte. (#707)

## [0.36.2] — Homebrew Brings the Manual — December 7, 2026

Product `0.36.2`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.36.2.md).

### Added

- The Homebrew formula installs the man pages and the bash and zsh completions. Thanks @Ryuto-dev. (#674)
- Fish completion for `mw`, installed by Homebrew, the Debian package, and the Linux installer. Thanks @Ryuto-dev. (#688)
- A knowledge memory guide. Thanks @Ryuto-dev. (#683)
- `mw` completes `compare`, `timeline`, `recall`, `recipe`, `retention`, and `contradictions` in bash and zsh. Thanks @Ryuto-dev. (#677)
- `mw feedback` and `mw case` complete their subcommands and options. Thanks @jay23606. (#672)
- In bash, `mw search --on` offers the hosts in `~/.ssh/config`. Thanks @Ryuto-dev. (#678)
- The environment variable reference covers every variable the code reads. Thanks @Ryuto-dev. (#675)
- `mw-remember.1` documents `--before-hook`; `mw-recover.1` documents `--quiet`. Thanks @suirindo. (#670)
- CI checks: every shipped integration JSON and TOML example parses and launches `mw-mcp`, and the Commands page has tests. Thanks @PulkitSardana and @Ryuto-dev. (#673, #676)

- Tests for the app's Home page. Thanks @Mazen-alshryfy. (#681)

### Fixed

- The `mw-serve` dashboard lists all 34 integrations, checked against the capability matrix. Thanks @Mazen-alshryfy. (#685)

### Security

- `serde_json` updated to 1.0.157 for RUSTSEC-2026-0649 and RUSTSEC-2026-0650. (#679)

## [0.36.1] — Every Command in the Manual — December 6, 2026

Product `0.36.1`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.36.1.md).

### Added

- `mw search` completes `--mode`, `--ranking`, `--use-feedback`, and `--on` in bash and zsh. Thanks @jay23606. (#637)
- `mw-screenshot` and `mw-recover` complete their options; the Linux installer and Debian package install it. Thanks @jeanluyac-sketch. (#659)
- A man page for `mw-screenshot`. Thanks @Mazen-alshryfy. (#643, #644)
- `mw.1` documents `compare`, `timeline`, `recall`, `retention`, `recipe`, `feedback`, `contradictions`, and `case`. Thanks @jeanluyac-sketch. (#658)
- The CLI reference covers `mw case`, `mw hooks`, and `mw status`. Thanks @jeanluyac-sketch. (#657)
- ADR 0001, the accepted design record for knowledge memory. (#522)
- CI checks: Tauri npm and Rust versions agree, every integration guide has the eight sections, Kiro assets, release-script dates, and an unreachable machine in `mw search --on`. Thanks @Mazen-alshryfy, @mangeshraut712, and @jseiden12. (#638, #639, #640, #641, #655, #656)

### Changed

- The multi-machine guide is rewritten around snapshot, pull, and push. Thanks @Mazen-alshryfy. (#642)

## [0.36.0] — Ask the Other Machine — December 6, 2026

Product `0.36.0`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.36.0.md).

### Added

- `mw search --on <ssh-host>` runs the search on another machine over SSH and prints its results here. Nothing is copied either way and the local store is not opened. (#623)
- An offline asset test for the Pi integration runs in CI. Thanks @jseiden12. (#624)
- `scripts/prepare-release.py` and `docs/project/RELEASING.md`. (#622)

### Changed

- Tauri is 2.13.0 on both the JavaScript and Rust sides; other dependencies updated. (#594, #595, #620)
- `CONTRIBUTING.md` and `AGENTS.md` say no reply is needed before starting on an issue. (#633)

### Fixed

- `mw push` reads the other machine's version correctly when its login shell prints a banner first. (#623)
- `mw push` and `mw pull` refuse an empty host or one that starts with `-` before `ssh` starts. Thanks @jseiden12. (#634)
- Shell completions offer `codex`, `gemini`, `pi`, and `kiro` for the `agent:` search filter. Thanks @Ryuto-dev. (#632)

## [0.35.1] — Who Said What — December 4, 2026

Product `0.35.1`; `memorywhale-core` `0.14.1` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.35.1.md).

### Changed

- A lesson saved by running `mw remember` in a Codex shell is credited to `codex`. Thanks @stan270. (#617)

### Fixed

- Knowledge import from Waku reads only locally typed messages, so a message someone else sent the agent through a gateway is not proposed. Thanks @stan270. (#618)

## [0.35.0] — Read-Only Views — December 3, 2026

Product `0.35.0`; `memorywhale-core` `0.14.1`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.35.0.md).

### Added

- Kiro integration: a guide, MCP setup, and hooks for the stop before a command runs and for command capture. Written from Kiro's documentation and not yet run in Kiro. (#601)
- `mw snapshot` in the `mw` man page and in the bash and zsh completions. Thanks @hyinorbit-code. (#614)
- The README says MemoryWhale works with any model. Thanks @Mazen-alshryfy. (#613)

### Changed

- Dashboard pages open the store read-only; creating or upgrading a store happens once, when `mw-serve` starts. (#599)
- The JSON API's endpoints open the store read-only. Thanks @Mazen-alshryfy. (#612)
- `memorywhale-core` 0.14.1 adds `kiro` to the supported agents. (#601)

## [0.34.1] — Knowledge Completions — December 2, 2026

Product `0.34.1`; `memorywhale-core` `0.14.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.34.1.md).

### Added

- Bash and zsh completion for `mw knowledge`, its subcommands, and their flags. Thanks @sugarzzzcccsss. (#591)
- Tests for the desktop app's Lessons page. Thanks @sugarzzzcccsss. (#593)

### Changed

- A Claude Code project's name is looked up once per import, not once per memory file. Thanks @sugarzzzcccsss. (#592)

## [0.34.0] — Safer Between Machines — December 1, 2026

Product `0.34.0`; `memorywhale-core` `0.14.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.34.0.md).

### Added

- `mw snapshot <file>` writes a clean copy of the store, safe to take while it is in use. (#585)
- Every `mw knowledge` subcommand and flag in the CLI reference and the `mw` man page. Thanks @md1qamar. (#586, #587, #588)

### Changed

- `mw pull <host>` copies a snapshot the other machine makes, not its live store file. (#585)
- `mw push <host>` checks the other machine's version first and refuses, before sending anything, when it is older. (#585)
- `mw import` refuses a store written by a newer MemoryWhale. (#585)

### Fixed

- Running the test suite no longer opens the store in the default location; CI fails if a test writes under the home folder. (#584)
- A failed remote import during `mw push` is reported as failed. (#585)

## [0.33.0] — Community Contributions — December 1, 2026

Product `0.33.0`; `memorywhale-core` `0.14.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.33.0.md).

### Added

- Knowledge import reads compressed Codex sessions (`rollout-*.jsonl.zst`) under `~/.codex/sessions` and `~/.codex/archived_sessions`. Thanks @Beehtrix. (#568)
- The Pi extension captures and can stop Pi's `powershell` tool as well as `bash`. Thanks @jeetsghosh09. (#565)
- `scripts/verify-pi.py --stuck-helper`. Thanks @Beehtrix. (#567)
- A test for the Knowledge page's source labels. Thanks @jeetsghosh09. (#566)

### Changed

- Transcripts are read as a stream and parsed in batches, so a session of any length imports without being held in memory. (#569)
- New dependency: `zstd`, with its bundled library. (#568)

### Fixed

- A Claude Code memory is filed under the folder its transcripts ran in, not a name guessed from the folder under `~/.claude/projects`. Thanks @jeetsghosh09. (#564)
- The dashboard shows Pi, Codex CLI, and Gemini CLI with both memory access and capture. Thanks @agenticsymphony-tech. (#561)

## [0.32.0] — A Newer SQLite — November 30, 2026

Product `0.32.0`; `memorywhale-core` `0.14.0`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.32.0.md).

### Changed

- `rusqlite` 0.41 to 0.43, with the SQLite it bundles, in the core crate, the CLI, and the desktop app. (#560)
- `memorywhale-core` 0.14.0: a breaking version for direct users of the crate, because its API takes a `rusqlite::Connection`. (#560)
- `lucide-react` 1.76.0 to 1.77.0 in the desktop app. (#536)
- Test and CI tooling: `jsdom` 29 to 31 and the Pullfrog action. (#535, #537)

## [0.31.0] — Pi and Waku — November 29, 2026

Product `0.31.0`; `memorywhale-core` `0.13.1`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.31.0.md).

### Added

- Pi coding agent capture: an opt-in Pi extension records each `bash` call Pi's model makes, with its exit code, marked as run by Pi. (#541)
- Pi stop before a command runs: the same extension blocks, once, a command that a saved lesson names and gives the model the lesson. (#542)
- Pi memory access through Pi's built-in MCP support, verified and documented. (#543)
- Knowledge import reads a Waku Agent home: what you wrote to Waku and the facts it saved. (#539)
- `scripts/verify-pi.py`, a repeatable offline check of Pi capture, the stop, and memory access.

### Changed

- `memorywhale-core` 0.13.1 adds `pi` to the supported agents. (#541)
- The Waku guide, skill, and check are verified against Waku 0.1.19, where MCP tools load on demand. (#538)
- The Waku guide says why Waku has no execution capture. (#540)
- The README shows the desktop app's Home and Knowledge pages. (#532)

### Fixed

- A period inside a file name or version no longer cuts an imported statement short. (#533)
- `cookie` bumped to 0.18.3 for RUSTSEC-2026-0594. (#534)

## [0.30.0] — One Memory, Four Assistants — November 22, 2026

Product `0.30.0`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.30.0.md).

### Added

- Knowledge memory, opt-in: durable statements you approve, kept apart from debugging memory. `mw knowledge import` with no arguments reads Claude Code transcripts and memory files, Codex sessions, and any ChatGPT or Claude chat export in the downloads folder, and proposes statements for review. (#523, #525)
- `mw knowledge pending`, `approve`, `keep`, `reject`, `add`, `list`, `search`, `rm`, and `doctor`. Nothing is used until approved, and a rejected statement is never proposed again. (#525)
- `mw knowledge export` prints approved statements as a context block, and `--into FILE` writes that block into an instruction file, changing only its own marked section. (#525, #527)
- A Knowledge page in the desktop app with an "Import my conversations" button, a review list, and a copyable context block. (#526)
- Guides for importing ChatGPT and Claude chat data exports. (#528)

## [0.29.1] — Patched Dependencies — November 22, 2026

Product `0.29.1`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.29.1.md).

### Security

- The desktop app's `url` dependency moves from 2.5.8 to 2.5.9 for RUSTSEC-2026-0592, a stack overflow in `Url::origin()` on nested `blob:` URLs. The crate reaches the desktop app through Tauri; the CLI does not use it. (#520)

### Changed

- Patch updates to Tauri and its plugins, `ureq`, `regex`, Vite, Vitest, Playwright, and other build and interface dependencies. (#518, #519)

## [0.29.0] — A Head Start — November 19, 2026

Product `0.29.0`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.29.0.md).

### Added

- MemoryWhale drafts a lesson when the same error has failed on three or more days and no lesson covers it. The draft waits in `mw memory pending` and is not used until approved. Drafting runs when an agent's command fails, and on demand with `mw memory suggest`. (#511)
- `mw import --shell-history [FILE] [--limit N]` fills a store from your shell history: commands and times only, with secrets masked. The first-run welcome offers it once, and `mw doctor` points at it while the store is empty. (#513)
- A lesson that opens with "when" and command text in backticks now stops a matching Codex command once, before it runs, as it already did in Claude Code. (#510)

### Changed

- The README demo shows a command being stopped before it runs. (#514)

### Fixed

- The coverage job in CI no longer fails when a test that kills a child process leaves one unreadable profile. (#515)

## [0.28.1] — A Tested Interface — November 19, 2026

Product `0.28.1`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.28.1.md).

### Added

- Tests for the web and desktop interface: a jsdom harness with a stand-in for the Tauri bridge, and 14 tests that drive search, run details, and recall through user events. Contributed by @MayurK-cmd. (#493, #494)
- The debugging guide and the CLI reference explain live autosave and how an interrupted session is recovered. Contributed by @MayurK-cmd. (#492)

### Changed

- The interface runs on React 19.3, up from 18.3. Contributed by @MayurK-cmd. (#491)

### Fixed

- The site check failed in a checkout whose path contains a space or other escaped character. (#491)

## [0.28.0] — Stopped Before It Fails — November 17, 2026

Product `0.28.0`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.28.0.md).

### Added

- A lesson that opens with "when" and command text in backticks stops a Claude Code command containing that text, once, in any directory, before it runs. The lesson is shown to the model as the reason, and the same command sent again within ten minutes runs.
- `mw doctor` counts commands stopped before running and how many were followed by a command that passed.

### Fixed

- A lesson could attach to an unrelated failure because a one-word program name matched an ordinary word in it. A program stem now counts only with its subcommand or first argument.
- The Claude Code guide said a pre-run warning arrives before the command runs. It arrives with the command's result.

## [0.27.0] — Lessons You Can Trust — November 13, 2026

Product `0.27.0`; `memorywhale-core` `0.13.0` (unchanged); SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.27.0.md).

### Added

- `mw memory pending`, `mw memory approve <id>`, and `mw memory reject <id>` review agent-written lessons from the terminal. `mw doctor` warns when lessons are waiting.
- `mw memory publish` writes the lessons saved inside the current git repository to `.memorywhale/lessons.md`. `mw memory adopt` reads that file into the review queue.
- CI reports Rust line coverage per file and fails below 68%, a floor set from the measured 71.5%.

### Changed

- A lesson saved with `mw remember` from Claude Code's shell is labeled as written by `claude-code`. It stays in use right away.

### Fixed

- A saved lesson could be attached to an unrelated command: a flag was read as the program name, and lessons matched on any substring of it. A token starting with `-` is no longer a program, and a lesson matches a program name on whole words.
- A lesson still waiting for review could lead a note or warning. Only approved lessons are used.
- A pre-run warning with no error line ended in an empty "with ``".

## [0.26.0] — Lessons First — November 8, 2026

Product `0.26.0`; `memorywhale-core` `0.13.0`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.26.0.md).

### Added

- `memorywhale-core` adds `SEMANTIC_MATCH_FLOOR` (0.5) and its own `BuiltinEngine::retrieve_matches`.
- A weekly and on-demand dependency audit of `main` that opens or updates one issue when it fails (`.github/workflows/audit.yml`).
- Each agent guide (Claude Code, Codex, Cursor, Gemini CLI) explains `possible fix`, `confirmed fix`, and `historical candidate`. The Rho guide says Rho gets no notes.

### Changed

- `mw context --last-error` leads with a saved lesson that matches the last error, and no longer says "no fix recorded yet" next to one.
- Saved lessons rank above the failures they explain in search: notes load at importance 0.8, above a failed command's 0.65.
- With embeddings on (the desktop app with Ollama), search needs a cosine above 0.5 for a match, so it can say "Insufficient evidence".
- The README GIFs are re-recorded with current output.

### Fixed

- The recall score in `mw doctor`, `mw recall`, and `/recall` counted a note as followed when any later inline script (`python3 -`) or setup-only line ran. A note now counts as followed only when its fix runs: the same command, or the same specific program stem.

## [0.25.0] — Honest Answers — November 1, 2026

Product `0.25.0`; `memorywhale-core` `0.12.0`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.25.0.md).

### Added

- `benchmarks/release_gate/`: a scorer for paired cold and memory debugging trials (verified solves, wasted attempts, misleading hints). Its gate needs 20 or more complete pairs of real model runs; fixture runs never pass. No model trials have been run.
- `memorywhale-core` adds `MemoryEngine::retrieve_matches`. `FixCandidate` exposes `verification`, the latest rerun after the fix.

### Changed

- A search with text returns only rows whose content matches it, and says "Insufficient evidence" when none do, in the CLI, MCP, the dashboard API, the TUI, and the desktop app. Rows are filtered before the result limit. Empty-query browsing is unchanged.
- A recall hint drops its `confirmed fix:` or `possible fix:` label when the failing command failed again after the fix and before the error came back ("historical candidate"). The error coming back does not count against the fix by itself.
- `fix_candidates` takes the run being hinted about as a third argument.

## [0.24.0] — Sharper Search — October 29, 2026

Product `0.24.0`; `memorywhale-core` `0.11.0`; SQLite schema `17` (unchanged).

See [release notes](docs/releases/0.24.0.md).

### Added

- **OpenHands SDK verification** in `scripts/verification/openhands-mcp/`: `mw-mcp` under `openhands-sdk` 1.58.2 on temporary synthetic stores, covering tool discovery and dispatch, a fix handoff saved only after a fresh passing test run, the pending review flow, and isolation. An opt-in `live_check.py` runs the same setup with a real model and refuses to run without `MW_OPENHANDS_LIVE=1` and `LLM_MODEL`.
- **A MemoryWhale playbook for pstack's `why` and `recall`** in `integrations/pstack/`, read-only and in pstack's format, with a check that runs each of its calls against `mw-mcp`.
- `memorywhale-core` exports `sqlite::salient_error_line`.

### Changed

- The OpenHands guide now says to set `MEMORYWHALE_DATA_DIR` in `MCPServer.env` (the server does not inherit it and otherwise opens the default store), that one server gets unprefixed tool names, and that a read-only `filter_tools_regex` is enforced by the SDK, not by `mw-mcp`.
- Dependencies: Tauri 2.12.5, rusqlite 0.41.0, ureq 3.5.0, Vite 8.3.5, `@tauri-apps/cli` 2.12.4, lucide-react 1.61.0, pullfrog action 0.1.102.

### Fixed

- A real match inside a filtered search (failures only, lessons only, one project) read as a 0% keyword match, because BM25 gives a word almost no weight once it is in half of the searched rows. A matching row now keeps at least its word overlap with the query, over its text and tags. Retrieval benchmark scores are unchanged.
- A failing command's search result showed the first line of its error output, often a banner or a `====` rule. The line that names the error now comes first, in every interface. Scores and error fingerprints are unchanged.

## [0.23.0] — MemoryWhale on Your Desktop — October 26, 2026

Product `0.23.0`; `memorywhale-core` `0.10.0` (unchanged); SQLite schema `17` (adds `text` to `recall_hints`).

See [release notes](docs/releases/0.23.0.md).

### Added

- **`mw recall` and the dashboard's `/recall` page.** Every note and warning an agent was shown, newest first: when, which agent, in which directory, the failing command, the exact text (stored from this version on), and the outcome read back from the runs that followed (followed and worked, not followed, then passed). The dashboard's recall line links to it. Schema 17 adds `text` to `recall_hints`.
- **The desktop app, redesigned and shipped.** It looks like the website: the ocean hero with the same 3D whale, the beige device showing the last note an agent saw, a rounded face for reading and a round cursive script for titles. Home shows recall scores, recent failures, and the latest notes; Search explains each ranking; Recall lists every note and warning with its outcome; Commands opens a run's output and what ran next; Lessons can be added, approved, and deleted. A menu-bar icon keeps watching after the window closes and announces each new note or warning. Releases now attach a macOS `.dmg` and a Linux `.deb` and AppImage; see `docs/guides/desktop.md`.

### Changed

- Codewhale capture is verified natively against the stock Codewhale 0.10.1 release, not only a patched build. It needs Codewhale 0.10.1 or later in Full Access mode: Ask and Auto run the shell sandboxed, and Codewhale sends no execution receipt there.
- Command lines are split the way a shell would, minus expansion: separators and spaces inside quotes no longer break a command into fake steps, so a commit message, an inline `python3 -c` script, or a path with a space gets the right program stem.

### Fixed

- The desktop app's Demo Data button deleted every command run not linked to a case file from the real store. It is gone.
- `npm run dev` and `npm run tauri:dev` showed a blank window: Vite looked for `src/main.tsx` under `src-tauri/`.

### Removed

- The desktop app's knowledge-galaxy view, text import, and manual command form, with the commands and tables only they used, the dialog and fs plugins, and d3.

## [0.22.0] — Recall Before It Fails — October 21, 2026

Product `0.22.0`; `memorywhale-core` `0.10.0` (unchanged); SQLite schema `16` (adds `kind` and `since_run_id` to `recall_hints`).

See [release notes](docs/releases/0.22.0.md).

### Added

- **Recall before it fails.** `mw integrate claude` and `mw integrate codex --capture` now also install a pre-run hook (`PreToolUse`, `mw-remember --before-hook`). When the agent is about to run a program that failed in this directory and has not passed since, and MemoryWhale has a saved lesson or a fix with evidence for that error, it says so before the command runs: "`cargo build` failed here 2 h ago with `…`; worked 2 of 2 times, last run by Codex 2 days ago, confirmed fix: xcode-select --install". Nothing is blocked, each failure is warned about once, and read-only programs are never warned about. Reinstalling adds the hook to existing setups; Codex asks you to trust it once. Gemini CLI's `BeforeTool` hook cannot add context without blocking, so Gemini stays after-the-fact.
- **Lessons first.** A note or warning that matches a saved lesson (by program or by a fragment of the error) leads with the lesson, and a matching lesson alone is enough for a note.
- Recall stats count warnings and how many were followed by the warned program passing (`mw doctor`, dashboard, MCP `stats`: `recall.warnings`, `recall.warned_then_passed`). Schema 16 adds `kind` and `since_run_id` to `recall_hints`.

## [0.21.0] — Fewer, Truer Hints — October 20, 2026

Product `0.21.0`; `memorywhale-core` `0.10.0` (unchanged); SQLite schema `15` (recomputes error fingerprints by program stem).

See [release notes](docs/releases/0.21.0.md).

### Changed

- **Recall notes need evidence.** Four days of real use showed every note suggesting a bystander (`find …`, `ps aux`, `ls`, a `cd`): the next passing command after a failure, with no check that anything was fixed. A fix is now suggested only with evidence: the failing program passed after it in two episodes, or in its only episode when a person typed it at a prompt (an agent's single "fix" was a bystander every time). Programs that only read (`ls`, `cat`, `grep`, `git status`, inline `python3 -` scripts, and others) are never candidates. With no evidence, the hook says nothing. (#428)
- **Commands are compared by program stem.** Agents run one-shot scripts (`S=/tmp/x; cd "$S" && cargo build 2>&1 | tail -5`) whose text never recurs. Runs now compare by stem, `program <first argument>` (`cargo build`, `python3 plot.py`), skipping `cd`, assignments, `sudo`/`env`/`time`, and a leading `yes |`. Error fingerprints, fix evidence, the "passed after failing, save a lesson" prompt, and the recall stats all use it, so a failure captured by an agent and a fix typed at a prompt are one episode. Opening a store migrates it to schema 15, which recomputes every fingerprint. (#428)
- The "save a lesson" prompt looks back ten runs for the same stem in the same directory instead of requiring an identical command line, and quotes the command truncated to 80 characters. (#428)

## [0.20.0] — Agents Learn from Each Other — October 14, 2026

Product `0.20.0`; `memorywhale-core` `0.10.0` (unchanged); SQLite schema `14` (adds `recall_hints`).

See [release notes](docs/releases/0.20.0.md).

### Added

- **Fixes that prove themselves.** A recalled fix now carries evidence. Each time a suggested command runs after a failure and the failing command then passes, that counts as one observation; a fix observed to work more than once is reported as `confirmed fix: <command>` with its record (`worked 2 of 2 times`), while one seen once stays a `possible fix`. Candidates are ranked by how often they worked, not by which came first. Delphin 0.5.2 reads the new wording for `:fix`. (#415)
- **Agents learn from each other.** Recall notes say who ran the fix and when (`last run by Claude Code 2 days ago`, or `run in a terminal`), so a fix found in one agent, or by you at the prompt, reaches every other agent on the machine. (#415)
- **Recall stats.** MemoryWhale records each note it shows (schema 14, table `recall_hints`) and reads back from the following runs whether the agent followed it and whether the failing command then passed. `mw doctor` ("recall notes: on: 12 shown to agents, 9 followed, 7 worked"), the dashboard, and the MCP `stats` tool (`recall.hints_shown`, `followed`, `worked`) report it. `mw context --last-error` adds a `Recall:` line with the best fix for the last failure. (#415)

## [0.19.0] — Recall in Gemini — October 12, 2026

Product `0.19.0`; `memorywhale-core` `0.10.0` (`SUPPORTED_AGENTS` becomes a slice; adds the `gemini` agent identifier); SQLite schema `13`.

See [release notes](docs/releases/0.19.0.md).

### Added

- **Gemini CLI: MCP setup, command capture, and proactive recall.** `mw integrate gemini` writes the MemoryWhale MCP entry into `~/.gemini/settings.json` (no more manual pasting), and `mw integrate gemini --capture` adds an `AfterTool` hook for `run_shell_command` that records each command with its output and real exit code (read from Gemini's `Exit Code:` line) and returns the same one-line notes as Claude Code: the fix that worked last time, or a request to save the lesson. `--check`, `--dry-run`, and `--revert` work as for Codex; `agent:gemini` is a search filter; `mw doctor` lists Gemini CLI. (#404)

### Changed

- `mw doctor` shows what each connected agent has actually captured, not only how it is configured: a "last captured" line with how long ago and how many recent rows carried an exit code, or "never" with the next step (for Codex, trusting the hook in `/hooks`). A "recall notes" line says whether hook feedback is on. (#409)
- Recall notes no longer call the next passing command "the fix": they say `seen once; a later command passed, possible fix: <command>`, since that command is usually, not always, what fixed it. Delphin 0.5.1 reads both forms for `:fix`. (#409, Delphin 0.5.1)
- `memorywhale_core::provenance::SUPPORTED_AGENTS` (and the CLI's `SEARCH_AGENTS`) is now a slice, `&[&str]`, instead of a fixed-size array, so adding an agent no longer changes its type. `is_valid` and `label` derive from it. (#403)
- The release preflight rejects linked contributor mentions (`[@handle](url)`) in the release notes: GitHub lists release contributors only from plain `@handle` mentions. (#403)

### Fixed

- **Codex MCP entries refresh in place after an upgrade.** 0.18.1 compared them as JSON, but Codex stores TOML, so `mw integrate codex` still asked for `--revert` after an upgrade. (#411)

## [0.18.1] — Recall That Survives Upgrades — October 11, 2026

Product `0.18.1`; `memorywhale-core` `0.9.0` (unchanged); SQLite schema `13`.

See [release notes](docs/releases/0.18.1.md).

### Fixed

- **Hooks and MCP entries survive Homebrew upgrades.** `mw integrate` wrote the resolved, versioned path (`/opt/homebrew/Cellar/memorywhale/<version>/bin/...`), so capture and Codex/Cursor MCP silently stopped once an upgrade removed that version. It now writes the stable PATH name (`/opt/homebrew/bin/...`) for the same file. Re-running `mw integrate claude`, `rho`, `codex`, `cursor`, or `<client> --capture` updates an existing install in place when the old path is gone, versioned, or the same file; a different helper that still exists still needs `--revert`. (#402)

### Changed

- `mw doctor` lists Codex and Cursor (MCP entry and capture hook), and reports a hook or MCP entry as stale when it points at a missing or no-longer-current executable. (#402)

## [0.18.0] — Recall in Every Agent — October 5, 2026

Product `0.18.0`; `memorywhale-core` `0.9.0` (adds the `codex` agent identifier; `SUPPORTED_AGENTS` grows to six); SQLite schema `13`.

See [release notes](docs/releases/0.18.0.md).

### Added

- **Codex command capture and proactive recall.** `mw integrate codex --capture` adds a `PostToolUse` hook for Codex's `Bash` tool that records each command with its output, and returns the same one-line "the fix was" note as Claude Code and Cursor when the output shows an error fixed before. Codex sends no exit code, so its rows keep an unknown exit. `--check`, `--dry-run`, and `--revert` work as for Cursor. (#393)
- **Rho exit codes and output.** With Rho versions that send `payload.process`, Rho commands are stored with their real exit code, stdout, and stderr, so they count in `--last-error`, fingerprints, and fix detection. Contributed by @matthewyjiang, who also added `payload.process` to Rho. (#396)

### Changed

- Hook feedback also checks commands whose exit code is unknown, and looks for the error line in stdout as well as stderr. (#397)
- `agent:codex` is a valid search filter and provenance label. (#397)
- Linux and Jetson guides install from a release, Cargo, or a root-workspace build; LAN dashboard instructions use `mw-serve --lan` with the private `serve.token`, and `linux/systemd/enable-dashboard.sh --lan` installs the service that way without putting the token in the unit file. (#398)

### Tests

- `mw --help` / `-h` and friendly errors for incomplete `mw` arguments are covered. (#398)

## [0.17.0] — Recall in Cursor — October 3, 2026

Product `0.17.0`; `memorywhale-core` `0.8.1` (dirs 7 only); SQLite schema `13`.

See [release notes](docs/releases/0.17.0.md).

### Added

- **Hook feedback for Cursor.** The Cursor capture hook (`mw integrate cursor --capture`) now returns the same one-line note as the Claude Code hook through Cursor's `additional_context` output: the fix that worked last time for a known error, or a request to save a lesson when a command passes right after failing. `MEMORYWHALE_HOOK_FEEDBACK=0` turns it off.

### Changed

- Dependencies: Tauri 2.12 (Rust and JavaScript), vite 8.3.1, lucide 1.48, vitest 5, thiserror 2, dirs 7 (database location unchanged), ratatui 0.30, getrandom 0.4. (#368, #373, #374, #369, #370, #372, #387)
- CI runs on Node 22; building the frontend needs Node 22.12 or newer. (#386)
- Project docs moved to `docs/project/` and the ecosystem page to `docs/ECOSYSTEM.md`; the README shows a proactive-recall demo GIF. (#389, #391)

## [0.16.0] — Proactive Recall — October 2, 2026

Product `0.16.0`; `memorywhale-core` `0.8.0` (unchanged); SQLite schema `13`.

See [release notes](docs/releases/0.16.0.md).

### Added

- **Hook feedback for Claude Code.** The capture hook now tells the agent, in one line, the fix that worked last time when a command fails with an error seen before, and asks it to save a lesson when a command passes right after failing. The Terminal-Bench pilot showed an agent recording 91 commands without saving a single lesson or ever searching. Set `MEMORYWHALE_HOOK_FEEDBACK=0` to turn it off. (#376)
- **Spanish and Brazilian Portuguese.** The README and the website now come in Spanish and Brazilian Portuguese, for 10 languages in all. Translated READMEs moved from the repository root to `docs/i18n/`. (#379, #381) `?lang=pt-PT` and other Portuguese variants open Brazilian Portuguese.

### Fixed

- Builds cleanly on the newest stable Rust, which deprecates `AtomicUsize::fetch_update`. (#380)
- A `mw-serve` test no longer fails intermittently on busy CI machines. (#383)

## [0.15.0] — Delphin Bridge — September 30, 2026

Product `0.15.0`; `memorywhale-core` `0.8.0` (unchanged); SQLite schema `13`.

See [release notes](docs/releases/0.15.0.md).

### Added

- **Delphin bridge.** `mw integrate delphin` checks Delphin and prints `delphin --memorywhale -- claude`. `mw turns` records Delphin's conversation turns through MemoryWhale's redaction and capture rules, so Delphin no longer writes the database itself. `mw hint` answers "have we seen this error?" in one line, which Delphin shows live while the agent works. (#362)
- **Website dolphin.** A dolphin swims in the hero ocean; clicking it opens Delphin. (#363)

## [0.14.0] — Relevance-First Recall — September 30, 2026

Product `0.14.0`; `memorywhale-core` `0.8.0`; SQLite schema `13`.

See [release notes](docs/releases/0.14.0.md).

### Changed

- **Query-aware recency.** Recency counts at full weight only when a query asks about time ("most recent", "3 days ago", "last week"; "last"/"this"/"past" count only before a period word); otherwise it only breaks near-ties, and `--explain` says so. (#359) LongMemEval NDCG@10 0.802 → 0.883, term-overlap recall@1 0.522 → 0.822, intent recall@1 0.833 → 0.778. See `benchmarks/longmemeval/`.

### Fixed

- `mw context --last-error` summary uses a colon instead of an em dash. (#357)

### Added

- **LongMemEval retrieval study**: public, offline, deterministic benchmark. (#358)
- **Terminal-Bench harness**: with/without-memory runs through Harbor; not yet run. (#354)
- **Website**: 3D ocean hero with a live recall demo. (#355, #356)

## [0.13.0] — Feedback-Aware, Portable Memory — September 27, 2026

Product `0.13.0`; `memorywhale-core` `0.7.0`; SQLite schema `13`.

See [release notes](docs/releases/0.13.0.md).

### Added

- **Feedback-adjusted ranking**: opt-in `mw search --use-feedback` / MCP `use_feedback` reorders results by recorded feedback; default ranking unchanged. (#349)
- **Portable feedback and links**: `import`/`pull`/`push` carry `retrieval_feedback` and `memory_links`, remapping row ids to the destination. (#348)
- **Core**: `encode_id`, the inverse of `decode_id`, for id remapping. (#348)
- **Integrations**: Qwen Code (#345), OpenHands Software Agent SDK (#346), and Mistral Vibe (#347).

### Fixed

- **Recurring failures recognized on every capture path.** `mw-remember`, the desktop app, `mw demo`, and `mw import` now store error fingerprints, so `mw context --last-error` no longer calls a repeat error "first time". (#351)

### Changed

- README and landing page lead with the recall demo and benchmark. (#352)
- **Dependencies:** `ureq` 3, `rusqlite` 0.40, `toml_edit` 0.25, `dirs` 6, `lucide-react` 1.x. (#325, #327–#330)

## [0.12.1] — Harden Secret Redaction — September 25, 2026

Product `0.12.1`; `memorywhale-core` `0.6.1`; SQLite schema `13`.

See [release notes](docs/releases/0.12.1.md).

### Security

- **Redaction resists terminal-control splits.** A control sequence inside a
  secret label (e.g. `tok<ESC>en=…`) no longer evades redaction before storage
  or export. The redact → strip-controls → redact pass now lives in the shared
  `memorywhale-core` privacy module used by every capture and export surface. (#337)

### Changed

- **Second-Opinion reviewer** pinned to v0.4.0, with the guide and its
  consistency check kept in sync. (#320)
- **Dependencies:** grouped npm and Cargo minor/patch updates. (#321, #326)

## [0.12.0] — Retrieval You Can Trust — September 25, 2026

Product `0.12.0`; `memorywhale-core` `0.6.0`; SQLite schema `13`.

See [release notes](docs/releases/0.12.0.md).

### Added

- **Search modes**: `--mode evidence|lessons|recipes|failures` for CLI and MCP search. (#309)
- **Retrieval feedback**: local helpful/irrelevant/outdated/contradicted records with undo; display-only in 0.12. (#304, #333)
- **Bayesian ranking**: opt-in `--ranking bayesian`; default ranking unchanged. (#310)
- **Contradiction flags**: reviewable flags for memories that may disagree. (#308)
- **Case files**: ordered, exportable local debugging records. (#301)
- **Command recipes**: reusable commands backed by their source runs. (#303)

### Fixed

- **Codewhale capture**: exact receipt identity matching; prefix IDs no longer drop captures. (#335)
- **Test reliability**: tests that execute freshly written files no longer fail with `ETXTBSY`. (#336)

### Changed

- **Contributor onboarding**: Start here issue, Dependabot, and a pass over all seven translations. (#319)
- **Second-Opinion review**: documented as a thin PR-review interface, noted in the README, and kept advisory when the review provider fails. (#316, #334, #339)

## [0.11.1] — Publish core provenance — September 20, 2026

Product `0.11.1`; `memorywhale-core` `0.5.1`; SQLite schema `10`.

crates.io publish of `memorywhale-cli` 0.11.0 failed because that crate uses
`AGENT_CURSOR` and `AGENT_CODEWHALE`, which were in the workspace but not in
published `memorywhale-core` 0.5.0. This patch publishes those constants as
core 0.5.1 and points the CLI at that version. GitHub 0.11.0 binaries were
already built from the workspace; use 0.11.1 for `cargo install`.

See [release notes](docs/releases/0.11.1.md).

## [0.11.0] — Explainable Debugging Evidence — September 20, 2026

Product version `0.11.0` across the CLI, web UI, and desktop app;
`memorywhale-core` remains `0.5.0`; SQLite schema remains `10`.

This release makes recorded evidence easier to compare, explain, and hand off
without changing how capture writes the store. See the
[release notes](docs/releases/0.11.0.md) for installation and integration
limits.

### Added

- **Command compare** — `mw compare <run-id> <run-id>` shows field-level
  differences between two recorded runs, with sanitization and truncation
  applied to terminal-bound fields. (#299)
- **Explainable ranking** — optional MCP `explain: true` reports why a hit
  ranked where it did, without changing default scores. (#300)
- **Project timelines** — `mw timeline --project <name>` lists a project's
  recorded activity from a read-only store snapshot. (#307)
- **Portable handoffs** — `mw handoff` exports explicitly selected command or
  session IDs as local Markdown or JSON. It does not upload or overwrite.
  (#302)
- **Capture doctor** — `mw doctor capture` probes capture health in an isolated
  store and does not enable hooks or write the normal database. (#305)
- **Retention report** — `mw retention report` inventories retained data and
  future purge targets without deleting anything. (#306)
- **Cursor Shell capture** — opt-in Cursor hook capture for supported shell
  events. (#278)
- **Codewhale memory plugin and execution capture** — native plugin plus
  opt-in execution capture on the MemoryWhale side. (#287, #288)
- **Waku and Kimi Code MCP guides** — MCP-first setup, allowlisting, and
  verification assets. Waku native-loop verification uses a scripted model;
  Kimi native client execution remains pending. (#293, #298)
- **Portable MCP setup and local skills** — owned MCP configuration and
  explicit local skill installation for supported clients. (#274)

### Improved

- **Landing and i18n** — multilingual README and website, default English, and
  clearer landing copy. (#265, #267, #269, #270, #273)
- **Rho 2.10 verification** — recorded session and capture behavior against
  Rho 2.10. (#280)
- **TLS** — `rustls` upgraded for RUSTSEC-2026-0285. (#291)
- **Information-flow constitution** — design policy for how evidence may move;
  enforcement is not implemented. (#290)

### Compatibility and limits

- Existing databases remain schema 10. This release does not add a migration.
- `memorywhale-core` stays `0.5.0`; there is no breaking Rust API change.
- Case files, command recipes, retrieval feedback, contradiction flags,
  search modes, and Bayesian ranking are not in this release.
- Automatic agent recall is still not implemented.

## [0.10.0] — Agent-Native Memory — September 6, 2026

Product version `0.10.0` across the CLI, web UI, and desktop app;
`memorywhale-core` `0.5.0`; SQLite schema `10`.

This release makes shared debugging memory easier to connect to coding agents
without confusing memory access with automatic capture. See the
[release notes](docs/releases/0.10.0.md) for installation, migration, and
integration limitations.

### Added

- **Claude Code and Rho setup** — `mw integrate claude` and `mw integrate rho`
  install MCP registration, a bundled memory-use skill, and Rust-backed capture
  hooks; `--revert` removes the integration. No checkout or Python hook is
  required. Rho also supports `--http [url] --token <secret>`. (#230, #241)
- **Independent integration diagnostics** — `mw doctor` reports each client's
  MCP registration, capture hook, and skill separately. Optional clients that
  are absent are `not detected`, not failed installs. The bounded MCP probe is
  read-only and does not call memory tools. (#245)
- **Canonical repositories and distinct worktrees** — schema 9 adds repository
  IDs/names and worktree roots to commands and sessions, using local Git
  metadata without contacting remotes. Linked worktrees share a repository ID
  while keeping their own paths; legacy project tags remain supported. (#234)
- **Structured agent provenance** — schema 10 adds nullable `command_runs.agent`:
  `claude` or `rho` for supported hooks, `NULL` for terminal/manual and legacy
  records. `terminal` is the display/filter label for `NULL`, not a stored agent
  string. Provenance is separate from source type and is not inferred from
  notes. CLI, TUI, dashboard, desktop, JSON API, and MCP expose it; search accepts
  `agent:claude|rho|terminal`. (#256, #257)
- **HTTP MCP** — `mw-serve` exposes the same six tools as `mw-mcp` at
  `POST /mcp`, one JSON-RPC object per request, without SSE sessions. Explicit
  loopback tokens and all non-loopback binds require Bearer authentication;
  `--lan` can mint a persistent token. (#241)
- **Opt-in read-only JSON API** — `mw-serve --api` enables bounded `/api/v1`
  health, search, memory, command, session, and repository endpoints, with an
  OpenAPI contract and the dashboard's access controls. Disabled by default;
  no write, arbitrary SQL, or arbitrary file-read endpoints. (#236)
- **Explicit GitHub context** — `mw github context <pr>` uses the existing
  `gh` login to print bounded, redacted PR metadata, CI check-runs, classic
  commit statuses, and reviews.
  Read-only: no checkout, review submission, automatic save, or background
  synchronization. (#260, with release-branch status and subprocess hardening)

### Improved

- **MCP compatibility** — supports revision `2026-07-28` with per-request
  metadata and `server/discover`, retaining legacy `2025-11-25` and
  `2024-11-05` initialization. (#233)
- **Integration guides** — standardized setup, verification, capabilities,
  limitations, and uninstall instructions. The cross-agent handoff demo uses
  Claude fixtures and a simulated Rho client against real `mw-mcp`; it does
  not run live agents or verify the fixture's Cargo fix. (#246, #258)
- **README locale synchronization** — source hashes and checks protect
  structure, commands, and link targets. Provider-backed translation requires
  explicit configuration; synchronization is not native-speaker review. (#242)
- **Release and CI maintenance** — core publication was corrected after
  v0.9.0, Homebrew PR creation may be skipped when unavailable, and memory-audit
  storage is scoped to consuming steps. The optional Second-Opinion reviewer
  skips review when `REVIEW_API_KEY` is missing; its presence is not evidence
  that a review ran. (#224, #225, #226, #240, #261)

### Compatibility and limits

- **Breaking Rust API:** `memorywhale_core::Memory` now requires
  `agent: Option<String>` in Rust struct literals. Add `agent: None` for existing
  un-attributed memories. `#[serde(default)]` keeps older serialized memories
  without the field readable. Core is independently versioned at `0.5.0`.
- Existing databases migrate additively to schema 10. Historical rows retain
  `NULL` agent provenance rather than guessing their producer.
- Rho hooks preserve failure metadata when command text is unavailable, using
  a sentinel rather than inventing a command or stdout. Successful calls with
  no command text are skipped.
- Task-start recall, automatic failure lookup, and pre-compaction saving are
  a documented future client-orchestration loop, **not implemented lifecycle
  automation in this release**. Hooks capture supported events; skills provide
  guidance; MCP calls remain client-driven. (#262)

## [0.9.0] — Memory stewardship

Product version `0.9.0`; `memorywhale-core` `0.3.0`.

This release makes memory maintenance explicit and safer: users can compact
redundant evidence without deleting rows, retrieval reuses FTS indexes, and
present-but-damaged SQLite sources report errors instead of appearing empty.
It also adds desktop CSP hardening, a public security policy, a website refresh,
and localized README entry points.

### Added

- **Rule-of-thumb memory compaction** — `mw memory compact` previews a
  conservative plan by default; `--apply` is explicit. Failed, fingerprinted,
  and bookmarked runs stay protected. Session raw files and original byte
  counts remain intact, while large successful output is bounded with
  head/tail markers. (#212)
- **Memory compaction reference** — documents thresholds, safety invariants,
  dry-run workflow, and the distinction between TTL expiry and compaction.
  (#212)
- **ContextGC ecosystem documentation** — explains how active context
  management complements MemoryWhale's durable development memory. (#220)
- **Localized README entry points** — Simplified Chinese, Korean, Traditional
  Chinese, and Japanese. (#214, #215, #216, #217)

### Improved

- **FTS5 retrieval performance** — caches a bounded set of corpus indexes across
  engine instances and requests, coalesces concurrent builds, preserves
  `BuiltinEngine`'s `Send + Sync` contract, and invalidates on corpus changes.
  (#221)
- **Website onboarding** — adds use cases, integration discovery, docs/security
  navigation, `mw demo`, real install commands, v0.8 release messaging, and
  responsive long-command handling. (#213)

### Security

- **Restrictive Tauri CSP** — same-origin scripts/assets, Tauri IPC only,
  explicit `base-uri 'none'` and `form-action 'none'`, no wildcard scripts or
  `unsafe-eval`. (#218)
- **Retrieval integrity** — absent optional source tables remain supported, but
  present schema/query/row failures now surface as structured errors. Bookmark
  compatibility is selected from schema metadata and unsupported shapes fail
  closed. (#219)
- **Security disclosure policy** — added `SECURITY.md` and enabled GitHub
  private vulnerability reporting. (#207)

### Notes

- The original tag declared no `memorywhale-core` version bump. Post-tag
  correction (#224) updated the v0.9.0 publication to depend on core `0.4.0`,
  which published the already-used public API. The `0.3.0` version above
  describes the original tag, not the corrected package dependency.
- Upgrade from v0.8.0 if you want compaction, safer retrieval failures, FTS5
  reuse, or the desktop CSP hardening.

## [0.8.0] — Security & hardening

Product version `0.8.0`; `memorywhale-core` `0.3.0`.

This release ships seven accumulated security fixes, two new commands
(`mw doctor`, `mw --version`), the dashboard integration grid, and guides for
eleven additional agents and model gateways.

### Added

- **`mw doctor`** — diagnoses the local install: data dir, database, shell
  hooks, and the `mw-mcp` MCP server (resolve, initialize, tool-list, timeout
  bounds), with actionable next steps per failure. (#187)
- **`mw --version` / `mw -V`** — prints the version without opening the
  database. (#127)
- **Dashboard integration grid** — the local dashboard now shows which coding
  agents, editors, and model-routing tools MemoryWhale composes with, linking
  each cell to its setup guide. (#182, #205)
- **Pullfrog workflow memory archive** — an opt-in GitHub Actions workflow
  records sanitized Pullfrog run metadata (never prompts, logs, or diffs) into
  a MemoryWhale bundle artifact. (#189)
- **Hermes Agent integration** — `mw integrate hermes` registers `mw-mcp` in
  Hermes' config. (#137)
- **Integration guides** for Rho, Pi, Jan, OpenCode, CodeWhale, Pullfrog,
  CLIProxyAPI, OpenRouter, and a full Claude Code guide (hook + skill), plus a
  use-cases page documenting the three target users end to end.
  (#175, #178, #179, #180, #188, #202, #203, #204, #208)
- **MCP trust model documentation** — the local stdio trust boundary is now
  written down. (#165)
- CI now audits memory capture on PRs and runs repository consistency checks.
  (#136, #184)

### Fixed

- **Installer release metadata** — `/releases/latest` is fetched once, parsed
  with `jq` (portable fallback), and the tag validated as semver before any
  URL is built; API failures get a dedicated message. (#190)
- **`mw-serve` supports HEAD requests** — same headers as GET, no body; health
  checks no longer get 405. (#199)
- **Import tolerance** — malformed `argv_json` in an imported database no
  longer aborts the merge; legacy `bookmarks` tables with missing columns
  import with defaults. (#196 follow-up on #185)
- Shell completions list every current `mw` / `mw-serve` command. (#183)
- Frontend postcss path-traversal vulnerability (GHSA-r28c-9q8g-f849). (#197)

### Security

- **DNS-rebinding protection on the dashboard** — loopback binds reject
  rebound Host headers; responses carry hardening headers
  (`X-Content-Type-Options`, `Referrer-Policy`, `Cache-Control`, strict CSP);
  the token comparison is constant-time. (#181)
- **Bounded HTTP parsing** — request lines, headers, body size, and concurrent
  connections are capped; malformed input gets bounded errors instead of
  unbounded reads. (#169, #186)
- **Cookie safety** — control characters in timezone cookie values are
  rejected, preventing header injection. (#170)
- **Desktop: unrestricted `import_file` removed** — the Tauri shell no longer
  exposes a command that could read arbitrary paths. (#174)
- **Shared capture sanitization before storage** — all write paths
  (`mw-remember`, `mw-run`, session transcripts, recovery, import, desktop)
  route through one `sanitize_capture` policy: secret-shape redaction and a
  1 MiB bound per field, before SQLite. (#185)
- **Split secret arguments redacted** — `--token SECRET` (two argv elements)
  is now redacted like `--token=SECRET`, across CLI and desktop capture.
  (#196)

### Notes

- No schema migrations this release; existing databases are unchanged.
- Users on 0.7.0 should upgrade for the dashboard security fixes; see
  `docs/SECURITY.md` for the disclosure policy.

## [0.7.0]

Product version `0.7.0`; `memorywhale-core` `0.3.0`.

### Added

- **`mw explain <id>`** — per-signal score breakdown for a single memory
  (similarity, recency, importance, reinforcement, task). `mw search` now prints
  each result's `#id` so it's discoverable. (#91)
- **Search filters** on `mw search`: `tag:`, `source:`, `before:`/`after:`
  (YYYY-MM-DD), and `limit:` — e.g. `mw search docker after:2026-01-01 tag:infra`. (#105)
- **Duplicate detection** on `mw remember` — a near-identical lesson is refused
  with a clear message; `--force` keeps both. Read-only (never merges/deletes). (#106)
- **TTL / auto-expiring memories** — `mw remember <text> ttl:7d` (m/h/d/w). Past
  their TTL, notes are swept out of retrieval on open; the row (evidence) is
  preserved. (#103)
- **Memory links** — `mw link <a> <b> [rel:<type>]`, `mw unlink`, and
  `mw links <id>` to build and inspect a typed graph between memories. (#104)
- **`mw pet`** — a whale whose mood reflects your store (well-fed / content /
  sleepy / hungry); `mw pet --watch` animates it. Read-only. (#118)
- **MCP client integrations** under `integrations/`: OpenClaw, CrowClaw, Goose,
  Claude Desktop, Cline, Continue, Gemini CLI, and Zed — each `mw-mcp` plugs in
  with no new code.
- GitHub issue and pull-request templates encoding the project's contribution
  rules.

### Fixed

- **`parse_ts` no longer masquerades corrupt timestamps as "now."** A malformed
  RFC3339 timestamp now falls back to the Unix epoch (and warns) instead of
  `Utc::now()`, so a corrupted row sorts as oldest rather than getting an
  unearned recency boost. (#101)

### Security

- **The installer verifies release integrity.** Releases now publish a
  `<asset>.sha256`, and `install.sh` checks the downloaded tarball against it,
  aborting on a mismatch. Older releases without a checksum are skipped with a
  warning. (#102)

### Notes

- Schema migrations to `user_version = 8` are additive (a nullable `expires_at`
  column and a new `memory_links` table); existing databases upgrade in place.
