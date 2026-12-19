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

grep -qx 'ttf-nerd-fonts-symbols' images/archiso/mote/packages.x86_64 || fail "live profile lacks Nerd Font symbols for Ironbar icons"
grep -qx 'ttf-nerd-fonts-symbols' images/archiso/mote/target-packages.x86_64 || fail "target package list lacks Nerd Font symbols for Ironbar icons"
grep -q "'ttf-nerd-fonts-symbols'" packages/mote-session/PKGBUILD || fail "mote-session does not depend on Nerd Font symbols"
grep -qx 'gnupg' images/archiso/mote/packages.x86_64 || fail "live profile does not include gpgv/gnupg for offline manifest verification"
grep -qx 'squashfs-tools' images/archiso/mote/packages.x86_64 || fail "live profile does not include unsquashfs"
for pkg in plymouth mote-plymouth swaybg; do
    grep -qx "$pkg" images/archiso/mote/packages.x86_64 || fail "live profile missing $pkg"
done
grep -qx 'mote-plymouth' images/archiso/mote/packages.x86_64 || fail "live profile missing mote-plymouth"
grep -qx 'mote-screensaver' images/archiso/mote/packages.x86_64 || fail "live profile missing mote-screensaver"
grep -q 'mote-screensaver' packages/mote-desktop/PKGBUILD || fail "mote-desktop does not depend on mote-screensaver"
grep -qx 'mote-shell' images/archiso/mote/target-packages.x86_64 || fail "target package list lacks mote-shell"
grep -q 'mote-shell' packages/mote-session/PKGBUILD || fail "mote-session does not depend on mote-shell"
grep -q 'mote-shell' packages/mote-desktop/PKGBUILD || fail "mote-desktop does not depend on mote-shell"
[ -f packages/mote-shell/PKGBUILD ] || fail "missing mote-shell PKGBUILD"
grep -q 'mote-shell' .github/workflows/iso.yml || fail "iso workflow does not build mote-shell"
grep -q 'plymouth' images/archiso/mote/airootfs/etc/mkinitcpio.conf.d/archiso.conf || fail "live mkinitcpio lacks plymouth hook"
grep -q 'splash' images/archiso/mote/efiboot/loader/entries/01-mote-install.conf || fail "live boot entry lacks splash"
if grep -q 'splash' images/archiso/mote/efiboot/loader/entries/02-mote-rescue.conf; then
    fail "rescue console entry should not hide diagnostics with splash"
fi
[ -f images/archiso/mote/target-packages.x86_64 ] || fail "missing clean target package list"
for pkg in base linux mkinitcpio e2fsprogs sudo plymouth mote-branding mote-cursors mote-plymouth fastfetch mote-desktop mote-session mote-screensaver mote-software mote-motectl mote-settings thunar flatpak yay swaybg swaylock swayidle brightnessctl power-profiles-daemon iwd impala pacman-contrib arch-audit fcitx5 fcitx5-chinese-addons fcitx5-gtk fcitx5-qt fcitx5-configtool; do
    grep -qx "$pkg" images/archiso/mote/target-packages.x86_64 || fail "target package list missing $pkg"
done
grep -q "'flatpak'" packages/mote-desktop/PKGBUILD || fail "mote-desktop does not depend on flatpak"
grep -q 'etc/flatpak/remotes.d/flathub.flatpakrepo' packages/mote-desktop/PKGBUILD || fail "mote-desktop does not install Flathub remote"
grep -q '^Url=https://mirrors.cernet.edu.cn/flathub$' packages/mote-desktop/flathub.flatpakrepo || fail "Flathub remote is not pointed at CERNET"
[ -f packages/yay/PKGBUILD ] || fail "missing yay PKGBUILD"
grep -q "'yay'" packages/mote-desktop/PKGBUILD || fail "mote-desktop does not depend on yay"
grep -q "'mote-motectl'" packages/mote-desktop/PKGBUILD || fail "mote-desktop does not depend on mote-motectl"
grep -q "'base-devel'" packages/yay/PKGBUILD || fail "yay package lacks base-devel prerequisite"
if grep -qx 'mote-launcher' images/archiso/mote/target-packages.x86_64; then
    fail "optional mote-launcher leaked into default target package list"
