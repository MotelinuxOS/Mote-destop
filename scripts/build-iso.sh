#!/usr/bin/env bash
# Build the Mote Linux ISO from images/archiso/mote using the official Archiso package.
# Must run as root in Arch Linux (or an Arch container) with archiso installed.
# No Archiso source is vendored or patched here; we only stage a profile copy and
# inject the local [mote] repository (Mote-built packages only).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
PROFILE=${PROFILE:-"$ROOT/images/archiso/mote"}
OUT_DIR=${OUT_DIR:-"$ROOT/dist"}
WORK_DIR=${WORK_DIR:-"$ROOT/dist/work"}
REPO_DIR=${REPO_DIR:-"$ROOT/dist/repo/x86_64"}
OFFLINE_OUT=${OFFLINE_OUT:-"$OUT_DIR/offline-source"}
TARGET_PACKAGES=${TARGET_PACKAGES:-"$ROOT/images/archiso/mote/target-packages.x86_64"}
MOTE_UNSIGNED_DEV=${MOTE_UNSIGNED_DEV:-0}
BUILD_PACKAGES=0

while [ $# -gt 0 ]; do
    case "$1" in
        --build-packages) BUILD_PACKAGES=1; shift ;;
        -h|--help)
            echo "Usage: $0 [--build-packages]"
            echo "  Env: OUT_DIR WORK_DIR REPO_DIR OFFLINE_OUT TARGET_PACKAGES MOTE_UNSIGNED_DEV=1 (dev only) MOTE_REUSE_OFFLINE_SOURCE=1 MOTE_REPO_URL MOTE_REPO_SIGLEVEL MOTE_REPO_KEYRING SOURCE_DATE_EPOCH"
            exit 0 ;;
        *) echo "build-iso: unknown option $1" >&2; exit 1 ;;
    esac
done

[ "$(id -u)" -eq 0 ] || { echo "build-iso: must run as root (mkarchiso needs root)" >&2; exit 1; }
command -v mkarchiso >/dev/null || { echo "build-iso: mkarchiso not found; install the archiso package" >&2; exit 1; }
[ -d "$PROFILE" ] || { echo "build-iso: profile not found: $PROFILE" >&2; exit 1; }

if [ "$BUILD_PACKAGES" -eq 1 ] || [ ! -f "$REPO_DIR/mote.db" ]; then
    "$ROOT/scripts/build-packages.sh"
fi
[ -f "$REPO_DIR/mote.db" ] || { echo "build-iso: repo missing $REPO_DIR/mote.db" >&2; exit 1; }

if [ "$MOTE_UNSIGNED_DEV" != "1" ]; then
    # Release builds require signed packages and signed repository database.
    shopt -s nullglob
    pkgs=("$REPO_DIR"/*.pkg.tar.zst)
    [ "${#pkgs[@]}" -gt 0 ] || { echo "build-iso: no Mote packages in $REPO_DIR" >&2; exit 1; }
    for p in "${pkgs[@]}"; do
        [ -f "${p}.sig" ] || { echo "build-iso: missing signature ${p}.sig (set MOTE_UNSIGNED_DEV=1 only for dev builds)" >&2; exit 1; }
    done
    [ -f "$REPO_DIR/mote.db.sig" ] || [ -f "$REPO_DIR/mote.db.tar.zst.sig" ] || {
        echo "build-iso: missing signed repository database; set MOTE_UNSIGNED_DEV=1 only for dev builds" >&2; exit 1;
    }
fi

STAGE=$(mktemp -d "${TMPDIR:-/tmp}/mote-profile.XXXXXX")
cleanup() {
    rm -rf -- "$STAGE"
    rm -rf -- "$WORK_DIR"
}
trap cleanup EXIT INT TERM

mkdir -p "$OUT_DIR" "$WORK_DIR"
rm -rf -- "$WORK_DIR"/*

cp -a "$PROFILE/." "$STAGE/"
os_release_link="$STAGE/airootfs/etc/os-release"
if [ ! -L "$os_release_link" ] || [ "$(readlink "$os_release_link")" != "../usr/share/mote/os-release" ]; then
    echo "build-iso: live os-release link missing or not pointing to ../usr/share/mote/os-release" >&2
    exit 1
fi
mkdir -p "$STAGE/airootfs/opt/mote/repo/x86_64"
cp -a "$REPO_DIR/." "$STAGE/airootfs/opt/mote/repo/x86_64/"

# Live environment repository (inside the live filesystem).
cat >> "$STAGE/airootfs/etc/pacman.conf" <<'LIVE_REPO'

[mote]
SigLevel = Required DatabaseOptional
Server = file:///opt/mote/repo/x86_64
LIVE_REPO

# Build-time repository: mkarchiso's pacstrap runs on the host, so it needs the host path.
HOST_REPO_URL="file://$STAGE/airootfs/opt/mote/repo/x86_64"
cat >> "$STAGE/pacman.conf" <<BUILD_REPO

[mote]
SigLevel = Required DatabaseOptional
Server = $HOST_REPO_URL
BUILD_REPO

if [ "$MOTE_UNSIGNED_DEV" = "1" ]; then
    echo "WARNING: MOTE_UNSIGNED_DEV=1: using an UNSIGNED local [mote] repository (development build only)." >&2
    sed -i '/^\[mote\]/,/^Server = / s/^SigLevel = .*/SigLevel = Optional TrustAll/' \
        "$STAGE/airootfs/etc/pacman.conf" "$STAGE/pacman.conf"
fi

export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(date +%s)}
export TZ=UTC
[ -f "$TARGET_PACKAGES" ] || { echo "build-iso: target package list missing: $TARGET_PACKAGES" >&2; exit 1; }
offline_version=$(date -u -d "@$SOURCE_DATE_EPOCH" +%Y.%m.%d)
if [ "${MOTE_REUSE_OFFLINE_SOURCE:-0}" = "1" ]; then
    echo "==> reusing existing offline source in $OFFLINE_OUT"
    for f in root.squashfs manifest.json manifest.json.sig build-receipt.json build-receipt.json.sig offline-keyring.gpg; do
        [ -f "$OFFLINE_OUT/$f" ] || { echo "build-iso: missing $OFFLINE_OUT/$f for reuse" >&2; exit 1; }
    done
