# shellcheck shell=bash
# Mote Terminal · Bash native prompt prototype (P1; opt-in, read-only by default).
# This file is sourced by an interactive Bash after explicit user action. It never
# edits shell rc files, PATH, login shell, or user dotfiles.

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    printf 'mote-bash-prompt: source this file from an interactive Bash session\n' >&2
    exit 0
fi

__mote_terminal_dir=${BASH_SOURCE[0]%/*}
if [[ $__mote_terminal_dir == "${BASH_SOURCE[0]}" ]]; then
    __mote_terminal_dir=.
fi
if [[ -r "$__mote_terminal_dir/../common/colors.sh" ]]; then
    # shellcheck source=../common/colors.sh
    source "$__mote_terminal_dir/../common/colors.sh"
fi

__mote_c_reset=''
__mote_c_accent=''
__mote_c_path=''
__mote_c_prompt=''
__mote_c_error=''
__mote_c_warning=''

if declare -F mote_terminal_color_enabled >/dev/null 2>&1 && mote_terminal_color_enabled 1; then
    if declare -F mote_terminal_truecolor >/dev/null 2>&1 && mote_terminal_truecolor; then
        __mote_c_accent=$'\[\e[38;2;112;214;188m\]'
        __mote_c_path=$'\[\e[38;2;131;200;255m\]'
        __mote_c_prompt=$'\[\e[38;2;112;214;188m\]'
        __mote_c_error=$'\[\e[38;2;255;107;129m\]'
        __mote_c_warning=$'\[\e[38;2;242;193;78m\]'
    else
        __mote_c_accent=$'\[\e[38;5;79m\]'
        __mote_c_path=$'\[\e[38;5;111m\]'
        __mote_c_prompt=$'\[\e[38;5;79m\]'
        __mote_c_error=$'\[\e[38;5;203m\]'
        __mote_c_warning=$'\[\e[38;5;221m\]'
    fi
    __mote_c_reset=$'\[\e[0m\]'
fi

# Pure Bash sanitization: never feed a directory name into PS1 with prompt,
# command-substitution, or control-character syntax intact.
__mote_terminal_sanitize() {
    local value=$1
    value=${value//[[:cntrl:]]/?}
    value=${value//\\/?}
    value=${value//\$/?}
    value=${value//\`/?}
    REPLY=$value
}

__mote_terminal_prompt_command() {
    local rc=$?
    local path sign style status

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
    if [[ ${EUID:-1} -eq 0 ]]; then
        sign='#'
    fi

    status=''
    if (( rc != 0 )); then
        status="${__mote_c_error}[exit ${rc}]${__mote_c_reset} "
    fi

    style=${MOTE_TERMINAL_PROMPT_STYLE:-default}
    case "$style" in
        minimal)
            PS1="${status}${__mote_c_path}${path}${__mote_c_reset} ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
        default)
            PS1="${status}${__mote_c_accent}\\u${__mote_c_reset}  ${__mote_c_path}${path}${__mote_c_reset}  ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
        *)
            PS1="${status}${__mote_c_path}${path}${__mote_c_reset} ${__mote_c_prompt}${sign}${__mote_c_reset} "
            ;;
    esac
}

__mote_terminal_should_defer() {
    if [[ ${MOTE_TERMINAL_FORCE:-0} == 1 ]]; then
        return 1
    fi
    if [[ ${EUID:-1} -eq 0 ]]; then
        return 0
    fi
    if [[ -n ${SSH_CONNECTION:-} || -n ${SSH_CLIENT:-} || -n ${SSH_TTY:-} ]]; then
        if [[ ${MOTE_TERMINAL_ALLOW_REMOTE:-0} != 1 ]]; then
            return 0
        fi
    fi
    if [[ -e /run/archiso || -e /usr/local/share/mote-live ]]; then
        return 0
    fi
    if [[ -n ${STARSHIP_SHELL:-} ]]; then
        return 0
    fi
    case ${PROMPT_COMMAND:-} in
        *starship*|*oh-my-bash*|*bash-it*|*powerlevel*|*__ble_*|*ble-attach*) return 0 ;;
    esac
    return 1
}

__mote_terminal_install_hook() {
    local marker=__mote_terminal_prompt_command
    local decl decl_flags item
    decl=$(declare -p PROMPT_COMMAND 2>/dev/null || true)
    if [[ $decl == "declare -a "* || $decl == "declare -ax "* || $decl == "declare -xa "* ]]; then
        for item in "${PROMPT_COMMAND[@]}"; do
            if [[ $item == "$marker" || $item == *"$marker"* ]]; then
                return 0
            fi
        done
        PROMPT_COMMAND+=("$marker")
        return 0
    fi
    if [[ ${PROMPT_COMMAND:-} == *"$marker"* ]]; then
        return 0
    fi
    if [[ -n ${PROMPT_COMMAND:-} ]]; then
        PROMPT_COMMAND+=$'\n'"$marker"
    else
        PROMPT_COMMAND=$marker
    fi
}

if [[ $- != *i* ]]; then
    return 0
fi

if __mote_terminal_should_defer; then
    return 0
fi

__mote_terminal_install_hook
