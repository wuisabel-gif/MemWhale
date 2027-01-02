# bash completion for mw (MemoryWhale).
# Install:  cp mw.bash ~/.local/share/bash-completion/completions/mw
#       or: source it from ~/.bashrc

# Host names from ~/.ssh/config, wildcard patterns left out.
_mw_ssh_hosts() {
  sed -n 's/^[Hh]ost[[:space:]]\{1,\}\(.*\)/\1/p' "$HOME/.ssh/config" 2>/dev/null | tr ' ' '\n' | grep -v '[*?]'
}

_mw_complete() {
  local cur prev
  cur="${COMP_WORDS[COMP_CWORD]}"
  prev="${COMP_WORDS[COMP_CWORD-1]}"
  COMPREPLY=()

  if [ "$COMP_CWORD" -eq 1 ]; then
    COMPREPLY=( $(compgen -W "\
list show mark remember memory knowledge playbook rm prune audit share handoff discard replay demo \
export import push pull checkpoint snapshot context prompt agent ask search explain link unlink links \
pet tui sync-mempalace git-fix github doctor global status hooks integrate feedback case \
compare timeline recall recipe retention contradictions recap health preview onboard \
--live --autosave --notes --shell --version --help" -- "$cur") )
    return
  fi

  if [ "${COMP_WORDS[1]}" = "prompt" ]; then
    local i
    for ((i = 2; i < COMP_CWORD; i++)); do
      if [ "${COMP_WORDS[i]}" = "--" ]; then
        return
      fi
    done
  fi

  if [ "$prev" = "--shell" ]; then
    COMPREPLY=( $(compgen -W "pwsh powershell cmd" -- "$cur") )
    return
  fi

  case "${COMP_WORDS[1]}" in
    prompt)
      local options="--explain --explain-to --examples --learn --model --memory"
      if [ "$COMP_CWORD" -eq 2 ]; then
        options="$options --lookup --practice --teach --vocabulary --forget --help"
      elif [[ "${COMP_WORDS[2]}" = --lookup || "${COMP_WORDS[2]}" = --practice ]]; then
        case "$prev" in
          --lookup|--practice) options="--language" ;;
          --language) options="en es fr de pt zh ja" ;;
          *) return ;;
        esac
      elif [[ "$prev" = --model || "$prev" = --explain-to || "$cur" != -* ]]; then
        return
      fi
      COMPREPLY=( $(compgen -W "$options" -- "$cur" || true) )
      ;;
    playbook)
      case "$prev" in
        --repo) COMPREPLY=( $(compgen -d -- "$cur") ) ;;
        --into) COMPREPLY=( $(compgen -f -- "$cur") ) ;;
        --limit|--max-chars) ;;
        *) COMPREPLY=( $(compgen -W "--repo --limit --max-chars --explain --json --into" -- "$cur") ) ;;
      esac
      ;;
    recap|health|preview|onboard)
      if [ "${COMP_WORDS[1]}" = "recap" ] && [ "$COMP_CWORD" -ge 2 ]; then
        local options=""
        local i date_used=0 format_used=0
        for ((i = 2; i < COMP_CWORD; i++)); do
          case "${COMP_WORDS[i]}" in
            --yesterday|--week) date_used=1 ;;
            --json|--markdown) format_used=1 ;;
          esac
        done
        if [ "$date_used" -eq 0 ]; then
          options="--yesterday --week"
        fi
        if [ "$format_used" -eq 0 ]; then
          options="${options:+$options }--json --markdown"
        fi
        if [ -n "$options" ]; then
          COMPREPLY=( $(compgen -W "$options" -- "$cur" || true) )
        fi
      elif [ "$COMP_CWORD" -eq 2 ]; then
        local options
        case "${COMP_WORDS[1]}" in
          health|onboard) options="--json" ;;
          preview) options="get_context recent_errors search_memory similar_failures stats" ;;
        esac
        COMPREPLY=( $(compgen -W "$options" -- "$cur") )
      fi
      ;;
    recipe)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "save list show copy" -- "$cur") )
      else
        case "${COMP_WORDS[2]}" in
          save)
            case "$prev" in
              --run|--description|--cwd|--criteria) return ;;
            esac
            COMPREPLY=( $(compgen -W "--run --description --cwd --criteria" -- "$cur") )
            ;;
        esac
      fi
      ;;
    retention)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "report" -- "$cur") )
      fi
      ;;
    contradictions)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "list confirm reject" -- "$cur") )
      fi
      ;;
    timeline)
      case "$prev" in
        --project|--after|--before|--type|--limit) return ;;
      esac
      COMPREPLY=( $(compgen -W "--project --after --before --type --limit" -- "$cur") )
      ;;
    recall)
      case "$prev" in
        --limit) return ;;
      esac
      COMPREPLY=( $(compgen -W "--limit" -- "$cur") )
      ;;
    compare)
      ;;
    knowledge)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "import pending approve keep reject add list search export rm doctor" -- "$cur") )
      else
        case "${COMP_WORDS[2]}" in
          import)
            COMPREPLY=( $(compgen -f -- "$cur") )
            ;;
          approve|keep|reject)
            [ "$COMP_CWORD" -eq 3 ] && COMPREPLY=( $(compgen -W "all" -- "$cur") )
            ;;
          add)
            case "$prev" in
              --kind|--project) return ;;
            esac
            COMPREPLY=( $(compgen -W "--kind --project --private" -- "$cur") )
            ;;
          search)
            case "$prev" in
              --project) return ;;
            esac
            COMPREPLY=( $(compgen -W "--project --private" -- "$cur") )
            ;;
          export)
            case "$prev" in
              --project|--client) return ;;
              --into) COMPREPLY=( $(compgen -f -- "$cur") ); return ;;
            esac
            COMPREPLY=( $(compgen -W "--project --client --into --private" -- "$cur") )
            ;;
        esac
      fi
      ;;
    global)
      [ "$COMP_CWORD" -eq 2 ] && COMPREPLY=( $(compgen -W "on off status" -- "$cur") )
      ;;
    memory)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "publish adopt suggest pending approve reject evidence stale supersede compact" -- "$cur") )
      elif [ "${COMP_WORDS[2]}" = evidence ]; then
        COMPREPLY=( $(compgen -W "--json" -- "$cur") )
      elif [ "${COMP_WORDS[2]}" = compact ]; then
        case "$prev" in
          --min-session-bytes|--stale-days|--max-output-bytes) return ;;
        esac
        COMPREPLY=( $(compgen -W "--apply --min-session-bytes --stale-days --max-output-bytes --help" -- "$cur") )
      fi
      ;;
    checkpoint)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "create list inspect verify compare restore delete" -- "$cur") )
      fi
      ;;
    github)
      [ "$COMP_CWORD" -eq 2 ] && COMPREPLY=( $(compgen -W "context import-pr search compare delete" -- "$cur") )
      ;;
    feedback)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "add list show undo" -- "$cur") )
      elif [ "$COMP_CWORD" -eq 4 ] && [ "${COMP_WORDS[2]}" = add ]; then
        COMPREPLY=( $(compgen -W "helpful irrelevant outdated contradicted" -- "$cur") )
      fi
      ;;
    case)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "create show list export" -- "$cur") )
      elif [ "${COMP_WORDS[2]}" = create ]; then
        case "$prev" in
          --title|--command-ids|--observations|--conclusion|--unresolved) return ;;
          --status) COMPREPLY=( $(compgen -W "open resolved closed" -- "$cur") ); return ;;
        esac
        COMPREPLY=( $(compgen -W "--title --command-ids --observations --conclusion --unresolved --status" -- "$cur") )
      fi
      ;;
    hooks)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "install uninstall remove status" -- "$cur") )
      elif [ "$COMP_CWORD" -eq 3 ] && [[ " install uninstall remove status " == *" ${COMP_WORDS[2]} "* ]]; then
        COMPREPLY=( $(compgen -W "bash zsh fish pwsh powershell cmd" -- "$cur") )
      fi
      ;;
    pet)
      [ "$COMP_CWORD" -eq 2 ] && COMPREPLY=( $(compgen -W "--watch" -- "$cur") )
      ;;
    tui)
      [ "$COMP_CWORD" -eq 2 ] && COMPREPLY=( $(compgen -W "--pick" -- "$cur") )
      ;;
    integrate)
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=( $(compgen -W "claude claude-code hermes rho codex cursor gemini pi delphin" -- "$cur") )
      else
        # Path arguments and skill-only mode are shared by portable clients.
        case "${COMP_WORDS[2]}" in
          rho|codex|cursor|gemini)
            case "$prev" in
              --config|--hooks-file) COMPREPLY=( $(compgen -f -- "$cur") ); return ;;
              --skill) [ "${COMP_WORDS[2]}" != gemini ] && COMPREPLY=( $(compgen -f -- "$cur") ); return ;;
              --skills-dir) [ "${COMP_WORDS[2]}" != gemini ] && COMPREPLY=( $(compgen -d -- "$cur") ); return ;;
            esac
            local word skill_mode=0 capture_mode=0
            for word in "${COMP_WORDS[@]:3:COMP_CWORD-3}"; do
              [ "$word" = --skill ] && skill_mode=1
              [ "$word" = --capture ] && capture_mode=1
            done
            if [ "$capture_mode" -eq 1 ] && [[ "${COMP_WORDS[2]}" == cursor || "${COMP_WORDS[2]}" == codex || "${COMP_WORDS[2]}" == gemini ]]; then
              COMPREPLY=( $(compgen -W "--hooks-file --dry-run --check --revert" -- "$cur") )
              return
            elif [ "$skill_mode" -eq 1 ] && [ "${COMP_WORDS[2]}" != gemini ]; then
              COMPREPLY=( $(compgen -W "--skills-dir --dry-run --check --revert" -- "$cur") )
              return
            fi
            ;;
        esac
        case "${COMP_WORDS[2]}" in
          claude|claude-code)
            if [ "$prev" = --on ]; then
              COMPREPLY=( $(compgen -W "$(_mw_ssh_hosts)" -- "$cur" || true) )
            else
              COMPREPLY=( $(compgen -W "--revert --on" -- "$cur") )
            fi
            ;;
          rho)
            [ "$prev" = --token ] && return
            if [ "$prev" = --http ]; then
              COMPREPLY=( $(compgen -W "http://127.0.0.1:7071/mcp --token --revert" -- "$cur") )
            else
              COMPREPLY=( $(compgen -W "--revert --http --token --skill" -- "$cur") )
            fi
            ;;
          codex|cursor|gemini)
            local options="--config --dry-run --check --revert --capture"
            [ "${COMP_WORDS[2]}" != gemini ] && options="$options --skill"
            COMPREPLY=( $(compgen -W "$options" -- "$cur") )
            ;;
          pi)
            if [ "$prev" = --config ]; then
              COMPREPLY=( $(compgen -f -- "$cur") )
              return
            fi
            local word pi_capture=0
            for word in "${COMP_WORDS[@]:3:COMP_CWORD-3}"; do
              [ "$word" = --capture ] && pi_capture=1
            done
            if [ "$pi_capture" -eq 1 ]; then
              COMPREPLY=( $(compgen -W "--config --dry-run --check --revert" -- "$cur") )
            else
              COMPREPLY=( $(compgen -W "--capture --config --dry-run --check --revert" -- "$cur") )
            fi
            ;;
        esac
      fi
      ;;
    sync-mempalace)
      case "$prev" in
        --wing|--limit) COMPREPLY=(); return ;;
      esac
      COMPREPLY=( $(compgen -W "--wing --limit --dry-run" -- "$cur") )
      ;;
    show)
      # session ids come from `mw list`; offer them when available.
      if [ "$COMP_CWORD" -eq 2 ] && command -v mw >/dev/null 2>&1; then
        local ids
        ids="$(mw list 2>/dev/null | sed -n 's/^#\([0-9][0-9]*\).*/\1/p')"
        COMPREPLY=( $(compgen -W "$ids" -- "$cur") )
      fi
      ;;
    git-fix)
      # command_run ids come from `mw search`; best-effort, no dedicated lister.
      if [ "$COMP_CWORD" -eq 2 ] && command -v mw >/dev/null 2>&1; then
        local ids
        ids="$(mw search git 2>/dev/null | sed -n 's/^- #\([0-9][0-9]*\).*/\1/p')"
        COMPREPLY=( $(compgen -W "$ids" -- "$cur") )
      fi
      ;;
    rm|share)
      [ "$COMP_CWORD" -eq 2 ] && COMPREPLY=( $(compgen -W "session command" -- "$cur") )
      ;;
    import)
      # a bundle directory or an exported .sqlite3 file
      COMPREPLY=( $(compgen -f -- "$cur") )
      ;;
    push|pull)
      COMPREPLY=( $(compgen -W "$(_mw_ssh_hosts)" -- "$cur" || true) )
      ;;
    snapshot)
      if [ "$COMP_CWORD" -eq 2 ]; then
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
      fi
      ;;
    context)
      COMPREPLY=( $(compgen -W "--last-error --limit project:" -- "$cur") )
      ;;
    search)
      case "$prev" in
        --project|--machine|--since) return ;;
        --on)
          COMPREPLY=( $(compgen -W "$(_mw_ssh_hosts)" -- "$cur" || true) )
          return ;;
        --mode) COMPREPLY=( $(compgen -W "evidence lessons recipes failures" -- "$cur") ); return ;;
        --ranking) COMPREPLY=( $(compgen -W "default bayesian" -- "$cur") ); return ;;
        agent:) COMPREPLY=( $(compgen -W "claude rho cursor codewhale codex gemini pi kiro terminal" -- "$cur") ); return ;;
        source:) COMPREPLY=( $(compgen -W "command session note document conversation" -- "$cur") ); return ;;
        :)
          case "${COMP_WORDS[COMP_CWORD-2]}" in
            agent) COMPREPLY=( $(compgen -W "claude rho cursor codewhale codex gemini pi kiro terminal" -- "$cur") ); return ;;
            source) COMPREPLY=( $(compgen -W "command session note document conversation" -- "$cur") ); return ;;
          esac
          ;;
      esac
      COMPREPLY=( $(compgen -W "--explain --mode --ranking --use-feedback --on --project --machine --since tag: source:command source:session source:note source:document source:conversation agent:claude agent:rho agent:cursor agent:codewhale agent:codex agent:gemini agent:pi agent:kiro agent:terminal before: after: limit:" -- "$cur") )
      # Readline treats ':' as a word break by default; do not insert it twice.
      if [[ "$cur" == *:* && "$COMP_WORDBREAKS" == *:* ]]; then
        COMPREPLY=( "${COMPREPLY[@]#${cur%:*}:}" )
      fi
      ;;
    ask)
      case "$prev" in
        --chat) COMPREPLY=( $(compgen -W "chatgpt claude gemini" -- "$cur") ); return ;;
      esac
      COMPREPLY=( $(compgen -W "--chat --session --no-open --preview" -- "$cur") )
      ;;
    export)
      COMPREPLY=( $(compgen -W "project:" -- "$cur") )
      ;;
  esac
}
complete -F _mw_complete mw
