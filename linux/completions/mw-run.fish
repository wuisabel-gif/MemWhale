# fish completion for mw-run (MemoryWhale's session recorder).
complete -c mw-run -f -n '__fish_use_subcommand' -l cwd -r -a '(__fish_complete_directories)' -d 'working directory to record'
complete -c mw-run -f -n '__fish_use_subcommand' -l notes -r -d 'attach a note to this session'
complete -c mw-run -f -n '__fish_use_subcommand' -l help -d 'show help'
