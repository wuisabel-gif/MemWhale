# fish completion for mw-view (one memory as a local web page).
complete -c mw-view -f -n '__fish_use_subcommand' -a 'session command' -d 'what to open'
complete -c mw-view -f -n '__fish_use_subcommand' -l no-open -d 'write HTML without opening a browser'
complete -c mw-view -s o -l output -r -F -d 'write HTML to this file'
complete -c mw-view -f -s h -l help -d 'show help'
