#!/usr/bin/env bash
# Build the clean installed-system SquashFS plus signed offline manifest.
# Run as root on Arch Linux from scripts/build-iso.sh (or manually for acceptance).
# Production signing requires MOTE_SIGN_KEY; MOTE_UNSIGNED_DEV=1 is development-only
# and embeds an ephemeral dev key in the ISO for local testing, never for release.
set -euo pipefail

PACMAN_CONF=""
PACKAGES_FILE=""
WORK_DIR=""
OUT_DIR=""
VERSION=""

usage() {
    cat <<'USAGE'
Usage: build-offline-source.sh --pacman-conf FILE --packages FILE --work DIR --out DIR --version VERSION
Environment: MOTE_SIGN_KEY=<gpg-key-id> (release), MOTE_UNSIGNED_DEV=1 (dev only), MOTE_REPO_URL=http(s)://... (optional rolling [mote] repo), MOTE_REPO_SIGLEVEL=...
USAGE
}
die() { echo "build-offline-source: error: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --pacman-conf) PACMAN_CONF=${2:?}; shift 2 ;;
        --packages) PACKAGES_FILE=${2:?}; shift 2 ;;
        --work) WORK_DIR=${2:?}; shift 2 ;;
        --out) OUT_DIR=${2:?}; shift 2 ;;
        --version) VERSION=${2:?}; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown option $1" ;;
    esac
done
[ -n "$PACMAN_CONF" ] && [ -f "$PACMAN_CONF" ] || die "--pacman-conf FILE required"
[ -n "$PACKAGES_FILE" ] && [ -f "$PACKAGES_FILE" ] || die "--packages FILE required"
[ -n "$WORK_DIR" ] || die "--work DIR required"
[ -n "$OUT_DIR" ] || die "--out DIR required"
[ -n "$VERSION" ] || die "--version VERSION required"
[ "$(id -u)" -eq 0 ] || die "must run as root (pacstrap needs root)"

for tool in pacstrap mksquashfs python3 sha256sum gpg gpgv; do
    command -v "$tool" >/dev/null || die "missing required tool: $tool"
done
mapfile -t TARGET_PACKAGES < <(sed -e 's/#.*$//' -e 's/[[:space:]]//g' "$PACKAGES_FILE" | awk 'NF')
[ "${#TARGET_PACKAGES[@]}" -gt 0 ] || die "no packages in $PACKAGES_FILE"
for pkg in "${TARGET_PACKAGES[@]}"; do
    [ "$pkg" != "mote-installer" ] || die "mote-installer is live-only and must not enter the target image"
done

rm -rf -- "$WORK_DIR" "$OUT_DIR"
mkdir -p "$WORK_DIR" "$OUT_DIR"
TARGET_ROOT="$WORK_DIR/target-root"
mkdir -p "$TARGET_ROOT"

echo "==> pacstrap clean target root (${#TARGET_PACKAGES[@]} packages)"
pacstrap -C "$PACMAN_CONF" -K "$TARGET_ROOT" "${TARGET_PACKAGES[@]}"

if [ -n "${MOTE_REPO_URL:-}" ]; then
    case "$MOTE_REPO_URL" in
        https://*|http://*) ;;
        *) die "MOTE_REPO_URL must start with https:// or http:// (file:// is not allowed)" ;;
    esac
    case "$MOTE_REPO_URL" in
        *[[:space:]]*) die "MOTE_REPO_URL must not contain whitespace" ;;
    esac
    repo_siglevel=${MOTE_REPO_SIGLEVEL:-Required DatabaseOptional}
    case "$repo_siglevel" in
        "Required DatabaseOptional"|"Optional TrustAll") ;;
        *) die "unsupported MOTE_REPO_SIGLEVEL: $repo_siglevel" ;;
    esac
    mkdir -p "$TARGET_ROOT/usr/share/mote"
    printf '[mote]\nSigLevel = %s\nServer = %s\n' "$repo_siglevel" "$MOTE_REPO_URL" \
        > "$TARGET_ROOT/usr/share/mote/repo.conf"
    chmod 0644 "$TARGET_ROOT/usr/share/mote/repo.conf"
    echo "==> target rolling [mote] repo configured: $MOTE_REPO_URL ($repo_siglevel)"
fi

# Remove build-machine or transient state; installation generates fresh identities.
rm -f "$TARGET_ROOT/etc/machine-id" \
      "$TARGET_ROOT/var/lib/systemd/random-seed" \
      "$TARGET_ROOT/etc/resolv.conf" \
      "$TARGET_ROOT/etc/adjtime"
