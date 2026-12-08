# fish completion for mw-view (one memory as a local web page).
complete -c mw-view -f -n '__fish_use_subcommand' -a 'session command' -d 'what to open'
complete -c mw-view -f -n '__fish_use_subcommand' -l no-open -d 'write HTML without opening a browser'
