# Completion for Mote in fish: install.sh puts it where fish finds it, or add
# `mote completions fish | source` to ~/.config/fish/config.fish. Mote
# itself says what can come next (mote __complete), so titles complete too.

function __mote_complete
    set -l typed (commandline -opc)
    mote __complete $typed[2..-1] (commandline -ct | string unescape) 2>/dev/null
end

complete -c mote -n '__fish_seen_subcommand_from --play' -F
complete -c mote -n 'not __fish_seen_subcommand_from --play' -f -a '(__mote_complete)'
