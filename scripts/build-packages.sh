#!/usr/bin/env bash
# Build Mote's own Arch packages (standard PKGBUILDs) into a local pacman repository.
# Must run on Arch Linux (or an Arch container) with base-devel + repo-add.
# Signing: set MOTE_SIGN_KEY=<gpg-key-id> to sign packages and the repo database.
# Without MOTE_SIGN_KEY the output is an UNSIGNED development repository; never release it.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
REPO_DIR=${REPO_DIR:-"$ROOT/dist/repo/x86_64"}
SIGN_KEY=${MOTE_SIGN_KEY:-}

command -v makepkg >/dev/null || { echo "build-packages: makepkg not found; run in Arch Linux" >&2; exit 1; }
command -v repo-add >/dev/null || { echo "build-packages: repo-add not found; install pacman/contrib tools" >&2; exit 1; }
command -v bsdtar >/dev/null || true

if [ "$(id -u)" -eq 0 ]; then
    builder=${SUDO_USER:-}
    if [ -z "$builder" ] || [ "$builder" = root ] || ! id "$builder" >/dev/null 2>&1; then
        builder=motebuild
        id "$builder" >/dev/null 2>&1 || useradd -m -s /bin/bash "$builder"
    fi
    command -v runuser >/dev/null || { echo "build-packages: runuser (util-linux) is required when run as root" >&2; exit 1; }
    mkdir -p "$REPO_DIR" "$ROOT/dist"
    chown -R "$builder" "$REPO_DIR" "$ROOT/dist"
    builder_home=$(getent passwd "$builder" | cut -d: -f6 || true)
    [ -n "$builder_home" ] && [ -d "$builder_home" ] || builder_home=/tmp
    if [ -n "$SIGN_KEY" ] && [ "$builder" = motebuild ]; then
        echo "build-packages: warning: MOTE_SIGN_KEY is set but signing runs as unprivileged $builder with an empty keyring" >&2
    fi
    exec runuser -u "$builder" -- env \
        HOME="$builder_home" USER="$builder" LOGNAME="$builder" \
        REPO_DIR="$REPO_DIR" MOTE_SIGN_KEY="$SIGN_KEY" \
        "$ROOT/scripts/build-packages.sh" "$@"
fi

mkdir -p "$REPO_DIR" "$ROOT/dist"
rm -f "$REPO_DIR"/mote.db* "$REPO_DIR"/mote.files* 2>/dev/null || true
# Keep build work under dist/ (disk-backed); /tmp may be a small tmpfs on build VMs/containers.
BUILD_WORK=${MOTE_BUILD_WORK:-"$ROOT/dist/build-work"}
mkdir -p "$BUILD_WORK"