fi
if grep -Eq '^(mote-installer|archiso|mkinitcpio-archiso|archinstall)$' images/archiso/mote/target-packages.x86_64; then
    fail "live-only package leaked into target package list"
fi
grep -q 'build-offline-source.sh' scripts/build-iso.sh || fail "build-iso does not build offline source"
grep -q 'MOTE_REPO_URL' scripts/build-offline-source.sh || fail "build-offline-source lacks rolling Mote repository configuration"
grep -q 'repo.conf' scripts/build-offline-source.sh || fail "build-offline-source does not stage target repo.conf"
grep -q 'validate_mote_repo_conf' components/mote-installer/src/exec.rs || fail "installer does not validate target Mote repository configuration"
grep -q 'fn initialize_target_keyring' components/mote-installer/src/exec.rs || fail "installer does not initialize target pacman keyring"
grep -q '"--populate"' components/mote-installer/src/exec.rs || fail "installer does not populate archlinux keyring"
grep -q 'fn enable_target_services' components/mote-installer/src/exec.rs || fail "installer uses chroot-bound systemctl enable"
grep -q 'mkinitcpio_fallback_preset' components/mote-installer/src/exec.rs || fail "installer does not enable fallback initramfs in linux.preset"
grep -q 'fn mkinitcpio_fallback_preset' components/mote-installer/src/boot.rs || fail "missing fallback initramfs preset helper"
grep -q 'mote-keyring.asc' components/mote-installer/src/exec.rs || fail "installer does not import Mote repository keyring"
grep -q 'mote-keyring.asc' scripts/build-iso.sh || fail "build-iso does not stage Mote repository keyring"
grep -q 'MOTE_REPO_KEYRING' scripts/build-iso.sh || fail "build-iso ignores MOTE_REPO_KEYRING"
grep -q 'mote-keyring.asc' .github/workflows/iso.yml || fail "iso workflow does not fetch Mote repository keyring"
grep -q 'MOTE_REPO_KEYRING' .github/workflows/iso.yml || fail "iso workflow does not pass MOTE_REPO_KEYRING"
grep -q 'MoteDisplay-Regular.ttf' packages/mote-branding/PKGBUILD || fail "mote-branding does not install Mote Display font"
grep -q 'gtk-icon-theme-name=Mote' packages/mote-branding/PKGBUILD || fail "mote-branding lacks Mote GTK icon theme defaults"
grep -q 'XCURSOR_THEME=.*Mote-Crystal' packages/mote-session/mote-session || fail "session does not select Mote Crystal cursor"
grep -q '^pkgname=mote-cursors' packages/mote-cursors/PKGBUILD || fail "missing mote-cursors PKGBUILD"
[ -f packages/mote-cursors/Mote-Crystal/cursors/default ] || fail "mote-cursors theme missing"
grep -q 'Mote Display' packages/mote-session/rc.xml || fail "labwc title font is not Mote Display"
grep -q 'DejaVu Sans' packages/mote-session/mote-grid.svg || fail "wallpaper text font is not pinned to avoided tofu"
grep -q 'time-format' components/mote-installer/src/boot.rs || fail "greetd tuigreet time format is not pinned"
grep -q 'fn select_mirrorlist' components/mote-installer/src/net.rs || fail "installer lacks mirror ranking"
grep -q 'net::select_mirrorlist' components/mote-installer/src/exec.rs || fail "installer does not rank target Arch mirrors"
grep -q 'mirror-candidates/arch.mirrorlist' components/mote-installer/src/exec.rs || fail "installer does not stage mirror candidates for installed selection"
grep -q 'pub fn select_at' components/mote-settings/src/mirror.rs || fail "mote-settings lacks one-shot mirror selection"
grep -q 'mirror select' components/mote-settings/src/bin/mote-system-config.rs || fail "mote-system-config lacks mirror select CLI"
grep -q '/opt/mote/source' scripts/build-iso.sh || fail "build-iso does not stage offline source"
grep -q '/usr/share/mote/offline-keyring.gpg' scripts/build-iso.sh || fail "build-iso does not stage trusted offline keyring"
grep -q 'LIVE_SOURCE_DIR: &str = "/opt/mote/source"' components/mote-installer/src/source.rs || fail "installer source dir constant drift"
grep -q 'LIVE_TRUSTED_KEYRING: &str = "/usr/share/mote/offline-keyring.gpg"' components/mote-installer/src/source.rs || fail "installer keyring constant drift"
grep -q -- '--offline-source' scripts/verify-iso.sh || fail "verify-iso lacks offline source verification"
grep -qx 'mote-installer' images/archiso/mote/packages.x86_64 || fail "live profile does not include mote-installer"
[ -L images/archiso/mote/airootfs/etc/os-release ] || fail "live os-release symlink missing"
[ "$(readlink images/archiso/mote/airootfs/etc/os-release)" = "../usr/share/mote/os-release" ] || fail "live os-release does not point at Mote identity"
grep -Fq '/usr/share/mote/fastfetch/ascii.txt' branding/fastfetch/config.jsonc || fail "branding default logo is not ascii.txt"
grep -qx 'pkgname=mote-installer' packages/mote-installer/PKGBUILD || fail "missing mote-installer PKGBUILD"
[ -f packages/mote-installer/MOTE-LICENSE.txt ] || fail "missing mote-installer license file"
for license_file in MOTE-LICENSE.txt branding/MOTE-LICENSE.txt packages/mote-*/MOTE-LICENSE.txt; do
    cmp -s LICENSE "$license_file" || fail "MIT copy differs: $license_file"
