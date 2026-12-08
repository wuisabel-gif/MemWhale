# fish completion for mw-screenshot (saves a screenshot next to a recorded run).
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l command-run-id -r -d 'link the image to a recorded command run'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l run-id -r -d 'link the image to a recorded command run'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l notes -r -d 'attach a note'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l cwd -r -a '(__fish_complete_directories)' -d 'working directory'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l output -r -a '(__fish_complete_path)' -d 'write the image to this file'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -s o -r -a '(__fish_complete_path)' -d 'write the image to this file'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -l help -d 'show help'
complete -c mw-screenshot -f -n '__fish_use_subcommand' -s h -d 'show help'
