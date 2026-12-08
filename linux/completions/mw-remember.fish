# fish completion for mw-remember (MemoryWhale's lesson saver).
complete -c mw-remember -f -n '__fish_use_subcommand' -l cwd -r -a '(__fish_complete_directories)' -d 'working directory the lesson belongs to'
complete -c mw-remember -f -n '__fish_use_subcommand' -l exit-code -r -d 'exit code of the command that produced the lesson'
complete -c mw-remember -f -n '__fish_use_subcommand' -l stdout -r -d 'captured standard output'
complete -c mw-remember -f -n '__fish_use_subcommand' -l stderr -r -d 'captured standard error'
complete -c mw-remember -f -n '__fish_use_subcommand' -l notes -r -d 'attach a note to the lesson'
complete -c mw-remember -f -n '__fish_use_subcommand' -l capture-kind -r -a 'full hook' -d 'how the lesson was captured'
complete -c mw-remember -f -n '__fish_use_subcommand' -l from-hook -r -a 'claude rho cursor codewhale' -d 'the agent whose hook saved it'
complete -c mw-remember -f -n '__fish_use_subcommand' -l help -d 'show help'