done
cmp -s packages/mote-screensaver/MoteDisplaySC-LICENSE-legacy.txt design/assets/MoteDisplaySC-LICENSE-legacy.txt || fail "SC 0.3 license mismatch"
grep -Fxq "license=('MIT')" packages/mote-installer/PKGBUILD || fail "mote-installer license field missing"
grep -q "MOTE-LICENSE.txt" packages/mote-installer/PKGBUILD || fail "mote-installer does not install license"
grep -q 'mote-installer)' scripts/build-packages.sh || fail "build-packages.sh does not stage mote-installer"
# Plymouth boot splash package: assets, theme config, checksums and script hooks.
for f in packages/mote-plymouth/PKGBUILD packages/mote-plymouth/mote-plymouth.install packages/mote-plymouth/mote.plymouth packages/mote-plymouth/mote.script packages/mote-plymouth/mote-mark.png packages/mote-plymouth/mote-wordmark.png packages/mote-plymouth/mote-line.png packages/mote-plymouth/mote-corner-tl.png packages/mote-plymouth/mote-corner-br.png packages/mote-plymouth/mote-accent-tr.png packages/mote-plymouth/mote-label.png packages/mote-plymouth/mote-cell.png packages/mote-plymouth/mote-cell-active.png packages/mote-plymouth/mote-track.png packages/mote-plymouth/mote-fill.png packages/mote-plymouth/mote-box.png packages/mote-plymouth/MOTE-LICENSE.txt; do
    [ -f "$f" ] || fail "missing plymouth theme file: $f"
done
grep -q "^install='mote-plymouth.install'" packages/mote-plymouth/PKGBUILD || fail "plymouth PKGBUILD lacks install scriptlet"
grep -q '^post_install()' packages/mote-plymouth/mote-plymouth.install || fail "plymouth install scriptlet lacks post_install"
grep -q '^ModuleName=script' packages/mote-plymouth/mote.plymouth || fail "plymouth theme is not a script theme"
grep -q 'ImageDir=/usr/share/plymouth/themes/mote' packages/mote-plymouth/mote.plymouth || fail "plymouth theme ImageDir wrong"
grep -q 'Plymouth.SetRefreshFunction' packages/mote-plymouth/mote.script || fail "plymouth script lacks refresh animation"
grep -q 'Plymouth.SetBootProgressFunction' packages/mote-plymouth/mote.script || fail "plymouth script lacks progress hook"
grep -q 'Plymouth.SetDisplayPasswordFunction' packages/mote-plymouth/mote.script || fail "plymouth script lacks password dialog hook"
grep -q 'mote-cell-active.png' packages/mote-plymouth/mote.script || fail "plymouth script lacks Mote Grid cell scan"
grep -q 'mote-accent-tr.png' packages/mote-plymouth/mote.script || fail "plymouth script lacks top-right grid accent"
grep -q 'mote-label.png' packages/mote-plymouth/mote.script || fail "plymouth script lacks boot label"
if grep -Eq 'mote-bar|mote-beam' packages/mote-plymouth/mote.script packages/mote-plymouth/PKGBUILD; then
    fail "plymouth theme still references removed equalizer-bar assets"
