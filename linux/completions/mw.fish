# fish completion for mw (MemoryWhale).
# Install: copy this file into ~/.config/fish/completions/ (fish reads it on
# the next Tab; no rc edit needed). `linux/install.sh --completions` places it
# in the system vendor_completions.d directory, which fish also reads.
# Helper programs (mw-run, mw-serve, …) are not covered yet.

# One helper per command group: the group is on the command line, and none of
# its subcommands is yet.
function __mw_no_sub_of
    not __fish_seen_subcommand_from $argv
end

function __mw_search
    __fish_seen_subcommand_from search; and not __fish_seen_subcommand_from github
end

complete -c mw -f -n '__fish_seen_subcommand_from checkpoint; and __mw_no_sub_of create list inspect verify compare restore delete' -a 'create list inspect verify compare restore delete'

# ---- top-level flags ----
complete -c mw -n '__fish_use_subcommand' -l live -d 'autosave the session to SQLite while it is still running'
complete -c mw -n '__fish_use_subcommand' -l notes -r -d 'attach a note to this session'
complete -c mw -n '__fish_use_subcommand' -l shell -r -f -a 'pwsh powershell cmd' -d 'Windows: the shell to record'
complete -c mw -s h -l help -d 'show help'
complete -c mw -s V -l version -d 'print the installed version'

