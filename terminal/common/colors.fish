# Mote Terminal common palette and capability rules (Fish subset).

set -g MOTE_TERMINAL_PALETTE_ID "grid-dark-v1"
set -g MOTE_TERMINAL_HEX_BG "0c0e13"
set -g MOTE_TERMINAL_HEX_FG "f6f5ef"
set -g MOTE_TERMINAL_HEX_ACCENT "70d6bc"
set -g MOTE_TERMINAL_HEX_PATH "83c8ff"
set -g MOTE_TERMINAL_HEX_BRANCH "ac9aff"
set -g MOTE_TERMINAL_HEX_WARNING "f2c14e"
set -g MOTE_TERMINAL_HEX_ERROR "ff6b81"

function mote_terminal_color_enabled
    set -l mode auto
    if set -q MOTE_TERMINAL_COLOR
        set mode "$MOTE_TERMINAL_COLOR"
    end
    switch "$mode"
        case always force 1 true yes
            return 0
        case never 0 false no
            return 1
        case auto ''
        case '*'
            return 1
    end
    if set -q NO_COLOR; and test -n "$NO_COLOR"
        return 1
    end
    if test "$TERM" = dumb
        return 1
    end
    test -t 1
end

function mote_terminal_truecolor
    if set -q COLORTERM
        if string match -q '*truecolor*' -- "$COLORTERM"
            return 0
        end
        if string match -q '*24bit*' -- "$COLORTERM"
            return 0
        end
    end
    return 1
end
