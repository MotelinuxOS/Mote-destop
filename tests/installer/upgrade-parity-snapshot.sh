#!/usr/bin/env bash
set -euo pipefail

usage() {
    echo "usage: $0 capture <dir> | compare <old-dir> <new-dir> | selftest" >&2
    exit 2
}

hash_stdin() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum | awk '{print $1}'
    else
        shasum -a 256 | awk '{print $1}'
    fi
}

hash_file() {
    hash_stdin < "$1"
}

normalize_boot_entry() {
    sed -E 's/root=UUID=[0-9a-fA-F-]+/root=UUID=<ROOT>/g' "$1"
}

capture_repo_block() {
    tmp=$(mktemp)
    if [ -f /etc/pacman.conf ] && awk '
        /^# >>> Mote repository \(managed by mote-system-config\)/ { inside=1 }
        inside { print }
        /^# <<< Mote repository/ { inside=0 }
    ' /etc/pacman.conf > "$tmp" && [ -s "$tmp" ]; then
        printf 'block\t/etc/pacman.conf\t%s\n' "$(hash_file "$tmp")"
    else
        printf 'missing\t/etc/pacman.conf\n'
    fi
    rm -f "$tmp"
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
        /usr/share/mote/config/appearance \
        /usr/share/mote/config/fuzzel/fuzzel.ini \
        /usr/share/mote/config/foot/foot.ini \
        /usr/share/mote/config/mako \
        /usr/share/mote/config/fcitx5/profile \
        /usr/share/mote/config/ironbar/config.json \
        /usr/share/mote/config/ironbar/style.css \
        /usr/share/mote/config/ironbar/fallback.json \
        /usr/share/mote/config/ironbar/fallback.css \
        /usr/share/mote/config/mirror-candidates/arch.mirrorlist \
        /usr/share/mote/mirror-candidates/arch.mirrorlist \
        /usr/share/mote/os-release \
        /usr/share/themes/Mote/labwc/themerc \
        /usr/share/pacman/keyrings/mote-trusted \
        /usr/share/pacman/keyrings/mote-revoked \
        /etc/greetd/config.toml \
        /etc/flatpak/remotes.d/flathub.flatpakrepo \
        /etc/os-release \
        /etc/xdg/labwc/rc.xml \
        /etc/xdg/labwc/menu.xml \
        /etc/fastfetch/config.jsonc \
        /etc/plymouth/plymouthd.conf \
        /etc/mkinitcpio.conf \
        /etc/mkinitcpio.d/linux.preset \
        /boot/loader/loader.conf; do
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

    # Mote boot entries contain the host-specific root UUID; normalize it before hashing.
    for path in \
        /boot/loader/entries/mote-linux.conf \
        /boot/loader/entries/mote-linux-fallback.conf; do
        if [ -f "$path" ]; then
            printf 'normalized\t%s\t%s\n' "$path" "$(normalize_boot_entry "$path" | hash_stdin)" >> "$out/managed.files"
        else
            printf 'missing\t%s\n' "$path" >> "$out/managed.files"
        fi
        if [ -e "${path}.pacnew" ]; then
            printf 'pacnew\t%s.pacnew\n' "$path" >> "$out/managed.files"
        fi
    done
    sort -o "$out/managed.files" "$out/managed.files"

    capture_repo_block > "$out/repo-block.list"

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

    for f in packages.versions packages.list mote.versions managed.files repo-block.list core-units.list; do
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
    if ! diff -u "$a/repo-block.list" "$b/repo-block.list"; then
        echo "FAIL: managed [mote] repository block differs" >&2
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

selftest() {
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    for side in a b; do
        mkdir -p "$tmp/$side"
        printf 'mote-desktop 0.1.0-7\n' > "$tmp/$side/mote.versions"
        printf 'base\nmote-desktop\n' > "$tmp/$side/packages.list"
        printf 'base 1\nmote-desktop 0.1.0-7\n' > "$tmp/$side/packages.versions"
        printf 'file\t/etc/greetd/config.toml\tdeadbeef\n' > "$tmp/$side/managed.files"
        printf 'block\t/etc/pacman.conf\tcafebabe\n' > "$tmp/$side/repo-block.list"
        printf 'greetd.service\tenabled\n' > "$tmp/$side/core-units.list"
    done
    compare "$tmp/a" "$tmp/b" >/dev/null || { echo "self-test equal snapshots failed" >&2; return 1; }

    printf 'changed\n' >> "$tmp/b/managed.files"
    if compare "$tmp/a" "$tmp/b" >/dev/null 2>&1; then
        echo "self-test did not reject managed config drift" >&2
        return 1
    fi

    printf 'options root=UUID=aaaa-bbbb rw quiet splash\n' > "$tmp/one.conf"
    printf 'options root=UUID=cccc-dddd rw quiet splash\n' > "$tmp/two.conf"
    one=$(normalize_boot_entry "$tmp/one.conf" | hash_stdin)
    two=$(normalize_boot_entry "$tmp/two.conf" | hash_stdin)
    [ "$one" = "$two" ] || { echo "self-test did not normalize root UUID" >&2; return 1; }
    echo "OK: upgrade parity snapshot self-test"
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
    selftest)
        [ "$#" -eq 1 ] || usage
        selftest
        ;;
    *) usage ;;
esac