rm -rf "$TARGET_ROOT/root/.gnupg"
find "$TARGET_ROOT/var/cache/pacman/pkg" -mindepth 1 -delete 2>/dev/null || true
if [ -d "$TARGET_ROOT/var/lib/pacman/sync" ]; then
    find "$TARGET_ROOT/var/lib/pacman/sync" -mindepth 1 -delete 2>/dev/null || true
fi
for forbidden in \
    usr/bin/mote-installer usr/bin/mote-installer-exec \
    usr/local/bin/mote-live-session usr/local/bin/mote-live-startup \
    usr/local/bin/mote-rescue-repo usr/local/share/mote-live; do
    [ ! -e "$TARGET_ROOT/$forbidden" ] || die "live-only path leaked into target image: /$forbidden"
done
[ -d "$TARGET_ROOT/var/lib/pacman/local" ] || die "target package database missing"

# The installer discards staged initramfs images and regenerates both on target.
# Never remove the Live boot image, kernel, presets, or microcode.
[ -s "$TARGET_ROOT/boot/vmlinuz-linux" ] || die "target kernel missing"
[ -s "$TARGET_ROOT/etc/mkinitcpio.d/linux.preset" ] || die "target preset missing"
[ ! -L "$TARGET_ROOT/boot" ] || die "refusing linked target boot directory"
for image in initramfs-linux.img initramfs-linux-fallback.img; do
    staged="$TARGET_ROOT/boot/$image"
    if [ -f "$staged" ] && [ ! -L "$staged" ]; then
        echo "==> omit regenerated target $image ($(wc -c < "$staged") bytes before compression)"
        rm -- "$staged"
    fi
done

echo "==> creating root squashfs (zstd)"
mksquashfs "$TARGET_ROOT" "$OUT_DIR/root.squashfs" -comp zstd -b 1M -noappend >/dev/null
chmod 0644 "$OUT_DIR/root.squashfs"

echo "==> generating manifest"
python3 - "$TARGET_ROOT" "$OUT_DIR" "$VERSION" <<'PY'
import hashlib, json, os, re, sys
target, out, version = sys.argv[1:4]
image_path = os.path.join(out, "root.squashfs")
h = hashlib.sha256()
with open(image_path, "rb") as f:
    for chunk in iter(lambda: f.read(1024 * 1024), b""):
        h.update(chunk)
image_sha = h.hexdigest()
image_size = os.path.getsize(image_path)

expanded = 0
files = 0
for root, dirs, names in os.walk(target):
    for name in dirs:
        expanded += 4096
        files += 1
    for name in names:
        path = os.path.join(root, name)
        st = os.lstat(path)
        expanded += max(st.st_size, 0)
        files += 1

modules_dir = os.path.join(target, "usr/lib/modules")
kernels = sorted(
    name for name in (os.listdir(modules_dir) if os.path.isdir(modules_dir) else [])
    if os.path.isdir(os.path.join(modules_dir, name))
)
if not kernels:
    sys.exit("build-offline-source: target image has no kernel modules")

name_re = re.compile(r"^[a-z0-9][a-z0-9@._+-]{0,63}$")
packages = []
local_dir = os.path.join(target, "var/lib/pacman/local")
for entry in sorted(os.listdir(local_dir)):
    desc = os.path.join(local_dir, entry, "desc")
    if not os.path.isfile(desc):
        continue
    fields = {}
    current = None
    with open(desc, encoding="utf-8") as f:
        for line in f:
            text = line.strip()
            if text.startswith("%") and text.endswith("%") and len(text) > 2:
                current = text[1:-1]
                fields.setdefault(current, [])
            elif current and text:
                fields[current].append(text)
    name = (fields.get("NAME") or [None])[0]
    pkgver = (fields.get("VERSION") or [None])[0]
    if not name or not name_re.match(name) or not pkgver or any(c.isspace() for c in pkgver):
        sys.exit(f"build-offline-source: invalid package db entry {entry}: {name!r} {pkgver!r}")
    packages.append({"name": name, "version": pkgver})
packages.sort(key=lambda item: item["name"])
if not packages:
    sys.exit("build-offline-source: no packages recorded in target image")

