# Mote Terminal · Fish native prompt prototype (P1).
# Opt-in only: source this file from an interactive Fish session. It never
# changes universal variables, shell rc/login state, PATH or user files.

set -l __mote_fish_file (status filename)
if test -n "$__mote_fish_file"
    set -l __mote_fish_dir (string replace -r '/[^/]+$' '' -- "$__mote_fish_file")
    if test -r "$__mote_fish_dir/../common/colors.fish"
        source "$__mote_fish_dir/../common/colors.fish"
    end
end

set -g __mote_c_reset ''
set -g __mote_c_accent ''
set -g __mote_c_path ''
set -g __mote_c_prompt ''
set -g __mote_c_error ''
if functions -q mote_terminal_color_enabled; and mote_terminal_color_enabled
    set -g __mote_c_accent (set_color 70d6bc)
    set -g __mote_c_path (set_color 83c8ff)
    set -g __mote_c_prompt (set_color 70d6bc)
    set -g __mote_c_error (set_color ff6b81)
    set -g __mote_c_reset (set_color normal)
end

function __mote_fish_sanitize --argument-names value
    string replace -ra '[[:cntrl:]]' '?' -- "$value" \
        | string replace -a "\\" "?" \
        | string replace -a '$' '?' \
        | string replace -a '`' '?'
end

function __mote_fish_should_defer
    if set -q MOTE_TERMINAL_FORCE; and test "$MOTE_TERMINAL_FORCE" = 1
        return 1
    end
    if test "$USER" = root
        return 0
    end
    if set -q SSH_CONNECTION
        if not set -q MOTE_TERMINAL_ALLOW_REMOTE; or test "$MOTE_TERMINAL_ALLOW_REMOTE" != 1
            return 0
        end
    else if set -q SSH_CLIENT
        if not set -q MOTE_TERMINAL_ALLOW_REMOTE; or test "$MOTE_TERMINAL_ALLOW_REMOTE" != 1
            return 0
        end
    else if set -q SSH_TTY
        if not set -q MOTE_TERMINAL_ALLOW_REMOTE; or test "$MOTE_TERMINAL_ALLOW_REMOTE" != 1
            return 0
        end
    end
    if test -e /run/archiso; or test -e /usr/local/share/mote-live
        return 0
    end
    if set -q STARSHIP_SHELL
        return 0
    end
    if not set -q __mote_fish_prompt_installed
        set -l def (functions fish_prompt 2>/dev/null)
        if test -n "$def"
            if not string match -q '*embedded:functions/fish_prompt.fish*' -- "$def[1]"
                return 0
            end
        end
    end
    return 1
end

function __mote_fish_prompt_main
    set -l last_status $status
    set -l path $PWD
    if set -q HOME; and test "$PWD" = "$HOME"
        set path '~'
    else if set -q HOME; and string match -q -- "$HOME/*" "$PWD"
        set path "~/" (string sub -s (math (string length -- "$HOME") + 2) -- "$PWD")
    end
    set path (__mote_fish_sanitize "$path")
    set -l user $USER
    if test -z "$user"
        set user '?'
    end
    set user (__mote_fish_sanitize "$user")
    set -l sign '>'
    if test "$USER" = root
        set sign '#'
    end
    if test $last_status -ne 0
        printf '%s[exit %s]%s ' "$__mote_c_error" "$last_status" "$__mote_c_reset"
    end
    set -l style default
    if set -q MOTE_TERMINAL_PROMPT_STYLE
        set style "$MOTE_TERMINAL_PROMPT_STYLE"
    end
    switch "$style"
        case minimal
            printf '%s%s%s %s%s%s ' "$__mote_c_path" "$path" "$__mote_c_reset" \
                "$__mote_c_prompt" "$sign" "$__mote_c_reset"
        case default
            printf '%s%s%s  %s%s%s  %s%s%s ' "$__mote_c_accent" "$user" "$__mote_c_reset" \
                "$__mote_c_path" "$path" "$__mote_c_reset" "$__mote_c_prompt" "$sign" "$__mote_c_reset"
        case '*'
            printf '%s%s%s %s%s%s ' "$__mote_c_path" "$path" "$__mote_c_reset" \
                "$__mote_c_prompt" "$sign" "$__mote_c_reset"
    end
end

if status is-interactive
    if not __mote_fish_should_defer
        set -g __mote_fish_prompt_installed 1
        function fish_prompt
            __mote_fish_prompt_main
        end
    end
end
