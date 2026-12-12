# bash completion for the MemoryWhale helper binaries: mw-run, mw-remember,
# mw-serve, mw-view, mw-screenshot, mw-recover. (Completion for `mw` itself lives in mw.bash.)
# The MemoryWhale installer copies this file under each command name so
# bash-completion's on-demand loader picks it up.

_mw_serve_complete() {
  COMPREPLY=()
  case "${COMP_WORDS[COMP_CWORD-1]}" in
    --host|--port|--token) return ;;
  esac
  COMPREPLY=( $(compgen -W "--lan --host --port --token --print-token --api --help" -- "${COMP_WORDS[COMP_CWORD]}") )
}
complete -F _mw_serve_complete mw-serve

_mw_run_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}" prev="${COMP_WORDS[COMP_CWORD-1]}"
  case "$prev" in
    --cwd) COMPREPLY=( $(compgen -d -- "$cur") ); return ;;
  esac
  case "$cur" in
    -*) COMPREPLY=( $(compgen -W "--cwd --notes --help --" -- "$cur") ) ;;
    *)  COMPREPLY=( $(compgen -c -- "$cur") ) ;;
  esac
}
complete -F _mw_run_complete mw-run

_mw_remember_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}" prev="${COMP_WORDS[COMP_CWORD-1]}"
  case "$prev" in
    --cwd) COMPREPLY=( $(compgen -d -- "$cur") ); return ;;
    --from-hook) COMPREPLY=( $(compgen -W "claude codex gemini kiro pi rho cursor codewhale" -- "$cur") ); return ;;
    --before-hook) COMPREPLY=( $(compgen -W "claude codex kiro pi" -- "$cur") ); return ;;
    --capture-kind) COMPREPLY=( $(compgen -W "full hook" -- "$cur") ); return ;;
  esac
  COMPREPLY=( $(compgen -W "--cwd --exit-code --stdout --stderr --notes --capture-kind --command-from-env --from-hook --before-hook --help --" -- "$cur") )
}
complete -F _mw_remember_complete mw-remember

_mw_view_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}" prev="${COMP_WORDS[COMP_CWORD-1]}"
  local choices="--no-open --output -o --help -h"
  COMPREPLY=()
  case "$prev" in
    --output|-o)
      local path native_filenames=0
      if compopt -o filenames 2>/dev/null; then
        native_filenames=1
      fi
      while IFS= read -r path; do
        if [ "$native_filenames" -eq 0 ]; then
          printf -v path '%q' "$path"
        fi
        COMPREPLY+=("$path")
      done < <(compgen -f -- "$cur")
      return
      ;;
  esac
  if [ "$COMP_CWORD" -eq 1 ]; then
    choices="session command $choices"
  fi
  COMPREPLY=( $(compgen -W "$choices" -- "$cur") )
}
complete -F _mw_view_complete mw-view

_mw_screenshot_complete() {
  local cur="${COMP_WORDS[COMP_CWORD]}" prev="${COMP_WORDS[COMP_CWORD-1]}"
  COMPREPLY=()
  case "$prev" in
    --command-run-id|--run-id|--notes) return ;;
    --cwd) COMPREPLY=( $(compgen -d -- "$cur") ); return ;;
    --output|-o) COMPREPLY=( $(compgen -f -- "$cur") ); return ;;
  esac
  COMPREPLY=( $(compgen -W "--command-run-id --run-id --notes --cwd --output -o --help -h" -- "$cur") )
}
complete -F _mw_screenshot_complete mw-screenshot

_mw_recover_complete() {
  COMPREPLY=( $(compgen -W "--quiet" -- "${COMP_WORDS[COMP_CWORD]}") )
}
complete -F _mw_recover_complete mw-recover
