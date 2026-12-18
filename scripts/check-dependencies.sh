#!/usr/bin/env bash
# Check that Arch package lists and PKGBUILD dependencies still resolve against
# the current official Arch repositories. Run on Arch Linux or an Arch container
# after refreshing the pacman databases.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
CATALOG_DIR=${MOTE_CATALOG_DIR:-"$ROOT/../mote-catalog"}
REPORT=""
FAILS=0
RESOLVED=()
FAIL_DETAILS=()

usage() {
    cat <<'USAGE'
Usage: check-dependencies.sh [--report FILE]
Environment: MOTE_CATALOG_DIR (default ../mote-catalog)
Requires: pacman with synced core/extra databases, python3, bash.
USAGE
}

while [ $# -gt 0 ]; do
    case "$1" in
        --report) REPORT=${2:?}; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "check-dependencies: unknown option $1" >&2; exit 2 ;;
    esac
done

for tool in pacman python3; do
    command -v "$tool" >/dev/null || {
        echo "check-dependencies: missing $tool (run on Arch Linux or an Arch container)" >&2
        exit 2
    }
done

declare -A MOTE_PKGS=()

add_mote_pkgbuilds() {
    local dir=$1 f name
    [ -d "$dir" ] || return 0
    for f in "$dir"/*/PKGBUILD; do
        [ -f "$f" ] || continue
        while IFS= read -r name; do
            [ -n "$name" ] && MOTE_PKGS["$name"]=1
        done < <(bash -c 'source "$1" >/dev/null 2>&1 || exit 0; if declare -p pkgname >/dev/null 2>&1; then printf "%s\n" "${pkgname[@]}"; fi' _ "$f")
    done
}

add_mote_pkgbuilds "$ROOT/packages"
if [ -d "$CATALOG_DIR/packages" ]; then
    add_mote_pkgbuilds "$CATALOG_DIR/packages"
else
    echo "WARNING: catalog sibling not found at $CATALOG_DIR; catalog packages are not known" >&2
fi

check_set() {
    local label=$1
    shift
    local -a pkgs=()
    local p dedup_key
    declare -A seen=()
    for p in "$@"; do
        [ -n "$p" ] || continue
        p=${p%%[<>=]*}
        [ -n "$p" ] || continue
        if [ -n "${MOTE_PKGS[$p]:-}" ]; then
            continue
        fi
        dedup_key="$p"
        if [ -z "${seen[$dedup_key]:-}" ]; then
            seen["$dedup_key"]=1
            pkgs+=("$p")
        fi
    done
    [ "${#pkgs[@]}" -gt 0 ] || return 0

    local out
    if out=$(pacman -Sp --noconfirm --print-format '%n %v' "${pkgs[@]}" 2>&1); then
        while IFS= read -r line; do
            [ -n "$line" ] && RESOLVED+=("$line")
        done <<< "$out"
        echo "OK [$label]: ${#pkgs[@]} top-level Arch packages resolve"
    else
        echo "FAIL [$label]: pacman could not resolve requested packages" >&2
        printf '%s\n' "$out" >&2
        FAILS=$((FAILS + 1))
        FAIL_DETAILS+=("$label: ${out//$'\n'/; }")
    fi
}

check_profile() {
    local file=$1 label=$2
    if [ ! -f "$file" ]; then
        echo "FAIL [$label]: missing package list $file" >&2
        FAILS=$((FAILS + 1))
        FAIL_DETAILS+=("$label: missing package list $file")
        return 0
    fi
    local -a raw=()
    local p
    mapfile -t raw < <(sed -e 's/#.*$//' -e 's/[[:space:]]//g' "$file" | awk 'NF')
    for p in "${raw[@]}"; do
        if [[ $p == mote-* ]] && [ -z "${MOTE_PKGS[$p]:-}" ]; then
            echo "FAIL [$label]: $p is listed as a Mote package but no local PKGBUILD defines it" >&2
            FAILS=$((FAILS + 1))
            FAIL_DETAILS+=("$label: $p has no local PKGBUILD")
        fi
    done
    check_set "$label" "${raw[@]}"
}

check_pkgbuilds() {
    local dir=$1 f label
    [ -d "$dir" ] || return 0
    for f in "$dir"/*/PKGBUILD; do
        [ -f "$f" ] || continue
        label="PKGBUILD ${f#"$ROOT"/}"
        local -a deps=()
        mapfile -t deps < <(bash -c 'source "$1" >/dev/null 2>&1 || exit 0; printf "%s\n" "${depends[@]}" "${makedepends[@]}"' _ "$f")
        check_set "$label" "${deps[@]}"
    done
}

check_catalog() {
    local catalog="$CATALOG_DIR/catalog.toml"
    [ -f "$catalog" ] || return 0
    local -a pkgs=()
    mapfile -t pkgs < <(python3 - "$catalog" <<'PY'
import sys
import tomllib

with open(sys.argv[1], "rb") as f:
    data = tomllib.load(f)
for app in data.get("apps", []):
    if app.get("source") in {"core", "extra"}:
        for pkg in app.get("packages", []):
            print(pkg)
PY
)
    check_set "catalog core/extra" "${pkgs[@]}"
}

echo "==> checking live package list"
check_profile "$ROOT/images/archiso/mote/packages.x86_64" "live packages"
echo "==> checking target package list"
check_profile "$ROOT/images/archiso/mote/target-packages.x86_64" "target packages"
echo "==> checking Mote PKGBUILD dependencies"
check_pkgbuilds "$ROOT/packages"
if [ -d "$CATALOG_DIR/packages" ]; then
    check_pkgbuilds "$CATALOG_DIR/packages"
fi
echo "==> checking catalog core/extra packages"
check_catalog

status="PASS"
[ "$FAILS" -eq 0 ] || status="FAIL"
echo "check-dependencies: $status (failures=$FAILS, known Mote packages=${#MOTE_PKGS[@]})"

if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    {
        echo "## Dependency check: $status"
        echo
        echo "- failures: $FAILS"
        echo "- known Mote packages: ${#MOTE_PKGS[@]}"
        echo "- resolved Arch packages: $(printf '%s\n' "${RESOLVED[@]:-}" | awk 'NF' | sort -u | wc -l | tr -d ' ')"
        if [ "${#FAIL_DETAILS[@]}" -gt 0 ]; then
            echo
            echo "### Failures"
            for d in "${FAIL_DETAILS[@]}"; do
                echo "- $d"
            done
        fi
    } >> "$GITHUB_STEP_SUMMARY"
fi

if [ -n "$REPORT" ]; then
    mkdir -p "$(dirname "$REPORT")"
    {
        echo "# update-check dependency report"
        echo
        echo "- generated: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
        echo "- result: $status"
        echo "- failures: $FAILS"
        echo "- known Mote packages: ${#MOTE_PKGS[@]}"
        echo
        if [ "${#FAIL_DETAILS[@]}" -gt 0 ]; then
            echo "## Failures"
            echo
            for d in "${FAIL_DETAILS[@]}"; do
                echo "- $d"
            done
            echo
        fi
        echo "## Resolved Arch packages"
        echo
        printf '%s\n' "${RESOLVED[@]:-}" | awk 'NF' | sort -u
    } > "$REPORT"
fi

[ "$FAILS" -eq 0 ]