fi
[ -x packages/mote-session/mote-wallpaper ] || fail "mote-wallpaper helper is missing or not executable"
grep -q 'mote-wallpaper' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-wallpaper"
grep -q '/usr/bin/mote-wallpaper apply' packages/mote-session/mote-session-startup || fail "session startup does not apply wallpaper config"
# Mote Grid idle screensaver: visual-only layer, explicit stop before swaylock.
grep -q '^pkgname=mote-screensaver' packages/mote-screensaver/PKGBUILD || fail "missing mote-screensaver PKGBUILD"
grep -q 'cargo build --release --locked' packages/mote-screensaver/PKGBUILD || fail "mote-screensaver PKGBUILD does not build the Rust client"
grep -Fq 'mote-launcher|mote-settings|mote-screensaver' scripts/build-packages.sh || fail "build-packages does not stage mote-screensaver"
[ -f components/mote-screensaver/Cargo.lock ] || fail "missing mote-screensaver Cargo.lock"
[ -f components/mote-screensaver/src/app.rs ] || fail "missing mote-screensaver renderer"
grep -q 'pub const NODES: usize = 11' components/mote-screensaver/src/app.rs || fail "screensaver lacks Mote Grid node row"
grep -q 'Layer::Overlay' components/mote-screensaver/src/layer.rs || fail "screensaver is not an overlay layer"
grep -q 'KeyboardInteractivity::Exclusive' components/mote-screensaver/src/layer.rs || fail "screensaver does not capture input while visible"
grep -q 'request_repaint_after' components/mote-screensaver/src/app.rs || fail "screensaver lacks event timer"
grep -q '^default_timeout=300' packages/mote-session/mote-idle || fail "mote-idle does not schedule simple screensaver"
grep -q 'resume "$stop_saver"' packages/mote-session/mote-idle || fail "mote-idle does not stop screensaver on activity"
grep -q 'timeout "$timeout"' packages/mote-session/mote-idle || fail "mote-idle lacks configurable screensaver timeout"
grep -q 'timeout "$lock_timeout"' packages/mote-session/mote-idle || fail "mote-idle lacks configurable lock timeout"
[ -x packages/mote-session/mote-idle ] || fail "mote-idle manager is missing or not executable"
grep -q 'mote-idle' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-idle"
grep -q '/usr/bin/mote-idle' packages/mote-session/mote-session-startup || fail "session startup does not run mote-idle"
grep -q 'stop_screensaver' packages/mote-session/mote-wallpaper || fail "lock helper does not stop screensaver"
[ -x packages/mote-session/mote-preview ] || fail "mote-preview is missing or not executable"
grep -q 'mote-preview' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-preview"
grep -q 'WLR_BACKENDS=headless' packages/mote-session/mote-preview || fail "mote-preview is not isolated on a headless Wayland backend"
if grep -q 'systemctl --user' packages/mote-session/mote-preview; then fail "mote-preview touches the live user session"; fi
grep -q '"position": "top"' packages/mote-session/ironbar-config.json || fail "Ironbar default bar is not anchored to the top"
grep -q '"height": 42' packages/mote-session/ironbar-config.json || fail "Ironbar default bar height is wrong"
grep -q 'background-image: none' packages/mote-session/ironbar-style.css || fail "Ironbar default style does not reset theme background images"
[ -x packages/mote-session/mote-bar ] || fail "mote-bar supervisor is missing or not executable"
[ -x packages/mote-session/mote-session-control ] || fail "mote-session-control is missing or not executable"
grep -q 'mote-bar' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-bar"
grep -q 'mote-session-control' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-session-control"
grep -q 'ExecStart=/usr/bin/mote-bar' packages/mote-session/mote-bar.service || fail "mote-bar.service does not start mote-bar"
grep -q 'Conflicts=ironbar.service' packages/mote-session/mote-bar.service || fail "mote-bar.service does not stop legacy ironbar.service"
grep -q 'ExecStart=/usr/bin/mote-idle' packages/mote-session/mote-idle.service || fail "mote-idle.service does not start mote-idle"
grep -q 'cat mote-bar.service' packages/mote-session/mote-session-startup || fail "session startup does not start mote-bar.service"
grep -q 'cat mote-idle.service' packages/mote-session/mote-session-startup || fail "session startup does not start mote-idle.service"
grep -q 'ironbar-fallback.json' packages/mote-session/PKGBUILD || fail "mote-session does not package fallback bar config"
grep -q 'snapshot --if-missing' packages/mote-session/mote-bar || fail "mote-bar lacks initial last-good snapshot"
grep -q 'recover' packages/mote-session/mote-session-control || fail "mote-session-control lacks recovery"
grep -q 'stop_stray_bars' packages/mote-session/mote-session-control || fail "mote-session-control lacks duplicate bar cleanup"
grep -q 'mote-screensaver' packages/mote-session/PKGBUILD || fail "mote-session does not declare screensaver optional dependency"
grep -q 'load_locale_conf' packages/mote-session/mote-session || fail "mote-session does not load system locale"
grep -q 'LANG LANGUAGE' packages/mote-session/mote-session-startup || fail "session startup does not import locale environment"
grep -q 'mote-userdirs init' packages/mote-session/mote-session-startup || fail "session startup does not initialize user directories"
grep -q 'DefaultIM=pinyin' packages/mote-session/fcitx5-profile || fail "fcitx5 profile lacks pinyin"
grep -q 'fcitx5-profile "$pkgdir/usr/share/mote/config/fcitx5/profile"' packages/mote-session/PKGBUILD || fail "mote-session does not install fcitx5 profile template"
grep -q 'fuzzel.ini "$pkgdir/usr/share/mote/config/fuzzel/fuzzel.ini"' packages/mote-session/PKGBUILD || fail "mote-session does not install fuzzel template"
grep -q 'foot.ini "$pkgdir/usr/share/mote/config/foot/foot.ini"' packages/mote-session/PKGBUILD || fail "mote-session does not install foot template"
grep -q 'seed_user_config /usr/share/mote/config/foot/foot.ini' packages/mote-session/mote-session-startup || fail "session startup does not seed foot default"
grep -q 'seed_user_config /usr/share/mote/config/fuzzel/fuzzel.ini' packages/mote-session/mote-session-startup || fail "session startup does not seed fuzzel default"
if grep -q 'etc/skel\|etc/xdg/fuzzel\|etc/xdg/foot' packages/mote-session/PKGBUILD; then fail "mote-session PKGBUILD double-writes or conflicts with upstream defaults"; fi
grep -q 'fn seed_user_dirs' components/mote-installer/src/exec.rs || fail "installer does not seed target user directories"
grep -q 'mote-userdirs' components/mote-installer/src/exec.rs || fail "installer does not call mote-userdirs"
grep -q 'mote-userdirs' packages/mote-session/PKGBUILD || fail "mote-session does not package mote-userdirs"
if command -v sha256sum >/dev/null; then hash_cmd=(sha256sum); else hash_cmd=(shasum -a 256); fi
(
    source packages/mote-plymouth/PKGBUILD
    cd packages/mote-plymouth
    for i in "${!source[@]}"; do
        printf '%s  %s\n' "${sha256sums[i]}" "${source[i]}" | "${hash_cmd[@]}" -c - >/dev/null
    done
) || fail "mote-plymouth PKGBUILD checksum mismatch"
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
bash -n images/archiso/mote/airootfs/usr/local/bin/mote-rescue-repo
grep -q 'mote-rescue-repo' images/archiso/mote/profiledef.sh || fail "profiledef lacks rescue repo script permissions"
grep -q 'exec /usr/bin/mote-installer' images/archiso/mote/airootfs/usr/local/bin/mote-live-startup || fail "live startup does not launch installer"