for pkgdir in "$ROOT"/packages/*/; do
    [ -f "$pkgdir/PKGBUILD" ] || continue
    pkgname=$(basename "$pkgdir")
    if [ -n "${MOTE_ONLY_PACKAGES:-}" ]; then
        case " $MOTE_ONLY_PACKAGES " in
            *" $pkgname "*) ;;
            *) echo "==> skipping $pkgname (not in MOTE_ONLY_PACKAGES)"; continue ;;
        esac
    fi
    echo "==> building $pkgname"
    case "$pkgname" in
        mote-branding)
            # Existing branding package uses its own wrapper because sources live in branding/.
            rm -f "$ROOT"/dist/mote-branding-*.pkg.tar.zst "$ROOT"/dist/mote-branding-*.pkg.tar.zst.sig
            MOTE_SIGN_KEY="$SIGN_KEY" "$ROOT/scripts/build-branding" -f
            for f in "$ROOT"/dist/mote-branding-*.pkg.tar.zst; do
                [ -e "$f" ] || { echo "build-packages: mote-branding produced no package" >&2; exit 1; }
                cp -f "$f" "$REPO_DIR/"
                if [ -f "$f.sig" ]; then
                    cp -f "$f.sig" "$REPO_DIR/"
                fi
            done
            ;;
        mote-installer)
            work="$BUILD_WORK/mote-installer"
            rm -rf -- "$work"
            mkdir -p "$work"
            cp "$ROOT/packages/mote-installer/PKGBUILD" "$work/PKGBUILD"
            cp "$ROOT/packages/mote-installer/MOTE-LICENSE.txt" "$work/"
            tree="$work/repo/mote-desktop"
            mkdir -p "$tree/components/mote-style" "$tree/components/mote-installer" "$work/repo/mote-catalog"
            cp -a "$ROOT/components/mote-style/Cargo.toml" "$ROOT/components/mote-style/src" \
                "$tree/components/mote-style/"
            cp -a "$ROOT/components/mote-installer/Cargo.toml" \
                "$ROOT/components/mote-installer/Cargo.lock" \
                "$ROOT/components/mote-installer/src" \
                "$ROOT/components/mote-installer/assets" \
                "$tree/components/mote-installer/"
            cp -a "$ROOT/../mote-catalog/Cargo.toml" "$ROOT/../mote-catalog/catalog.toml" \
                "$ROOT/../mote-catalog/src" "$work/repo/mote-catalog/"
            sign_args=()
            if [ -n "$SIGN_KEY" ]; then
                sign_args=(--sign --key "$SIGN_KEY")
            fi
            (
                cd "$work"
                PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
            )
            rm -rf -- "$work"
            ;;
        mote-welcome)
            work="$BUILD_WORK/$pkgname"
            rm -rf -- "$work"
            mkdir -p "$work/docs"
            cp "$ROOT/packages/$pkgname/PKGBUILD" "$ROOT/packages/$pkgname/MOTE-LICENSE.txt" \
                "$ROOT/packages/$pkgname/mote-welcome" "$ROOT/packages/$pkgname/mote-welcome.desktop" "$work/"
            cp -a "$ROOT/docs/user" "$work/docs/user"
            sign_args=()
            if [ -n "$SIGN_KEY" ]; then
                sign_args=(--sign --key "$SIGN_KEY")
            fi
            (
                cd "$work"
                PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
            )
            rm -rf -- "$work"
            ;;
        mote-terminal|mote-bash-config|mote-zsh-config|mote-fish-config|mote-starship-config)
            work="$BUILD_WORK/$pkgname"
            rm -rf -- "$work"
            mkdir -p "$work/terminal"
            cp "$ROOT/packages/$pkgname/PKGBUILD" "$ROOT/packages/$pkgname/MOTE-LICENSE.txt" "$work/"
            cp -a "$ROOT/terminal/common" "$ROOT/terminal/bash" "$ROOT/terminal/zsh" \
                "$ROOT/terminal/fish" "$ROOT/terminal/starship" \
                "$ROOT/terminal/completions" "$ROOT/terminal/mote-terminal-preview" \
                "$ROOT/terminal/mote-terminal-config" "$work/terminal/"
            sign_args=()
            if [ -n "$SIGN_KEY" ]; then
                sign_args=(--sign --key "$SIGN_KEY")
            fi
            (
                cd "$work"
                PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
            )
            rm -rf -- "$work"
            ;;
        mote-launcher|mote-settings|mote-screensaver|mote-shell)
            work="$BUILD_WORK/$pkgname"
            rm -rf -- "$work"
            mkdir -p "$work/components/mote-style" "$work/components/$pkgname"
            cp "$ROOT/packages/$pkgname/PKGBUILD" "$ROOT/packages/$pkgname/MOTE-LICENSE.txt" "$work/"
            if [ -f "$ROOT/packages/$pkgname/MIT-legacy.txt" ]; then
                cp "$ROOT/packages/$pkgname/MIT-legacy.txt" "$work/"
            fi
            cp -a "$ROOT/components/mote-style/Cargo.toml" "$ROOT/components/mote-style/src" \
                "$work/components/mote-style/"
            cp -a "$ROOT/components/$pkgname/Cargo.toml" "$ROOT/components/$pkgname/Cargo.lock" \
                "$ROOT/components/$pkgname/src" "$work/components/$pkgname/"
            if [ -d "$ROOT/components/$pkgname/assets" ]; then
                cp -a "$ROOT/components/$pkgname/assets" "$work/components/$pkgname/"
            fi
            if [ -d "$ROOT/components/$pkgname/integration" ]; then
                cp -a "$ROOT/components/$pkgname/integration" "$work/components/$pkgname/"
            fi
            sign_args=()
            if [ -n "$SIGN_KEY" ]; then
                sign_args=(--sign --key "$SIGN_KEY")
            fi
            (
                cd "$work"
                PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
            )
            rm -rf -- "$work"
            ;;
        *)
            work="$BUILD_WORK/$pkgname"
            rm -rf -- "$work"
            mkdir -p "$work"
            cp -a "$pkgdir/." "$work/"
            sign_args=()
            if [ -n "$SIGN_KEY" ]; then
                sign_args=(--sign --key "$SIGN_KEY")
            fi
            (
                cd "$work"
                PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
            )
            rm -rf -- "$work"
            ;;
    esac
done

catalog_root="$ROOT/../mote-catalog"
if [ -n "$catalog_root" ]; then
    for catalog_pkg in mote-software mote-motectl; do
        if [ -n "${MOTE_ONLY_PACKAGES:-}" ]; then
            case " $MOTE_ONLY_PACKAGES " in
                *" $catalog_pkg "*) ;;
                *) echo "==> skipping $catalog_pkg (not in MOTE_ONLY_PACKAGES)"; continue ;;
            esac
        fi
        [ -f "$catalog_root/packages/$catalog_pkg/PKGBUILD" ] || {
            echo "build-packages: missing sibling mote-catalog package $catalog_pkg" >&2
            exit 1
        }
        echo "==> building $catalog_pkg (from mote-catalog)"
        work="$BUILD_WORK/$catalog_pkg"
        rm -rf -- "$work"
        mkdir -p "$work"
        cp "$catalog_root/packages/$catalog_pkg/PKGBUILD" "$work/PKGBUILD"
        mkdir -p "$work/catalog"
        cp "$catalog_root/packages/$catalog_pkg/MOTE-LICENSE.txt" "$work/catalog/"
        cp -a "$catalog_root/Cargo.toml" "$catalog_root/Cargo.lock" "$catalog_root/catalog.toml" "$catalog_root/src" "$work/catalog/"
        if [ "$catalog_pkg" = "mote-software" ]; then
            mkdir -p "$work/catalog/software"
            cp -a "$catalog_root/software/Cargo.toml" "$catalog_root/software/Cargo.lock" \
                "$catalog_root/software/src" "$catalog_root/software/assets" \
                "$catalog_root/software/mote-software.desktop" "$work/catalog/software/"
        fi
        sign_args=()
        if [ -n "$SIGN_KEY" ]; then
            sign_args=(--sign --key "$SIGN_KEY")
        fi
        (
            cd "$work"
            PKGDEST="$REPO_DIR" makepkg --cleanbuild --nodeps -f "${sign_args[@]}"
        )
        rm -rf -- "$work"
    done
fi

ls -1 "$REPO_DIR"/*.pkg.tar.zst >/dev/null 2>&1 || { echo "build-packages: no packages built" >&2; exit 1; }

# Collect all built packages from packages/* outputs (mote-branding copied above).
if [ "$SIGN_KEY" != "" ]; then
    repo-add --sign --key "$SIGN_KEY" "$REPO_DIR/mote.db.tar.zst" "$REPO_DIR"/*.pkg.tar.zst
else
    echo "WARNING: MOTE_SIGN_KEY not set; building an UNSIGNED development repository." >&2
    repo-add "$REPO_DIR/mote.db.tar.zst" "$REPO_DIR"/*.pkg.tar.zst
fi

echo "==> repository ready: $REPO_DIR"
ls -1 "$REPO_DIR" | sed 's/^/  /'
