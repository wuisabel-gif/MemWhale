#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMPLETION="${1:-$SCRIPT_DIR/../linux/completions/mw.bash}"

# shellcheck source=../linux/completions/mw.bash
source "$COMPLETION"

assert_recap() {
  local expected="$1"
  shift
  COMP_WORDS=(mw recap "$@")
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

assert_recap "--json,--markdown,--week,--yesterday" ""
assert_recap "--json,--markdown" "--week" ""
assert_recap "--json,--markdown" "--yesterday" ""
assert_recap "--week,--yesterday" "--json" ""
assert_recap "--week,--yesterday" "--markdown" ""
assert_recap "" "--week" "--json" ""
assert_recap "" "--json" "--week" ""
assert_recap "" "--week" "--markdown" ""
assert_recap "" "--yesterday" "--json" ""
assert_recap "" "--json" "--yesterday" ""
assert_recap "" "--markdown" "--week" ""
assert_recap "" "--markdown" "--yesterday" ""
assert_recap "--json" "--j"
assert_recap "--markdown" "--m"
assert_recap "--week" "--json" "--w"
assert_recap "--yesterday" "--json" "--y"
assert_recap "--json" "--week" "--j"
assert_recap "--markdown" "--week" "--m"
assert_recap "" "--week" "--y"
assert_recap "" "--json" "--j"
assert_recap "" "--json" "--m"
assert_recap "" "--markdown" "--j"
assert_recap "" "--markdown" "--m"
assert_recap "" "--q"
assert_recap "--json,--markdown" "--week" "--yesterday" ""
assert_recap "--week,--yesterday" "--json" "--json" ""
assert_recap "--json,--markdown,--week,--yesterday" "--weekly" ""