# ---- top-level commands ----
complete -c mw -f -n '__fish_use_subcommand' -a recap -d 'summarize today’s local activity'
complete -c mw -f -n '__fish_use_subcommand' -a health -d 'review stale, duplicate and conflicting memories'
complete -c mw -f -n '__fish_use_subcommand' -a preview -d 'inspect an MCP response locally'
complete -c mw -f -n '__fish_use_subcommand' -a onboard -d 'detect agents and show setup commands'
complete -c mw -f -n '__fish_use_subcommand' -a list -d 'list recorded sessions'
complete -c mw -f -n '__fish_use_subcommand' -a timeline -d 'read-only project event timeline'
complete -c mw -f -n '__fish_use_subcommand' -a show -d 'print the full transcript of a session'
complete -c mw -f -n '__fish_use_subcommand' -a case -d 'create and export human-authored case files'
complete -c mw -f -n '__fish_use_subcommand' -a recipe -d 'save recorded runs as a reusable recipe (never executes)'
complete -c mw -f -n '__fish_use_subcommand' -a mark -d 'bookmark the current debugging moment'
complete -c mw -f -n '__fish_use_subcommand' -a remember -d 'save a lesson or conclusion for later'
complete -c mw -f -n '__fish_use_subcommand' -a memory -d 'publish, adopt, review, retire, or compact lessons'
complete -c mw -f -n '__fish_use_subcommand' -a knowledge -d 'manage opt-in reviewed knowledge memory'
complete -c mw -f -n '__fish_use_subcommand' -a prompt -d 'polish a request locally'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l explain -d 'explain vocabulary changes'
complete -c mw -n '__fish_seen_subcommand_from prompt' -l explain-to -r -d 'save a PNG, MP4 or PowerPoint explanation'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l examples -d 'show a sentence for each known term'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l learn -d 'choose terms to save after rewriting'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l lookup -d 'find phrases, terms or definitions'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l practice -d 'quiz yourself on up to five terms'
complete -c mw -f -n '__fish_seen_subcommand_from prompt; and __fish_seen_argument -l lookup -l practice' -l language -r -a 'en es fr de pt zh ja' -d 'choose a starter language'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l model -r -d 'use an installed local Ollama model'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l memory -d 'include matching repository lessons'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l teach -r -d 'save a phrase, term and meaning'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l vocabulary -d 'review personal vocabulary'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l forget -r -d 'remove a personal entry'
complete -c mw -f -n '__fish_seen_subcommand_from prompt' -l help -d 'show usage'
complete -c mw -f -n '__fish_use_subcommand' -a playbook -d 'print the lessons saved for this repository'
complete -c mw -f -n '__fish_use_subcommand' -a rm -d 'delete a saved session or command run'
complete -c mw -f -n '__fish_use_subcommand' -a prune -d 'delete empty or old recorded sessions'
complete -c mw -f -n '__fish_use_subcommand' -a audit -d 'inspect capture policy and retained volume'
complete -c mw -f -n '__fish_use_subcommand' -a retention -d 'read-only inventory of what the store holds'
complete -c mw -f -n '__fish_use_subcommand' -a status -d 'show the effective capture mode for this directory'
complete -c mw -f -n '__fish_use_subcommand' -a share -d 'write a self-contained HTML page to send to someone'
complete -c mw -f -n '__fish_use_subcommand' -a handoff -d 'export selected local debugging evidence'
complete -c mw -f -n '__fish_use_subcommand' -a discard -d 'inside a recording, throw the current session away'
complete -c mw -f -n '__fish_use_subcommand' -a replay -d 'rerun a saved command run'
complete -c mw -f -n '__fish_use_subcommand' -a compare -d 'compare two command runs field by field'
complete -c mw -f -n '__fish_use_subcommand' -a demo -d 'seed a small demo dataset'
complete -c mw -f -n '__fish_use_subcommand' -a export -d 'export memory to Markdown + JSON'
complete -c mw -f -n '__fish_use_subcommand' -a import -d 'merge a bundle another machine exported'
complete -c mw -f -n '__fish_use_subcommand' -a push -d 'send the memory of this machine to a teammate over SSH'
complete -c mw -f -n '__fish_use_subcommand' -a pull -d 'copy the memory of another machine here and merge it'
complete -c mw -f -n '__fish_use_subcommand' -a checkpoint -d 'manage local recovery checkpoints'
complete -c mw -f -n '__fish_use_subcommand' -a snapshot -d 'write a standalone copy of the local store'
complete -c mw -f -n '__fish_use_subcommand' -a search -d 'search commands, output, notes, and transcripts'
complete -c mw -f -n '__fish_use_subcommand' -a contradictions -d 'flag two memories that differ on a negation cue'
complete -c mw -f -n '__fish_use_subcommand' -a explain -d 'why this memory ranks: per-signal breakdown'
complete -c mw -f -n '__fish_use_subcommand' -a link -d 'link two memories with a typed relation'
complete -c mw -f -n '__fish_use_subcommand' -a unlink -d 'remove a typed relation between two memories'
complete -c mw -f -n '__fish_use_subcommand' -a links -d 'show the linked neighbors of one memory'
complete -c mw -f -n '__fish_use_subcommand' -a feedback -d 'record whether a memory was helpful or useless'
complete -c mw -f -n '__fish_use_subcommand' -a pet -d 'a whale whose mood reflects your memory store'
complete -c mw -f -n '__fish_use_subcommand' -a tui -d 'interactive terminal browser'
complete -c mw -f -n '__fish_use_subcommand' -a sync-mempalace -d 'mirror memories into a MemPalace server'
complete -c mw -f -n '__fish_use_subcommand' -a git-fix -d 'diagnose the last failed git command'
complete -c mw -f -n '__fish_use_subcommand' -a github -d 'preview or manage GitHub snapshots'
complete -c mw -f -n '__fish_use_subcommand' -a context -d 'print a compact digest for an AI agent'
complete -c mw -f -n '__fish_use_subcommand' -a agent -d 'export a session as text to paste into an agent'
complete -c mw -f -n '__fish_use_subcommand' -a ask -d 'package the last failure for your chat AI'
complete -c mw -f -n '__fish_use_subcommand' -a doctor -d 'check the install, hooks, MCP server, and integrations'
complete -c mw -f -n '__fish_use_subcommand' -a global -d 'auto-record every new terminal (on/off/status)'
complete -c mw -f -n '__fish_use_subcommand' -a hooks -d 'always-on lightweight command capture'
complete -c mw -f -n '__fish_use_subcommand' -a integrate -d 'configure client memory access, hooks, and skills'
complete -c mw -f -n '__fish_use_subcommand' -a recall -d 'notes and warnings shown to agents, and what followed'

