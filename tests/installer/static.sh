#!/usr/bin/env bash
# Static checks for the installer and live ISO integration. No Arch host needed.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
fail() { echo "installer-static: FAIL: $*" >&2; exit 1; }

# The legacy --password path must not exist anywhere in installer live assets.
if grep -R -- '--password' images/archiso/mote components/mote-installer/src packages/mote-installer scripts/build-iso.sh >/dev/null 2>&1; then
    fail "found insecure --password usage"
fi
if [ -e images/archiso/mote/airootfs/usr/local/bin/mote-install ]; then
    fail "legacy mote-install script is still present"
fi

grep -qx 'mote-installer' images/archiso/mote/packages.x86_64 || fail "live profile does not include mote-installer"
grep -qx 'pkgname=mote-installer' packages/mote-installer/PKGBUILD || fail "missing mote-installer PKGBUILD"
[ -f packages/mote-installer/MOTE-LICENSE.txt ] || fail "missing mote-installer license file"
grep -q "LicenseRef-Mote-1.0" packages/mote-installer/PKGBUILD || fail "mote-installer license field missing"
grep -q "MOTE-LICENSE.txt" packages/mote-installer/PKGBUILD || fail "mote-installer does not install license"
grep -q 'mote-installer)' scripts/build-packages.sh || fail "build-packages.sh does not stage mote-installer"
if grep -q 'mote-installer' packages/mote-desktop/PKGBUILD; then
    fail "installed desktop meta package must not depend on live-only installer"
fi

# Live boot: normal boot is unprivileged graphical; root console only for rescue.
for f in \
    images/archiso/mote/airootfs/etc/systemd/system/getty@tty1.service.d/autologin.conf \
    images/archiso/mote/airootfs/etc/systemd/system/serial-getty@ttyS0.service.d/autologin.conf; do
    grep -q '^ConditionKernelCommandLine=mote.rescue$' "$f" || fail "$f lacks rescue-only condition"
done
grep -q 'mote.rescue' images/archiso/mote/efiboot/loader/entries/02-mote-rescue.conf || fail "rescue entry lacks rescue flag"
grep -q 'systemd.mask=greetd.service' images/archiso/mote/efiboot/loader/entries/02-mote-rescue.conf || fail "rescue entry does not mask greetd"
if grep -q 'mote.rescue' images/archiso/mote/efiboot/loader/entries/01-mote-install.conf; then
    fail "normal boot entry enables rescue console"
fi

grep -q '^\[initial_session\]' images/archiso/mote/airootfs/usr/local/share/mote-live/greetd.toml || fail "live greetd has no initial session"
grep -q 'command = "/usr/local/bin/mote-live-session"' images/archiso/mote/airootfs/usr/local/share/mote-live/greetd.toml || fail "live greetd session command"
grep -q 'user = "mote"' images/archiso/mote/airootfs/usr/local/share/mote-live/greetd.toml || fail "live greetd runs as unprivileged user"
[ -L images/archiso/mote/airootfs/etc/systemd/system/display-manager.service ] || fail "display-manager.service symlink missing"
[ "$(readlink images/archiso/mote/airootfs/etc/systemd/system/display-manager.service)" = "/usr/lib/systemd/system/greetd.service" ] || fail "display-manager.service does not point at greetd"
[ -L images/archiso/mote/airootfs/etc/systemd/system/default.target ] || fail "default.target symlink missing"
[ "$(readlink images/archiso/mote/airootfs/etc/systemd/system/default.target)" = "/usr/lib/systemd/system/graphical.target" ] || fail "default.target is not graphical"

sh -n images/archiso/mote/airootfs/usr/local/bin/mote-live-session
sh -n images/archiso/mote/airootfs/usr/local/bin/mote-live-startup
grep -q 'exec /usr/bin/mote-installer' images/archiso/mote/airootfs/usr/local/bin/mote-live-startup || fail "live startup does not launch installer"

grep -q 'org.freedesktop.policykit.exec.path">/usr/bin/mote-installer-exec<' \
    images/archiso/mote/airootfs/usr/share/polkit-1/actions/org.motelinux.installer.policy || fail "polkit action does not bind executor path"
grep -q 'subject.user == "mote"' images/archiso/mote/airootfs/etc/polkit-1/rules.d/50-mote-installer.rules || fail "polkit rule does not authorize live user"

grep -q '^Server = https://' images/archiso/mote/airootfs/usr/local/share/mote-live/mirrorlist || fail "live mirrorlist has no active official mirror"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/20-mote-live-user.hook || fail "live user hook not build-only"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/21-mote-live-mirrorlist.hook || fail "live mirrorlist hook not build-only"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/22-mote-live-greetd.hook || fail "live greetd hook not build-only"
[ -f images/archiso/mote/airootfs/etc/pacman.d/hooks/zzzz99-remove-custom-hooks.hook ] || fail "custom hook cleanup hook missing"
[ -f images/archiso/mote/airootfs/usr/share/applications/mote-installer.desktop ] || fail "live installer launcher missing"
grep -q 'Exec=/usr/bin/mote-installer' images/archiso/mote/airootfs/usr/share/applications/mote-installer.desktop || fail "live installer launcher command wrong"

grep -q 'mote-live-session' images/archiso/mote/profiledef.sh || fail "profiledef lacks live script permissions"
if grep -q 'mote-install' images/archiso/mote/profiledef.sh; then fail "profiledef still references legacy mote-install"; fi

for f in scripts/build-packages.sh scripts/build-iso.sh scripts/verify-iso.sh scripts/qemu-test.sh tests/installer/vm-acceptance.sh tests/installer/live-check.sh tests/installer/installed-system-check.sh; do
    [ -f "$root/$f" ] && bash -n "$root/$f"
done
bash -n packages/mote-installer/PKGBUILD

echo "OK: installer static checks"
