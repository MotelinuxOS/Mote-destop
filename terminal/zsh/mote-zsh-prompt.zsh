# Mote Terminal · Zsh native prompt prototype (P1, after Bash T01-T05).
# Opt-in only: source this file from an interactive Zsh. Never writes rc files,
# PATH, login shell or user dotfiles.

typeset -g __mote_zsh_dir=${${(%):-%x}:A:h}
if [[ -r "$__mote_zsh_dir/../common/colors.sh" ]]; then
    source "$__mote_zsh_dir/../common/colors.sh"
fi

typeset -g __mote_c_reset='' __mote_c_accent='' __mote_c_path='' __mote_c_prompt='' __mote_c_error=''
if (( $+functions[mote_terminal_color_enabled] )) && mote_terminal_color_enabled 1; then
    if (( $+functions[mote_terminal_truecolor] )) && mote_terminal_truecolor; then
        __mote_c_accent=$'%{\e[38;2;112;214;188m%}'
        __mote_c_path=$'%{\e[38;2;131;200;255m%}'
        __mote_c_prompt=$'%{\e[38;2;112;214;188m%}'
        __mote_c_error=$'%{\e[38;2;255;107;129m%}'
    else
        __mote_c_accent=$'%{\e[38;5;79m%}'
        __mote_c_path=$'%{\e[38;5;111m%}'
        __mote_c_prompt=$'%{\e[38;5;79m%}'
        __mote_c_error=$'%{\e[38;5;203m%}'
    fi
    __mote_c_reset=$'%{\e[0m%}'
fi

__mote_terminal_sanitize() {
    emulate -L zsh
    local value=$1
    value=${value//[[:cntrl:]]/?}
    value=${value//\\/?}
    value=${value//\$/?}
    value=${value//\`/?}
    REPLY=$value
}

__mote_zsh_precmd() {
    local rc=$?
    emulate -L zsh
    local path sign style prefix
    if [[ -n ${HOME:-} && $PWD == "$HOME" ]]; then
        path='~'
    elif [[ -n ${HOME:-} && $PWD == "$HOME/"* ]]; then
        path="~/${PWD#"$HOME/"}"
    else
        path=$PWD
    fi
    __mote_terminal_sanitize "$path"
    path=$REPLY
    sign='>'
    (( EUID == 0 )) && sign='#'
    prefix=''
    (( rc != 0 )) && prefix="${__mote_c_error}[exit ${rc}]${__mote_c_reset} "
    style=${MOTE_TERMINAL_PROMPT_STYLE:-default}
    case $style in
        minimal)
            PROMPT="${prefix}${__mote_c_path}${path}${__mote_c_reset} ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
        default)
            PROMPT="${prefix}${__mote_c_accent}%n${__mote_c_reset}  ${__mote_c_path}${path}${__mote_c_reset}  ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
        *)
            PROMPT="${prefix}${__mote_c_path}${path}${__mote_c_reset} ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
    esac
}

__mote_zsh_should_defer() {
    emulate -L zsh
    [[ ${MOTE_TERMINAL_FORCE:-0} == 1 ]] && return 1
    (( EUID == 0 )) && return 0
    if [[ -n ${SSH_CONNECTION:-} || -n ${SSH_CLIENT:-} || -n ${SSH_TTY:-} ]]; then
        [[ ${MOTE_TERMINAL_ALLOW_REMOTE:-0} == 1 ]] || return 0
    fi
    [[ -e /run/archiso || -e /usr/local/share/mote-live ]] && return 0
    [[ -n ${STARSHIP_SHELL:-} ]] && return 0
    local hook
    for hook in "${precmd_functions[@]}"; do
        case $hook in
            *starship*|*p10k*|*omz*|*prezto*|*powerlevel*) return 0 ;;
        esac
    done
    return 1
}

__mote_zsh_install_hook() {
    emulate -L zsh
    local hook found=0
    for hook in "${precmd_functions[@]}"; do
        [[ $hook == __mote_zsh_precmd ]] && found=1
    done
    (( found )) || precmd_functions+=(__mote_zsh_precmd)
}

if [[ ! -o interactive ]]; then
    return 0
fi
if __mote_zsh_should_defer; then
    return 0
fi
__mote_zsh_install_hook
