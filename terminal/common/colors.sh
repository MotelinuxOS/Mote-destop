# shellcheck shell=bash
# Mote Terminal common palette and capability rules (Bash first-batch subset).

MOTE_TERMINAL_PALETTE_ID="grid-dark-v1"
MOTE_TERMINAL_HEX_BG="0c0e13"
MOTE_TERMINAL_HEX_FG="f6f5ef"
MOTE_TERMINAL_HEX_ACCENT="70d6bc"
MOTE_TERMINAL_HEX_PATH="83c8ff"
MOTE_TERMINAL_HEX_BRANCH="ac9aff"
MOTE_TERMINAL_HEX_WARNING="f2c14e"
MOTE_TERMINAL_HEX_ERROR="ff6b81"

# Return 0 when ANSI color should be emitted for fd $1 (default: stdout).
# MOTE_TERMINAL_COLOR: auto (default), never, always.
mote_terminal_color_enabled() {
    local mode=${MOTE_TERMINAL_COLOR:-auto}
    local fd=${1:-1}
    case "$mode" in
        always|force|1|true|yes) ;;
        never|0|false|no) return 1 ;;
        auto|"") ;;
        *) return 1 ;;
    esac
    case "$mode" in
        always|force|1|true|yes) ;;
        *)
            if [[ -n ${NO_COLOR:-} ]]; then
                return 1
            fi
            if [[ ${TERM:-dumb} == "dumb" ]]; then
                return 1
            fi
            if [[ ! -t $fd ]]; then
                return 1
            fi
            ;;
    esac
    return 0
}

mote_terminal_truecolor() {
    [[ ${COLORTERM:-} == *truecolor* || ${COLORTERM:-} == *24bit* ]]
}