manifest = {
    "format_version": 1,
    "version": version,
    "arch": "x86_64",
    "image": "root.squashfs",
    "image_sha256": image_sha,
    "image_size": image_size,
    "expanded_size": expanded,
    "file_count": files,
    "kernel": kernels[0],
    "packages": packages,
    "local_packages": [],
}
with open(os.path.join(out, "manifest.json"), "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2, sort_keys=True)
    f.write("\n")
print(f"manifest: version={version} kernel={kernels[0]} packages={len(packages)} expanded={expanded}")
PY
chmod 0644 "$OUT_DIR/manifest.json"

sign_key=${MOTE_SIGN_KEY:-}
sign_key_fpr=""
if [ -n "$sign_key" ]; then
    sign_key_fpr=$(gpg --batch --with-colons --list-keys "$sign_key" 2>/dev/null | awk -F: '$1=="fpr"{print $10; exit}')
    [ -n "$sign_key_fpr" ] || die "cannot resolve signing key fingerprint"
fi
repo_root=$(cd "$(dirname "$0")/.." && pwd)
desktop_commit=${MOTE_DESKTOP_COMMIT:-$(git -C "$repo_root" rev-parse HEAD 2>/dev/null || echo unknown)}
catalog_commit=${MOTE_CATALOG_COMMIT:-$(git -C "$repo_root/../mote-catalog" rev-parse HEAD 2>/dev/null || echo unknown)}
receipt_key_id=${sign_key:-"Mote Dev Offline Source (ephemeral dev key)"}
python3 "$repo_root/scripts/build-receipt" \
    --manifest "$OUT_DIR/manifest.json" \
    --out "$OUT_DIR/build-receipt.json" \
    --version "$VERSION" \
    --repo-root "$repo_root" \
    --desktop-commit "$desktop_commit" \
    --catalog-commit "$catalog_commit" \
    --source-date-epoch "${SOURCE_DATE_EPOCH:-0}" \
    --signing-key-id "$receipt_key_id" \
    --signing-key-fpr "$sign_key_fpr"
chmod 0644 "$OUT_DIR/build-receipt.json"
if [ -n "$sign_key" ]; then
    gpg --batch --yes --detach-sign --local-user "$sign_key" \
        --output "$OUT_DIR/manifest.json.sig" "$OUT_DIR/manifest.json"
    gpg --batch --yes --detach-sign --local-user "$sign_key" \
        --output "$OUT_DIR/build-receipt.json.sig" "$OUT_DIR/build-receipt.json"
    gpg --batch --yes --export "$sign_key" > "$OUT_DIR/offline-keyring.gpg"
elif [ "${MOTE_UNSIGNED_DEV:-0}" = "1" ]; then
    dev_home="$WORK_DIR/dev-gnupg"
    mkdir -p "$dev_home"
    chmod 700 "$dev_home"
    GNUPGHOME="$dev_home" gpg --batch --gen-key <<'GNUPG'
%no-protection
Key-Type: RSA
Key-Length: 3072
Name-Real: Mote Dev Offline Source
Name-Email: dev@mote.invalid
Expire-Date: 0
%commit
GNUPG
    GNUPGHOME="$dev_home" gpg --batch --yes --detach-sign \
        --local-user "Mote Dev Offline Source" \
        --output "$OUT_DIR/manifest.json.sig" "$OUT_DIR/manifest.json"
    GNUPGHOME="$dev_home" gpg --batch --yes --detach-sign \
        --local-user "Mote Dev Offline Source" \
        --output "$OUT_DIR/build-receipt.json.sig" "$OUT_DIR/build-receipt.json"
    GNUPGHOME="$dev_home" gpg --batch --yes --export "Mote Dev Offline Source" \
        > "$OUT_DIR/offline-keyring.gpg"
    printf 'development-only ephemeral key embedded; never release this ISO\n' > "$OUT_DIR/DEV_UNSIGNED"
    chmod 0644 "$OUT_DIR/DEV_UNSIGNED"
    echo "WARNING: MOTE_UNSIGNED_DEV=1: signed offline manifest with an embedded DEVELOPMENT-ONLY key" >&2
else
    die "MOTE_SIGN_KEY is required for release builds; set MOTE_UNSIGNED_DEV=1 only for dev"
fi
chmod 0644 "$OUT_DIR/manifest.json.sig" "$OUT_DIR/build-receipt.json" "$OUT_DIR/build-receipt.json.sig" "$OUT_DIR/offline-keyring.gpg"

gpgv --keyring "$OUT_DIR/offline-keyring.gpg" "$OUT_DIR/manifest.json.sig" "$OUT_DIR/manifest.json" >/dev/null \
    || die "generated manifest signature does not verify against generated keyring"
gpgv --keyring "$OUT_DIR/offline-keyring.gpg" "$OUT_DIR/build-receipt.json.sig" "$OUT_DIR/build-receipt.json" >/dev/null \
    || die "generated build receipt signature does not verify against generated keyring"
echo "==> offline source ready: $OUT_DIR"
ls -1 "$OUT_DIR" | sed 's/^/  /'
