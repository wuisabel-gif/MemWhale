# fish completion for mw-serve (MemoryWhale's dashboard server).
complete -c mw-serve -f -n '__fish_use_subcommand' -l lan -d 'serve on the LAN (bind 0.0.0.0)'
complete -c mw-serve -f -n '__fish_use_subcommand' -l host -r -d 'bind address'
complete -c mw-serve -f -n '__fish_use_subcommand' -l port -r -d 'port to listen on'
complete -c mw-serve -f -n '__fish_use_subcommand' -l token -r -d 'require a shared token'
complete -c mw-serve -f -n '__fish_use_subcommand' -l print-token -d 'print or mint the token and exit without binding'
complete -c mw-serve -f -n '__fish_use_subcommand' -l api -d 'enable the read-only /api/v1 JSON API'
complete -c mw-serve -f -n '__fish_use_subcommand' -l help -d 'show help'
