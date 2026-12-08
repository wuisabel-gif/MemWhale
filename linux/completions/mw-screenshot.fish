# fish completion for mw-screenshot (MemoryWhale's terminal screenshot capture).
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l command-run-id -r -d 'attach to a recorded command run'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l run-id -r -d 'attach to a recorded session'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l notes -r -d 'attach a note'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l cwd -r -a '(__fish_complete_directories)' -d 'working directory of the capture'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l output -r -a '(__fish_complete_path)' -d 'output file path'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -s o -r -a '(__fish_complete_path)' -d 'output file path (short)'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l help -d 'show help'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -s h -d 'show help'
