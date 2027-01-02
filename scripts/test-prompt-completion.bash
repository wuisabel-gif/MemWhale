#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMPLETION="${1:-$SCRIPT_DIR/../linux/completions/mw.bash}"

# shellcheck source=../linux/completions/mw.bash
source "$COMPLETION"

assert_prompt() {
  local expected="$1"
  shift
  COMP_WORDS=(mw prompt "$@")
  COMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))
  COMPREPLY=()
  local rc=0
  _mw_complete || rc=$?
  if [ "$rc" -gt 1 ]; then
    printf 'FAIL: _mw_complete exited %d for [%s]\n' "$rc" "${COMP_WORDS[*]}" >&2
    exit 1
  fi
  local actual=""
  if [ "${#COMPREPLY[@]}" -gt 0 ]; then
    actual="$(printf '%s\n' "${COMPREPLY[@]}" | LC_ALL=C sort | paste -sd ',' -)"
  fi
  if [ "$actual" != "$expected" ]; then
    printf 'FAIL: [%s] expected=%s actual=%s\n' "${COMP_WORDS[*]}" "$expected" "$actual" >&2
    exit 1
  fi
}

# After a standalone `--`, literal text must get no completions (even with earlier flags or `--shell`).
assert_prompt "" "--" "--me"
assert_prompt "" "--explain" "--" "--me"
assert_prompt "" "--" "--shell" ""
assert_prompt "" "--explain" "--" "--shell" "p"

# Before `--`, normal flag and language completions keep working.
assert_prompt "--memory" "--me"
assert_prompt "--examples,--explain,--explain-to" "--ex"
assert_prompt "--explain,--explain-to" "--exp"
assert_prompt "--explain-to" "--explain-"
assert_prompt "" "--explain-to" "--ex"
assert_prompt "ja" "--practice" "--language" "j"
assert_prompt "de,en,es,fr,ja,pt,zh" "--lookup" "--language" ""