grep -q 'org.freedesktop.policykit.exec.path">/usr/bin/mote-installer-exec<' \
    images/archiso/mote/airootfs/usr/share/polkit-1/actions/org.motelinux.installer.policy || fail "polkit action does not bind executor path"
grep -q 'subject.user == "mote"' images/archiso/mote/airootfs/etc/polkit-1/rules.d/50-mote-installer.rules || fail "polkit rule does not authorize live user"

grep -q '^Server = https://' images/archiso/mote/airootfs/usr/local/share/mote-live/mirrorlist || fail "live mirrorlist has no active official mirror"
for mirror in mirrors.ustc.edu.cn/archlinux mirror.nju.edu.cn/archlinux; do
    grep -q "Server = https://$mirror/\$repo/os/\$arch" packages/mote-session/mirror-candidates || fail "mirror candidate missing $mirror"
    grep -q "Server = https://$mirror/\$repo/os/\$arch" images/archiso/mote/airootfs/usr/local/share/mote-live/mirrorlist || fail "live mirrorlist missing $mirror"
done
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/20-mote-live-user.hook || fail "live user hook not build-only"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/21-mote-live-mirrorlist.hook || fail "live mirrorlist hook not build-only"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/22-mote-live-greetd.hook || fail "live greetd hook not build-only"
grep -q 'remove from airootfs!' images/archiso/mote/airootfs/etc/pacman.d/hooks/23-mote-live-plymouth.hook || fail "live plymouth hook not build-only"
grep -q 'plymouth-set-default-theme mote' images/archiso/mote/airootfs/etc/pacman.d/hooks/23-mote-live-plymouth.hook || fail "live plymouth hook does not select Mote theme"
[ -f images/archiso/mote/airootfs/etc/pacman.d/hooks/zzzz99-remove-custom-hooks.hook ] || fail "custom hook cleanup hook missing"
[ -f images/archiso/mote/airootfs/usr/share/applications/org.motelinux.Installer.desktop ] || fail "live installer launcher missing"
grep -q 'Exec=/usr/bin/mote-installer' images/archiso/mote/airootfs/usr/share/applications/org.motelinux.Installer.desktop || fail "live installer launcher command wrong"