else
    rm -rf -- "$OFFLINE_OUT"
    mkdir -p "$OFFLINE_OUT"
    echo "==> build clean offline system image (version $offline_version)"
    "$ROOT/scripts/build-offline-source.sh" \
        --pacman-conf "$STAGE/pacman.conf" \
        --packages "$TARGET_PACKAGES" \
        --work "$WORK_DIR/offline-source-work" \
        --out "$OFFLINE_OUT" \
        --version "$offline_version"
fi
mkdir -p "$STAGE/airootfs/opt/mote/source" "$STAGE/airootfs/usr/share/mote"
cp "$OFFLINE_OUT/root.squashfs" "$OFFLINE_OUT/manifest.json" "$OFFLINE_OUT/manifest.json.sig" \
    "$OFFLINE_OUT/build-receipt.json" "$OFFLINE_OUT/build-receipt.json.sig" \
    "$STAGE/airootfs/opt/mote/source/"
cp "$OFFLINE_OUT/offline-keyring.gpg" "$STAGE/airootfs/usr/share/mote/offline-keyring.gpg"
if [ -n "${MOTE_REPO_URL:-}" ]; then
    repo_key=${MOTE_REPO_KEYRING:-"$OUT_DIR/mote-keyring.asc"}
    [ -f "$repo_key" ] || {
        echo "build-iso: MOTE_REPO_URL is set but Mote repository keyring is missing: $repo_key" >&2
        exit 1
    }
    grep -q 'BEGIN PGP PUBLIC KEY BLOCK' "$repo_key" || {
        echo "build-iso: $repo_key is not an ASCII-armored PGP public key" >&2
        exit 1
    }
    install -Dm644 "$repo_key" "$STAGE/airootfs/usr/share/mote/mote-keyring.asc"
fi
if [ -f "$OFFLINE_OUT/DEV_UNSIGNED" ]; then
    cp "$OFFLINE_OUT/DEV_UNSIGNED" "$STAGE/airootfs/opt/mote/source/DEV_UNSIGNED"
fi
echo "==> mkarchiso (SOURCE_DATE_EPOCH=$SOURCE_DATE_EPOCH)"
mkarchiso -v -w "$WORK_DIR" -o "$OUT_DIR" "$STAGE"

shopt -s nullglob
isos=("$OUT_DIR"/mote-*.iso)
if [ "${#isos[@]}" -ne 1 ]; then
    echo "build-iso: expected exactly one ISO in $OUT_DIR, found ${#isos[@]}" >&2
    exit 1
fi
echo "==> built ${isos[0]}"