# ---- list / timeline / recall ----
complete -c mw -n '__fish_seen_subcommand_from list' -l project -r -d 'scope by project'
complete -c mw -n '__fish_seen_subcommand_from list' -l machine -r -d 'scope by machine'
complete -c mw -n '__fish_seen_subcommand_from list' -l since -r -d 'relative time window (7d, 24h)'
complete -c mw -n '__fish_seen_subcommand_from timeline' -l project -r -d 'scope by project'
complete -c mw -n '__fish_seen_subcommand_from timeline' -l after -r -d 'events after this date'
complete -c mw -n '__fish_seen_subcommand_from timeline' -l before -r -d 'events before this date'
complete -c mw -n '__fish_seen_subcommand_from timeline' -l type -r -d 'event type, such as command'
complete -c mw -n '__fish_seen_subcommand_from timeline' -l limit -r -d 'how many entries to show'
complete -c mw -n '__fish_seen_subcommand_from recall' -l limit -r -d 'how many entries to list'

# ---- rm / share: the kind of item ----
complete -c mw -f -n '__fish_seen_subcommand_from rm share; and __mw_no_sub_of session command' -a session -d 'a recorded session'
complete -c mw -f -n '__fish_seen_subcommand_from rm share; and __mw_no_sub_of session command' -a command -d 'a recorded command run'

# ---- case ----
complete -c mw -f -n '__fish_seen_subcommand_from case; and __mw_no_sub_of create show list export' -a create -d 'document a case from recorded commands'
complete -c mw -f -n '__fish_seen_subcommand_from case; and __mw_no_sub_of create show list export' -a show -d 'show one case file'
complete -c mw -f -n '__fish_seen_subcommand_from case; and __mw_no_sub_of create show list export' -a list -d 'list case files'
complete -c mw -f -n '__fish_seen_subcommand_from case; and __mw_no_sub_of create show list export' -a export -d 'write a case file as markdown'
complete -c mw -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l title -r -d 'case title'
complete -c mw -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l command-ids -r -d 'comma-separated command ids'
complete -c mw -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l observations -r -d 'what was observed'
complete -c mw -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l conclusion -r -d 'conclusion'
complete -c mw -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l unresolved -r -d 'unresolved questions'
complete -c mw -f -n '__fish_seen_subcommand_from case; and __fish_seen_subcommand_from create' -l status -r -a 'open resolved closed' -d 'case status'

# ---- recipe ----
complete -c mw -f -n '__fish_seen_subcommand_from recipe; and __mw_no_sub_of save list show copy' -a save -d 'save chosen recorded runs as a recipe'
complete -c mw -f -n '__fish_seen_subcommand_from recipe; and __mw_no_sub_of save list show copy' -a list -d 'list saved recipes'
complete -c mw -f -n '__fish_seen_subcommand_from recipe; and __mw_no_sub_of save list show copy' -a show -d 'show one recipe and its source runs'
complete -c mw -f -n '__fish_seen_subcommand_from recipe; and __mw_no_sub_of save list show copy' -a copy -d 'print the recorded arguments of a recipe as JSON'
complete -c mw -n '__fish_seen_subcommand_from recipe; and __fish_seen_subcommand_from save' -l run -r -d 'source run ids, comma separated'
complete -c mw -n '__fish_seen_subcommand_from recipe; and __fish_seen_subcommand_from save' -l description -r -d 'what the recipe is for'
complete -c mw -n '__fish_seen_subcommand_from recipe; and __fish_seen_subcommand_from save' -l criteria -r -d 'what success looks like'
complete -c mw -n '__fish_seen_subcommand_from recipe; and __fish_seen_subcommand_from save' -l cwd -r -a '(__fish_complete_directories)' -d 'working directory to record'

