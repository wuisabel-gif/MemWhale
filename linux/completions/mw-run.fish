# fish completion for mw-run (runs one command and records it).
complete -c mw-run -f -n '__fish_use_subcommand' -l cwd -r -a '(__fish_complete_directories)' -d 'run in this directory'
complete -c mw-run -f -n '__fish_use_subcommand' -l notes -r -d 'attach a note'
complete -c mw-run -f -n '__fish_use_subcommand' -l help -d 'show help'
