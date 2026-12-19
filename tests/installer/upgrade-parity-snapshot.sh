#!/usr/bin/env bash
set -euo pipefail

usage() {
    echo "usage: $0 capture <dir> | compare <old-dir> <new-dir>" >&2
    exit 2
}

hash_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

capture() {
    out=$1
    mkdir -p "$out"
    export LC_ALL=C
    pacman -Q | sort > "$out/packages.versions"
    pacman -Qq | sort > "$out/packages.list"
    pacman -Q | awk '$1 ~ /^mote-/ {print}' | sort > "$out/mote.versions"

    : > "$out/managed.files"
    for path in \
        /usr/share/mote/config/greetd.toml \
        /usr/share/mote/mirror-candidates/arch.mirrorlist \
        /usr/share/mote/os-release \
        /etc/greetd/config.toml \
        /etc/xdg/labwc/rc.xml \
        /etc/xdg/labwc/menu.xml \
        /usr/share/themes/Mote/labwc/themerc \
        /etc/plymouth/plymouthd.conf; do
        if [ -L "$path" ]; then
            printf 'link\t%s\t%s\n' "$path" "$(readlink "$path")" >> "$out/managed.files"
        elif [ -f "$path" ]; then
            printf 'file\t%s\t%s\n' "$path" "$(hash_file "$path")" >> "$out/managed.files"
        else
            printf 'missing\t%s\n' "$path" >> "$out/managed.files"
        fi
        if [ -e "${path}.pacnew" ]; then
            printf 'pacnew\t%s.pacnew\n' "$path" >> "$out/managed.files"
        fi
    done
    sort -o "$out/managed.files" "$out/managed.files"

    : > "$out/core-units.list"
    for unit in greetd.service systemd-networkd.service systemd-resolved.service systemd-timesyncd.service; do
        state=$(systemctl is-enabled "$unit" 2>/dev/null || true)
        printf '%s\t%s\n' "$unit" "${state:-unknown}" >> "$out/core-units.list"
    done
    sort -o "$out/core-units.list" "$out/core-units.list"
    echo "captured upgrade parity snapshot in $out"
}

compare() {
    a=$1
    b=$2
    status=0

    for f in packages.versions packages.list mote.versions managed.files core-units.list; do
        [ -f "$a/$f" ] || { echo "missing $a/$f" >&2; exit 2; }
        [ -f "$b/$f" ] || { echo "missing $b/$f" >&2; exit 2; }
    done

    if ! diff -u "$a/mote.versions" "$b/mote.versions"; then
        echo "FAIL: Mote package versions differ" >&2
        status=1
    fi
    if ! diff -u "$a/managed.files" "$b/managed.files"; then
        echo "FAIL: managed system configs differ (review .pacnew entries; user configs are intentionally excluded)" >&2
        status=1
    fi
    if ! diff -u "$a/core-units.list" "$b/core-units.list"; then
        echo "FAIL: core systemd unit enablement differs" >&2
        status=1
    fi
    if ! diff -u "$a/packages.list" "$b/packages.list" >/dev/null; then
        echo "NOTE: Arch package sets differ (informational; review full packages.versions)"
    fi

    if [ "$status" -eq 0 ]; then
        echo "OK: upgrade parity snapshot matches"
    fi
    return "$status"
}

[ "$#" -ge 1 ] || usage
case "$1" in
    capture)
        [ "$#" -eq 2 ] || usage
        capture "$2"
        ;;
    compare)
        [ "$#" -eq 3 ] || usage
        compare "$2" "$3"
        ;;
    *) usage ;;
esac
