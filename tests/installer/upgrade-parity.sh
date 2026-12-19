#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

# Target desktop packages must be reachable from the default meta package
# dependency closure, or be explicitly part of the base/system allowlist.
source packages/mote-desktop/PKGBUILD
meta_depends=" ${depends[*]} "
base_allow=" base linux linux-firmware intel-ucode amd-ucode mkinitcpio e2fsprogs dosfstools sudo mesa vulkan-icd-loader vulkan-intel vulkan-radeon vulkan-swrast "
while IFS= read -r pkg; do
    pkg=${pkg%%#*}
    pkg=$(printf '%s' "$pkg" | tr -d '[:space:]')
    [ -n "$pkg" ] || continue
    [ "$pkg" = "mote-desktop" ] && continue
    case "$pkg" in
        mote-*)
            case "$meta_depends" in
                *" $pkg "*) ;;
                *) fail "target package $pkg is not in mote-desktop depends" ;;
            esac
            ;;
        *)
            case "$meta_depends" in
                *" $pkg "*) continue ;;
            esac
            case "$base_allow" in
                *" $pkg "*) ;;
                *) fail "target package $pkg is neither a meta dependency nor an allowlisted base/system package" ;;
            esac
            ;;
    esac
done < images/archiso/mote/target-packages.x86_64

# Installer-written defaults that must remain upgradeable by package-owned
# templates/migrations.
grep -q "^install='mote-session.install'" packages/mote-session/PKGBUILD || fail "mote-session lacks install scriptlet"
grep -q 'greetd.toml "$pkgdir/usr/share/mote/config/greetd.toml"' packages/mote-session/PKGBUILD || fail "mote-session does not install greetd template"
grep -q '^post_upgrade()' packages/mote-session/mote-session.install || fail "mote-session install lacks post_upgrade"
grep -q '_mote_migrate_mkinitcpio' packages/mote-session/mote-session.install || fail "mote-session install lacks mkinitcpio migration"
grep -q '_mote_migrate_mkinitcpio_preset' packages/mote-session/mote-session.install || fail "mote-session install lacks fallback preset migration"
grep -q '_mote_migrate_boot_entries' packages/mote-session/mote-session.install || fail "mote-session install lacks boot entry migration"
grep -q 'tuigreet --time --cmd /usr/bin/mote-session' packages/mote-session/mote-session.install || fail "greetd migration does not cover oldest Mote template"
grep -q "time-format '%Y-%m-%d %H:%M' --greeting 'Mote Linux'" packages/mote-session/mote-session.install || fail "greetd migration does not cover intermediate Mote template"

grep -q 'mirror-candidates "$pkgdir/usr/share/mote/config/mirror-candidates/arch.mirrorlist"' packages/mote-session/PKGBUILD || fail "mote-session does not own mirror candidate list"
grep -q 'candidate_path.exists()' components/mote-installer/src/exec.rs || fail "installer does not preserve package-owned mirror candidates"
grep -q "'mirror-candidates'" packages/mote-session/PKGBUILD || fail "mirror-candidates missing from mote-session source"
grep -q 'config/mirror-candidates/arch.mirrorlist' components/mote-settings/src/mirror.rs || fail "mirror CLI does not use package-owned candidate path"
grep -q '_mote_cleanup_legacy_mirror_candidates' packages/mote-session/mote-session.install || fail "mote-session install lacks legacy mirror candidate cleanup"

grep -q 'pacman-key --populate mote' packages/mote-keyring/mote-keyring.install || fail "mote-keyring install lacks keyring populate migration"
grep -q 'mote-system-config repo repair' components/mote-settings/integration/90-mote-repo.hook || fail "repo repair hook missing"

if grep -q '/etc/skel' packages/mote-session/PKGBUILD; then
    fail "mote-session still writes defaults into /etc/skel"
fi

grep -q '^post_upgrade()' packages/mote-plymouth/mote-plymouth.install || fail "mote-plymouth install lacks post_upgrade theme migration"
bash -n tests/installer/upgrade-parity-snapshot.sh || fail "upgrade parity snapshot script syntax error"
tests/installer/upgrade-parity-snapshot.sh selftest || fail "upgrade parity snapshot self-test failed"

[ -f docs/system/upgrade-parity.md ] || fail "upgrade parity policy document missing"

echo "OK: upgrade parity static checks"