# ---- memory ----
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a publish -d 'write the lessons of this repository to .memorywhale/lessons.md'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a adopt -d 'read .memorywhale/lessons.md into the review queue'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a suggest -d 'draft a lesson for each error that came back on three or more days'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a pending -d 'list agent-written lessons waiting for review'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a approve -d 'approve a pending lesson'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a reject -d 'delete a pending lesson'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a evidence -d 'what was observed about each lesson, with a verdict'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __fish_seen_subcommand_from evidence' -l json -d 'print the evidence as JSON'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a stale -d 'retire an outdated lesson'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a supersede -d 'replace an old lesson with a newer one'
complete -c mw -f -n '__fish_seen_subcommand_from memory; and __mw_no_sub_of publish adopt suggest pending approve reject evidence stale supersede compact' -a compact -d 'preview or apply conservative evidence compaction'
complete -c mw -n '__fish_seen_subcommand_from memory; and __fish_seen_subcommand_from compact' -l apply -d 'apply the previewed compaction policy'
complete -c mw -n '__fish_seen_subcommand_from memory; and __fish_seen_subcommand_from compact' -l min-session-bytes -r -d 'minimum transcript bytes'
complete -c mw -n '__fish_seen_subcommand_from memory; and __fish_seen_subcommand_from compact' -l stale-days -r -d 'age threshold in days'
complete -c mw -n '__fish_seen_subcommand_from memory; and __fish_seen_subcommand_from compact' -l max-output-bytes -r -d 'retained command output bound'

# ---- playbook ----
complete -c mw -n '__fish_seen_subcommand_from playbook' -l repo -r -a '(__fish_complete_directories)' -d 'a directory inside the repository'
complete -c mw -f -n '__fish_seen_subcommand_from playbook' -l limit -r -d 'how many lessons at most'
complete -c mw -f -n '__fish_seen_subcommand_from playbook' -l max-chars -r -d 'how many characters of lessons at most'
complete -c mw -n '__fish_seen_subcommand_from playbook; and not __fish_seen_argument -l explain -l json -l into' -l into -rF -d 'keep the block current in this file'
# `--explain`, `--json` and `--into` do not combine: offer none once one is typed.
complete -c mw -f -n '__fish_seen_subcommand_from playbook; and not __fish_seen_argument -l explain -l json -l into' -l explain -d 'say why each lesson is shown or left out'
complete -c mw -f -n '__fish_seen_subcommand_from playbook; and not __fish_seen_argument -l explain -l json -l into' -l json -d 'emit machine-readable results'

# ---- knowledge ----
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a import -d 'propose statements from your past conversations'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a pending -d 'list statements waiting for review'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a approve -d 'approve statements for use'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a keep -d 'approve statements but keep them private'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a reject -d 'reject statements so they are not proposed again'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a add -d 'add a statement yourself'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a list -d 'list stored statements'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a search -d 'search approved statements'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a export -d 'print or write approved statements as context'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a rm -d 'delete a statement'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __mw_no_sub_of import pending approve keep reject add list search export rm doctor' -a doctor -d 'count statements by state'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from import' -rF -d 'a conversation file, export, or Waku home'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from approve keep reject' -a all -d 'every statement in the queue'
complete -c mw -f -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from add' -l kind -r -a 'preference profile project decision workflow' -d 'knowledge kind'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from add' -l project -r -d 'scope by project'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from add' -l private -d 'mark as private'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from search' -l project -r -d 'scope by project'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from search' -l private -d 'include private statements'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from export' -l project -r -d 'scope by project'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from export' -l client -r -d 'target client name'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from export' -l into -rF -d 'instruction file to write the block into'
complete -c mw -n '__fish_seen_subcommand_from knowledge; and __fish_seen_subcommand_from export' -l private -d 'include private statements'

