# Fish completion for mote-terminal-preview (static; no filesystem/network scan).
complete -c mote-terminal-preview -n '__fish_use_subcommand' -l shell -x -a 'bash zsh fish' -d 'Target shell'
complete -c mote-terminal-preview -l plain -d 'Disable ANSI colors'
complete -c mote-terminal-preview -l no-color -d 'Disable ANSI colors'
complete -c mote-terminal-preview -l color -d 'Force ANSI colors'
complete -c mote-terminal-preview -l snippet -d 'Print opt-in rc snippet'
complete -c mote-terminal-preview -s h -l help -d 'Show help'
