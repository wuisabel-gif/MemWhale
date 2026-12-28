#!/usr/bin/env bash
# Offline completion regression checks; never invokes mw or reads client configs.
set -eo pipefail
cd "$(dirname "$0")/.."
source linux/completions/mw.bash
source linux/completions/mw-extra.bash

complete_words() {
  local function_name=$1
  shift
  COMP_WORDS=("$@")
  COMP_CWORD=$((${#COMP_WORDS[@]} - 1))
  COMPREPLY=()
  "$function_name"
}
has() {
  local reply
  for reply in "${COMPREPLY[@]}"; do
    [ "$reply" != "$1" ] || return 0
  done
  printf 'Missing completion: %s\n' "$1" >&2
  exit 1
}
lacks() {
  local reply
  for reply in "${COMPREPLY[@]}"; do
    if [ "$reply" = "$1" ]; then
      printf 'Unexpected completion: %s\n' "$1" >&2
      exit 1
    fi
  done
}

complete_words _mw_complete mw integrate ''
for client in claude claude-code rho hermes codex cursor gemini pi delphin; do has "$client"; done
complete_words _mw_complete mw integrate del
has delphin
complete_words _mw_complete mw integrate delphin ''
for flag in --config --capture --skill; do lacks "$flag"; done
complete_words _mw_complete mw integrate claude ''
has --on
has --revert
for client in cursor codex; do
  complete_words _mw_complete mw integrate "$client" ''
  for flag in --config --capture --skill --dry-run --check --revert; do has "$flag"; done
done
complete_words _mw_complete mw integrate gemini ''
for flag in --config --capture --dry-run --check --revert; do has "$flag"; done
lacks --skill
complete_words _mw_complete mw integrate pi ''
for flag in --config --capture --dry-run --check --revert; do has "$flag"; done
lacks --skill
complete_words _mw_complete mw integrate pi --capture ''
for flag in --config --dry-run --check --revert; do has "$flag"; done
for flag in --skill --hooks-file --capture; do lacks "$flag"; done
complete_words _mw_complete mw integrate pi --config linux/man/mw-rem
has linux/man/mw-remember.1
for client in cursor codex gemini; do
  complete_words _mw_complete mw integrate "$client" --capture ''
  for flag in --hooks-file --dry-run --check --revert; do has "$flag"; done
  for flag in --config --skill --capture; do lacks "$flag"; done
  complete_words _mw_complete mw integrate "$client" --capture --hooks-file linux/man/mw-rem
  has linux/man/mw-remember.1
done
complete_words _mw_complete mw integrate gemini --skill linux/man/mw.1 ''
lacks --skills-dir
for client in cursor codex rho; do
  complete_words _mw_complete mw integrate "$client" --skill linux/man/mw.1 ''
  for flag in --skills-dir --dry-run --check --revert; do has "$flag"; done
  for flag in --capture --config --http; do lacks "$flag"; done
  complete_words _mw_complete mw integrate "$client" --skill linux/man/mw-rem
  has linux/man/mw-remember.1
  complete_words _mw_complete mw integrate "$client" --skill skill.md --skills-dir linux/comp
  has linux/completions
done
complete_words _mw_complete mw integrate cursor --config linux/man/mw-rem
has linux/man/mw-remember.1
complete_words _mw_complete mw integrate rho ''
for flag in --http --token --revert --skill; do has "$flag"; done
complete_words _mw_complete mw integrate rho --http ''
has http://127.0.0.1:7071/mcp
complete_words _mw_complete mw integrate claude ''
has --revert

COMP_WORDBREAKS=' :'
complete_words _mw_complete mw search agent:cu
has cursor
complete_words _mw_complete mw search agent: cu
has cursor
complete_words _mw_complete mw search agent : cu
has cursor
COMP_WORDBREAKS=' '
complete_words _mw_complete mw search agent:cu
has agent:cursor
complete_words _mw_complete mw search agent:co
has agent:codewhale
complete_words _mw_complete mw search --
for flag in --mode --ranking --use-feedback --on; do has "$flag"; done
complete_words _mw_complete mw search --mode ''
for value in evidence lessons recipes failures; do has "$value"; done
lacks --explain
complete_words _mw_complete mw search --ranking ''
for value in default bayesian; do has "$value"; done
# Hosts come from ~/.ssh/config, so point HOME at a made-up one.
real_home="$HOME"
HOME="$(mktemp -d)"
mkdir "$HOME/.ssh"
printf 'Host lab-box jetson\nHost *.internal\n' > "$HOME/.ssh/config"
for cmd in 'search --on' push pull; do
  complete_words _mw_complete mw $cmd ''
  has lab-box
  has jetson
  lacks '*.internal'
done
complete_words _mw_complete mw search --on j
has jetson
lacks lab-box
complete_words _mw_complete mw integrate claude --on ''
has jetson
has lab-box
rm "$HOME/.ssh/config"
complete_words _mw_complete mw search --on ''
[ "${#COMPREPLY[@]}" -eq 0 ] || { printf 'Unexpected completions after --on without an ssh config\n' >&2; exit 1; }
HOME="$real_home"
complete_words _mw_complete mw ''
for cmd in feedback case; do has "$cmd"; done
complete_words _mw_complete mw feedback ''
for sub in add list show undo; do has "$sub"; done
complete_words _mw_complete mw feedback add 12 ''
for kind in helpful irrelevant outdated contradicted; do has "$kind"; done
complete_words _mw_complete mw case ''
for sub in create show list export; do has "$sub"; done
complete_words _mw_complete mw case create ''
for flag in --title --command-ids --observations --conclusion --unresolved --status; do has "$flag"; done
complete_words _mw_complete mw case create --status ''
for value in open resolved closed; do has "$value"; done
complete_words _mw_remember_complete mw-remember --from-hook ''
for client in claude codex gemini kiro pi rho cursor codewhale; do has "$client"; done
complete_words _mw_remember_complete mw-remember --before-hook ''
for client in claude codex kiro pi; do has "$client"; done
lacks rho
complete_words _mw_remember_complete mw-remember ''
for flag in --cwd --exit-code --stdout --stderr --notes --capture-kind --from-hook --before-hook --help --; do has "$flag"; done
complete_words _mw_view_complete mw-view ''
for flag in session command --no-open --output -o --help -h; do has "$flag"; done
complete_words _mw_view_complete mw-view session 1 --out
has --output
for option in --output -o; do
  complete_words _mw_view_complete mw-view command 1 "$option" linux/man/mw-rem
  has linux/man/mw-remember.1
done
complete_words _mw_screenshot_complete mw-screenshot ''
for flag in --command-run-id --run-id --notes --cwd --output -o --help -h; do has "$flag"; done
complete_words _mw_screenshot_complete mw-screenshot --output linux/man/mw-rem
has linux/man/mw-remember.1
complete_words _mw_screenshot_complete mw-screenshot --cwd linux/com
has linux/completions
complete_words _mw_screenshot_complete mw-screenshot --command-run-id ''
[ "${#COMPREPLY[@]}" -eq 0 ] || { printf 'Unexpected completions after --command-run-id\n' >&2; exit 1; }
complete_words _mw_recover_complete mw-recover --
has --quiet

# The six commands added in issue #648 complete in both shells.
complete_words _mw_complete mw ''
for cmd in compare timeline recall recipe retention contradictions; do has "$cmd"; done
complete_words _mw_complete mw rec
has recall
has recipe
complete_words _mw_complete mw recipe ''
for sub in save list show copy; do has "$sub"; done
complete_words _mw_complete mw recipe save ''
for flag in --run --description --cwd --criteria; do has "$flag"; done
complete_words _mw_complete mw retention ''
has report
lacks --older-than
complete_words _mw_complete mw contradictions ''
for sub in list confirm reject; do has "$sub"; done
complete_words _mw_complete mw timeline ''
for flag in --project --after --before --type --limit; do has "$flag"; done
complete_words _mw_complete mw github ''
for action in context import-pr search compare delete; do has "$action"; done

complete_words _mw_complete mw recall ''
has --limit

complete_words _mw_complete mw checkpoint ''
for action in create list inspect verify compare restore delete; do has "$action"; done

# `mw --shell` (Windows) completes its name and offers the three shells.
complete_words _mw_complete mw --sh || true # no match must reach `has`, not abort under set -e
has --shell
complete_words _mw_complete mw --shell ''
for shell in pwsh powershell cmd; do has "$shell"; done

# zsh dispatches the value at word three, after the top-level flag parser.
if command -v zsh >/dev/null; then
  zsh -fc '
    words=(mw --shell "")
    CURRENT=3
    _values() { offered="$*" }
    source linux/completions/_mw
    [[ $offered == "shell pwsh powershell cmd" ]]
  '
fi

# All nine `mw memory` actions from `mw --help` complete in bash.
complete_words _mw_complete mw memory ''
for action in publish adopt suggest pending approve reject stale supersede compact; do has "$action"; done
printf 'Cursor completion regression checks passed.\n'
