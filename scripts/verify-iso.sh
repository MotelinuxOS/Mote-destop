#!/usr/bin/env bash
# Validate a Mote ISO artifact before publishing/uploading.
set -euo pipefail

usage() {
    cat <<EOF
Usage: $0 <mote-*.iso> [--build-epoch EPOCH] [--require-package NAME]...
          [--offline-source DIR]
Checks ISO members, required packages, kernel/initramfs/EFI payloads,
version/volume label when --build-epoch is given, and writes <iso>.sha256.
--offline-source also verifies the generated manifest/signature/image sidecar.
EOF
}

ISO=""
BUILD_EPOCH=""
OFFLINE_SOURCE=""
REQUIRED_PACKAGES=(base linux mkinitcpio mkinitcpio-archiso arch-install-scripts sudo fastfetch plymouth mote-branding mote-plymouth mote-session mote-screensaver mote-desktop mote-installer mote-software)

while [ $# -gt 0 ]; do
    case "$1" in
        --build-epoch) BUILD_EPOCH=${2:?}; shift 2 ;;
        --require-package) REQUIRED_PACKAGES+=("${2:?}"); shift 2 ;;
        --offline-source) OFFLINE_SOURCE=${2:?}; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        -*) echo "verify-iso: unknown option $1" >&2; exit 1 ;;
        *) [ -z "$ISO" ] || { echo "verify-iso: more than one ISO given" >&2; exit 1; }; ISO=$1; shift ;;
    esac
done

[ -n "$ISO" ] && [ -f "$ISO" ] || { echo "verify-iso: ISO not found: ${ISO:-<none>}" >&2; exit 1; }
command -v bsdtar >/dev/null || { echo "verify-iso: missing bsdtar" >&2; exit 1; }
if command -v sha256sum >/dev/null; then
    sha256() { sha256sum "$1"; }
elif command -v shasum >/dev/null; then
    sha256() { shasum -a 256 "$1"; }
else
    echo "verify-iso: missing sha256sum/shasum" >&2; exit 1
fi

fail() { echo "verify-iso: FAIL: $*" >&2; exit 1; }

members=$(bsdtar -tf "$ISO")
for req in arch/pkglist.x86_64.txt arch/version arch/boot/x86_64/vmlinuz-linux arch/boot/x86_64/initramfs-linux.img EFI/BOOT/BOOTx64.EFI; do
    printf '%s\n' "$members" | grep -Fxq "$req" || fail "ISO is missing member: $req"
done

manifest=$(bsdtar -xOf "$ISO" arch/pkglist.x86_64.txt)
installed=$(printf '%s\n' "$manifest" | awk 'NF {print $1}')
for pkg in "${REQUIRED_PACKAGES[@]}"; do
    printf '%s\n' "$installed" | grep -Fxq "$pkg" || fail "ISO is missing required package: $pkg"
done

if [ -n "$BUILD_EPOCH" ]; then
    expected_version=$(date -u -d "@$BUILD_EPOCH" +%Y.%m.%d)
    expected_label=$(date -u -d "@$BUILD_EPOCH" +MOTE_%Y%m)
    actual_version=$(bsdtar -xOf "$ISO" arch/version | tr -d '\r\n')
    [ "$actual_version" = "$expected_version" ] || fail "arch/version=$actual_version expected $expected_version"
    if command -v xorriso >/dev/null; then
        actual_label=$(xorriso -indev "$ISO" -pvd_info 2>/dev/null | sed -n 's/^Volume Id *: *//p' | head -1)
        [ "$actual_label" = "$expected_label" ] || fail "volume label=$actual_label expected $expected_label"
    fi
fi

if [ -n "$OFFLINE_SOURCE" ]; then
    [ -d "$OFFLINE_SOURCE" ] || fail "offline source dir not found: $OFFLINE_SOURCE"
    for f in manifest.json manifest.json.sig build-receipt.json build-receipt.json.sig root.squashfs offline-keyring.gpg; do
        [ -f "$OFFLINE_SOURCE/$f" ] || fail "offline source missing $f"
    done
    command -v python3 >/dev/null || fail "python3 required for --offline-source"
    offline_sha=$(python3 - "$OFFLINE_SOURCE/manifest.json" <<'PYMANIFEST'
import json, sys
m = json.load(open(sys.argv[1], encoding="utf-8"))
assert m.get("format_version") == 1
assert m.get("arch") == "x86_64"
assert m.get("image") == "root.squashfs"
assert len(m.get("image_sha256", "")) == 64
print(m["image_sha256"])
PYMANIFEST
)
    actual_sha=$(sha256sum "$OFFLINE_SOURCE/root.squashfs" | awk '{print $1}' 2>/dev/null || shasum -a 256 "$OFFLINE_SOURCE/root.squashfs" | awk '{print $1}')
    [ "$actual_sha" = "$offline_sha" ] || fail "offline image digest does not match manifest"
    command -v gpgv >/dev/null || fail "gpgv required to verify offline manifest signature"
    gpgv --keyring "$OFFLINE_SOURCE/offline-keyring.gpg" \
        "$OFFLINE_SOURCE/manifest.json.sig" "$OFFLINE_SOURCE/manifest.json" >/dev/null \
        || fail "offline manifest signature verification failed"
    gpgv --keyring "$OFFLINE_SOURCE/offline-keyring.gpg" \
        "$OFFLINE_SOURCE/build-receipt.json.sig" "$OFFLINE_SOURCE/build-receipt.json" >/dev/null \
        || fail "build receipt signature verification failed"
    python3 - "$OFFLINE_SOURCE/build-receipt.json" "$OFFLINE_SOURCE/manifest.json" <<'PYRECEIPT'
import hashlib, json, sys
receipt = json.load(open(sys.argv[1], encoding="utf-8"))
assert receipt.get("kind") == "mote-build-receipt"
assert receipt.get("format_version") == 1
assert receipt.get("manifest", {}).get("sha256") == hashlib.sha256(open(sys.argv[2], "rb").read()).hexdigest()
PYRECEIPT
    printf '%s\n' "$manifest" | python3 "$(dirname "$0")/check-driver-baseline.py" "$OFFLINE_SOURCE/manifest.json"
    if [ -f "$OFFLINE_SOURCE/DEV_UNSIGNED" ]; then
        echo "verify-iso: WARNING: development-only embedded offline signing key; do not publish" >&2
    fi
fi

sha256 "$ISO" > "$ISO.sha256"
echo "verify-iso: OK $ISO"
cat "$ISO.sha256"