# ---- feedback ----
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __mw_no_sub_of add list show undo' -a add -d 'record feedback for a memory'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __mw_no_sub_of add list show undo' -a list -d 'list recorded feedback'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __mw_no_sub_of add list show undo' -a show -d 'show one feedback record'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __mw_no_sub_of add list show undo' -a undo -d 'reverse one feedback record'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __fish_seen_subcommand_from add' -a helpful -d 'the memory helped'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __fish_seen_subcommand_from add' -a irrelevant -d 'the memory did not apply'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __fish_seen_subcommand_from add' -a outdated -d 'the memory is stale'
complete -c mw -f -n '__fish_seen_subcommand_from feedback; and __fish_seen_subcommand_from add' -a contradicted -d 'the memory was wrong'

# ---- global / hooks / github / retention / contradictions ----
complete -c mw -f -n '__fish_seen_subcommand_from global; and __mw_no_sub_of on off status' -a on -d 'auto-record every new terminal'
complete -c mw -f -n '__fish_seen_subcommand_from global; and __mw_no_sub_of on off status' -a off -d 'stop auto-recording'
complete -c mw -f -n '__fish_seen_subcommand_from global; and __mw_no_sub_of on off status' -a status -d 'show the current mode'
# Use the argument position so aliases like cmd.exe also end completion.
function __mw_hooks_at
    set -l words (commandline -opc)
    test (count $words) -eq $argv[1]; or return 1
    test "$words[2]" = hooks; or return 1
    test $argv[1] -eq 2; or contains -- "$words[3]" install uninstall remove status
end

complete -c mw -f -n '__mw_hooks_at 2' -a install -d 'wire lightweight capture into the shell rc'
complete -c mw -f -n '__mw_hooks_at 2' -a uninstall -d 'remove the capture hook'
complete -c mw -f -n '__mw_hooks_at 2' -a remove -d 'remove the capture hook'
complete -c mw -f -n '__mw_hooks_at 2' -a status -d 'show hook status'
complete -c mw -f -n '__mw_hooks_at 3' -a 'bash zsh fish pwsh powershell cmd' -d 'hook shell'
complete -c mw -f -n '__fish_seen_subcommand_from hooks'
complete -c mw -f -n '__fish_seen_subcommand_from github; and __mw_no_sub_of context import-pr search compare delete' -a 'context import-pr search compare delete'
complete -c mw -f -n '__fish_seen_subcommand_from retention; and __mw_no_sub_of report' -a report -d 'read-only inventory of the local store'
complete -c mw -f -n '__fish_seen_subcommand_from contradictions; and __mw_no_sub_of list confirm reject' -a list -d 'list contradiction flags'
complete -c mw -f -n '__fish_seen_subcommand_from contradictions; and __mw_no_sub_of list confirm reject' -a confirm -d 'mark a flag confirmed (memories are untouched)'
complete -c mw -f -n '__fish_seen_subcommand_from contradictions; and __mw_no_sub_of list confirm reject' -a reject -d 'mark a flag rejected (memories are untouched)'

