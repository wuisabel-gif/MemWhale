# fish completion for mw-serve (MemoryWhale's dashboard server).
complete -c mw-serve -f -n '__fish_use_subcommand' -l lan -d 'bind to the LAN interface'
complete -c mw-serve -f -n '__fish_use_subcommand' -l host -r -d 'interface to bind'
complete -c mw-serve -f -n '__fish_use_subcommand' -l port -r -d 'port to listen on'
complete -c mw-serve -f -n '__fish_use_subcommand' -l token -r -d 'dashboard access token'
complete -c mw-serve -f -n '__fish_use_subcommand' -l print-token -d 'print the dashboard token'
complete -c mw-serve -f -n '__fish_use_subcommand' -l api -d 'expose the JSON API'
complete -c mw-serve -f -n '__fish_use_subcommand' -l help -d 'show help'