grep -q 'mote-live-session' images/archiso/mote/profiledef.sh || fail "profiledef lacks live script permissions"
if grep -q 'mote-install' images/archiso/mote/profiledef.sh; then fail "profiledef still references legacy mote-install"; fi

for f in scripts/build-packages.sh scripts/build-iso.sh scripts/build-offline-source.sh scripts/verify-iso.sh scripts/qemu-test.sh tests/installer/vm-acceptance.sh tests/installer/live-check.sh tests/installer/installed-system-check.sh tests/installer/vm-disk-guard.sh; do
    [ -f "$root/$f" ] && bash -n "$root/$f"
done
if command -v qemu-img >/dev/null; then
    guard_tmp=$(mktemp -d "${TMPDIR:-/tmp}/mote-guard.XXXXXX")
    trap 'rm -rf -- "$guard_tmp"' EXIT
    tests/installer/vm-disk-guard.sh new --state-dir "$guard_tmp/vm" --disk-size 1G >/dev/null
    tests/installer/vm-disk-guard.sh baseline --state-dir "$guard_tmp/vm" >/dev/null
    tests/installer/vm-disk-guard.sh verify --state-dir "$guard_tmp/vm" >/dev/null
    rm -rf -- "$guard_tmp"
    trap - EXIT
fi
bash -n packages/mote-installer/PKGBUILD
bash -n packages/mote-plymouth/PKGBUILD

for f in components/mote-installer/src/hardware/mod.rs components/mote-installer/src/hardware/probe.rs components/mote-installer/src/hardware/policy.rs; do
    [ -f "$root/$f" ] || fail "missing hardware module $f"
done
grep -q 'pub mod hardware;' components/mote-installer/src/lib.rs || fail "installer lib missing hardware module"
grep -q 'pub mod deploy;' components/mote-installer/src/lib.rs || fail "installer lib missing deploy module"
[ -x packages/mote-session/mote-hw-diag ] || fail "mote-session lacks executable first-login hardware diagnostic"
sh -n packages/mote-session/mote-hw-diag || fail "mote-hw-diag syntax error"
grep -q 'mote-hw-diag' packages/mote-session/PKGBUILD || fail "mote-session package does not install mote-hw-diag"

python3 tests/installer/driver-baseline.py
tests/installer/upgrade-parity.sh

echo "OK: installer static checks"