# ---- integrate ----
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a claude -d 'Claude Code hook, skill, and MCP'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a claude-code -d 'Claude Code hook, skill, and MCP'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a rho -d 'Rho hook, skill, and MCP'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a codex -d 'Codex MCP registration'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a cursor -d 'Cursor MCP registration and optional capture'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a gemini -d 'Gemini MCP registration and optional capture'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a pi -d 'Pi MCP registration and optional capture extension'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a hermes -d 'register mw-mcp in Hermes Agent'
complete -c mw -f -n '__fish_seen_subcommand_from integrate; and __mw_no_sub_of claude claude-code rho codex cursor gemini pi hermes delphin' -a delphin -d 'check Delphin and print its recording command'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from claude claude-code' -l revert -d 'remove the integration without deleting memory'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from claude claude-code' -l on -r -a '(__fish_print_hostnames)' -d 'add another machine'"'"'s memory as a second MCP server over ssh'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from rho' -l revert -d 'remove the integration without deleting memory'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from rho' -l http -r -d 'use mw-serve POST /mcp instead of stdio'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from rho' -l token -r -d 'HTTP MCP token; requires --http'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l config -rF -d 'MCP configuration file'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l capture -d 'opt in to local shell capture only'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l hooks-file -rF -d 'hooks JSON file'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l dry-run -d 'preview without writing'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l check -d 'check the installed registration'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from codex cursor gemini' -l revert -d 'remove the owned registration'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from rho codex cursor' -l skill -rF -d 'install a local skill only'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from rho codex cursor' -l skills-dir -r -a '(__fish_complete_directories)' -d 'skill destination directory'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from pi' -l capture -d 'also install the Pi capture extension'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from pi' -l config -rF -d 'MCP configuration file'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from pi' -l dry-run -d 'preview without writing'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from pi' -l check -d 'check the installed integration'
complete -c mw -n '__fish_seen_subcommand_from integrate; and __fish_seen_subcommand_from pi' -l revert -d 'remove what was installed'

# ---- sync-mempalace / pet / ask / context ----
complete -c mw -n '__fish_seen_subcommand_from sync-mempalace' -l wing -r -d 'name of the MemPalace wing'
complete -c mw -n '__fish_seen_subcommand_from sync-mempalace' -l limit -r -d 'max memories to sync'
complete -c mw -n '__fish_seen_subcommand_from sync-mempalace' -l dry-run -d 'print the plan without contacting the server'
complete -c mw -n '__fish_seen_subcommand_from pet' -l watch -d 'animate the whale whose mood reflects your store'
complete -c mw -n '__fish_seen_subcommand_from tui' -l pick -d 'print the chosen command for the shell (Ctrl-X M)'
complete -c mw -f -n '__fish_seen_subcommand_from ask' -l chat -r -a 'chatgpt claude gemini' -d 'which chat to open'
complete -c mw -n '__fish_seen_subcommand_from ask' -l session -d 'append the tail of the current session'
complete -c mw -n '__fish_seen_subcommand_from ask' -l preview -d 'print the prompt without copying or opening a browser'
complete -c mw -n '__fish_seen_subcommand_from ask' -l no-open -d 'do not open the browser'
complete -c mw -n '__fish_seen_subcommand_from context' -l last-error -d 'only the most recent failure'
complete -c mw -n '__fish_seen_subcommand_from context' -l limit -r -d 'max results'

# ---- handoff / prune / remember ----
complete -c mw -n '__fish_seen_subcommand_from handoff' -l ids -r -d 'run ids, comma separated (c:ID, s:ID)'
complete -c mw -f -n '__fish_seen_subcommand_from handoff' -l format -r -a 'markdown json' -d 'handoff format'
complete -c mw -n '__fish_seen_subcommand_from handoff' -l output -rF -d 'destination file'
complete -c mw -n '__fish_seen_subcommand_from prune' -l min-bytes -r -d 'delete sessions under this size'
complete -c mw -f -n '__fish_seen_subcommand_from prune' -l older-than -r -a '7d 24h 2w' -d 'delete items older than this window'
complete -c mw -n '__fish_seen_subcommand_from prune' -l dry-run -d 'print what would be deleted'
complete -c mw -n '__fish_seen_subcommand_from remember' -l force -d 'save even on a near-duplicate warning'

# ---- import / snapshot: files ----
complete -c mw -n '__fish_seen_subcommand_from import snapshot' -rF -d 'bundle or store file'

# ---- push / pull: ssh hosts ----
complete -c mw -f -n '__fish_seen_subcommand_from push; or __fish_seen_subcommand_from pull' -a '(__fish_print_hostnames)' -d 'ssh host'

