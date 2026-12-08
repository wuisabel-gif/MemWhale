# fish completion for mw-view (MemoryWhale's dashboard opener).
complete -c mw-view -f -n '__fish_use_subcommand' -a 'session command' -d 'what to open'
complete -c mw-view -f -n '__fish_use_subcommand' -l no-open -d 'print the URL instead of opening a browser'
