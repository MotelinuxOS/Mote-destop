#!/usr/bin/env bash
# Verify GitHub (primary) vs GitCode (read-only mirror) consistency for Mote.
# Usage:
#   scripts/mirror-verify.sh [repo ...]
#   scripts/mirror-verify.sh --tag <tag> --file <name> [--file <name> ...]
# Env: GH_ORG=MotelinuxOS GC_ORG=MotelinuxOS GH_RELEASE_REPO=mote-releases GC_RELEASE_REPO=mote-releases
# Exit status is non-zero when any repo/ref/asset is missing or differs.
set -euo pipefail

GH_ORG=${GH_ORG:-MotelinuxOS}
GC_ORG=${GC_ORG:-MotelinuxOS}
GH_RELEASE_REPO=${GH_RELEASE_REPO:-mote-releases}
GC_RELEASE_REPO=${GC_RELEASE_REPO:-mote-releases}
TAG=""
FILES=()
REPOS=()

usage() {
    cat <<EOF
Usage: $0 [repo ...]
       $0 --tag TAG --file NAME [--file NAME ...]
Default repos: mote-desktop mote-catalog mote-branding mote-design mote-cursors MotelinuxOS.github.io .github
Checks refs/heads/main + refs/tags/* SHA equality between GitHub and GitCode.
With --tag, checks release asset SHA-256 equality (downloads both sides).
EOF
}
die() { echo "mirror-verify: error: $*" >&2; exit 2; }

while [ $# -gt 0 ]; do
    case "$1" in
        --tag) TAG=${2:?}; shift 2 ;;
        --file) FILES+=("${2:?}"); shift 2 ;;
        -h|--help) usage; exit 0 ;;
        -*) die "unknown option $1" ;;
        *) REPOS+=("$1"); shift ;;
    esac
done

sha256_of_stdin() {
    if command -v sha256sum >/dev/null; then
        sha256sum | awk '{print $1}'
    elif command -v shasum >/dev/null; then
        shasum -a 256 | awk '{print $1}'
    else
        die "sha256sum/shasum not found"
    fi
}
download_sha() {
    local url=$1
    curl -fsSL --retry 2 --max-time 600 "$url" | sha256_of_stdin
}

status=0

check_repo() {
    local repo=$1
    local gh_url="https://github.com/${GH_ORG}/${repo}.git"
    local gc_url="https://gitcode.com/${GC_ORG}/${repo}.git"
    local gh_refs gc_refs
    gh_refs=$(git ls-remote "$gh_url" 'refs/heads/*' 'refs/tags/*' 2>/dev/null | awk '{print $2" "$1}' | sort || true)
    gc_refs=$(git ls-remote "$gc_url" 'refs/heads/*' 'refs/tags/*' 2>/dev/null | awk '{print $2" "$1}' | sort || true)
    if [ -z "$gh_refs" ]; then
        printf '%-24s %-8s (GitHub unavailable)\n' "$repo" FAIL
        status=1
    elif [ -z "$gc_refs" ]; then
        printf '%-24s %-8s (GitCode mirror missing)\n' "$repo" MISSING
        status=1
    elif [ "$gh_refs" = "$gc_refs" ]; then
        printf '%-24s %-8s\n' "$repo" OK
    else
        local gh_main gc_main
        gh_main=$(printf '%s\n' "$gh_refs" | awk '$1=="refs/heads/main"{print $2}')
        gc_main=$(printf '%s\n' "$gc_refs" | awk '$1=="refs/heads/main"{print $2}')
        printf '%-24s %-8s github_main=%s gitcode_main=%s\n' "$repo" DRIFT "${gh_main:0:12}" "${gc_main:0:12}"
        status=1
    fi
}

if [ -n "$TAG" ]; then
    [ "${#FILES[@]}" -gt 0 ] || die "--tag requires at least one --file"
    for file in "${FILES[@]}"; do
        gh_url="https://github.com/${GH_ORG}/${GH_RELEASE_REPO}/releases/download/${TAG}/${file}"
        gc_url="https://gitcode.com/${GC_ORG}/${GC_RELEASE_REPO}/releases/download/${TAG}/${file}"
        gh_sha=$(download_sha "$gh_url" 2>/dev/null || true)
        gc_sha=$(download_sha "$gc_url" 2>/dev/null || true)
        if [ -z "$gh_sha" ]; then
            printf '%s  %-40s %-8s (GitHub asset unavailable)\n' "$TAG" "$file" FAIL
            status=1
        elif [ -z "$gc_sha" ]; then
            printf '%s  %-40s %-8s (GitCode asset missing)\n' "$TAG" "$file" MISSING
            status=1
        elif [ "$gh_sha" = "$gc_sha" ]; then
            printf '%s  %-40s %-8s %s\n' "$TAG" "$file" OK "$gh_sha"
        else
            printf '%s  %-40s %-8s github=%s gitcode=%s\n' "$TAG" "$file" DRIFT "$gh_sha" "$gc_sha"
            status=1
        fi
    done
elif [ "${#REPOS[@]}" -eq 0 ]; then
    REPOS=(mote-desktop mote-catalog mote-branding mote-design mote-cursors MotelinuxOS.github.io .github)
fi

if [ "${#REPOS[@]}" -gt 0 ]; then
    for repo in "${REPOS[@]}"; do
        check_repo "$repo"
    done
fi

exit "$status"