# ---- search ----
complete -c mw -n '__mw_search' -l explain -d 'show ranking reasons'
complete -c mw -f -n '__mw_search' -l mode -r -a 'evidence lessons recipes failures' -d 'result mode'
complete -c mw -f -n '__mw_search' -l ranking -r -a 'default bayesian' -d 'ranking method'
complete -c mw -n '__mw_search' -l use-feedback -d 'boost by recorded feedback'
complete -c mw -f -n '__mw_search' -l on -r -a '(__fish_print_hostnames)' -d 'run the search on another machine over SSH'
complete -c mw -n '__mw_search' -l project -r -d 'scope by project'
complete -c mw -n '__mw_search' -l machine -r -d 'scope by machine'
complete -c mw -n '__mw_search' -l since -r -d 'relative time window (7d, 24h)'
complete -c mw -f -n '__mw_search' -a 'agent:claude' -d 'Claude command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:rho' -d 'Rho command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:cursor' -d 'Cursor command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:codewhale' -d 'Codewhale command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:codex' -d 'Codex command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:gemini' -d 'Gemini command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:pi' -d 'Pi command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:kiro' -d 'Kiro command provenance'
complete -c mw -f -n '__mw_search' -a 'agent:terminal' -d 'manual or legacy provenance'
complete -c mw -f -n '__mw_search' -a 'source:command' -d 'command source'
complete -c mw -f -n '__mw_search' -a 'source:session' -d 'session source'
complete -c mw -f -n '__mw_search' -a 'source:note' -d 'note source'
complete -c mw -f -n '__mw_search' -a 'source:document' -d 'document source'
complete -c mw -f -n '__mw_search' -a 'source:conversation' -d 'conversation source'
complete -c mw -f -n '__mw_search' -a 'tag:' -d 'tag filter'
complete -c mw -f -n '__mw_search' -a 'after:' -d 'after YYYY-MM-DD'
complete -c mw -f -n '__mw_search' -a 'before:' -d 'before YYYY-MM-DD'
complete -c mw -f -n '__mw_search' -a 'limit:' -d 'result limit'

# `mw recap` takes at most one date option and one format option.
function __mw_is_recap
    set -l cmd (commandline -opc)
    test (count $cmd) -ge 2; and test "$cmd[2]" = recap
end
complete -c mw -n '__mw_is_recap' -f
complete -c mw -n '__fish_seen_subcommand_from recap; and not __fish_seen_argument -l yesterday -l week' -l yesterday -d 'previous local day'
complete -c mw -n '__fish_seen_subcommand_from recap; and not __fish_seen_argument -l yesterday -l week' -l week -d 'last seven local dates'
complete -c mw -n '__mw_is_recap; and not __fish_seen_argument -l json -l markdown' -l json -d 'emit machine-readable results'
complete -c mw -n '__mw_is_recap; and not string length -q -- (commandline -ct); and not __fish_seen_argument -l yesterday -l week' -f -a "'--yesterday'" -d 'previous local day'
complete -c mw -n '__mw_is_recap; and not string length -q -- (commandline -ct); and not __fish_seen_argument -l yesterday -l week' -f -a "'--week'" -d 'last seven local dates'
complete -c mw -n '__mw_is_recap; and not string length -q -- (commandline -ct); and not __fish_seen_argument -l json -l markdown' -f -a "'--json'" -d 'emit machine-readable results'
complete -c mw -n '__fish_seen_subcommand_from health' -l json -d 'emit machine-readable results'
complete -c mw -n '__fish_seen_subcommand_from onboard; and not __fish_seen_argument -l json' -l json -d 'emit machine-readable results'
complete -c mw -f -n '__fish_seen_subcommand_from preview; and __mw_no_sub_of get_context recent_errors search_memory similar_failures stats' -a 'get_context recent_errors search_memory similar_failures stats'
