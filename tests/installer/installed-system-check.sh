#!/usr/bin/env bash
# Run inside the installed Mote system (root shell) to verify boot/login isolation.
set -euo pipefail
fail() { echo "installed-check: FAIL: $*" >&2; exit 1; }
[ "$(id -u)" -eq 0 ] || fail "run as root"
# Exercise plain fastfetch without the tester's personal overrides.
(
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    cd "$home"
    pacman -Q mote-branding plymouth mote-plymouth swaybg fastfetch >/dev/null
    test -x /usr/bin/mote-fetch
    HOME="$home" XDG_CONFIG_HOME="$home/.config" fastfetch --pipe false -s os > output
    grep -Fq "$(head -1 /usr/share/mote/fastfetch/ascii.txt)" output || fail "default Mote ASCII logo missing"
    grep -Fq 'Mote Linux' output || fail "fastfetch OS row is not Mote Linux"
)
[ -L /etc/os-release ] || fail "/etc/os-release symlink missing"
[ "$(readlink /etc/os-release)" = "../usr/share/mote/os-release" ] || fail "/etc/os-release does not point at Mote identity"
grep -qx 'ID=mote' /etc/os-release || fail "ID=mote missing"
grep -qx 'ID_LIKE=arch' /etc/os-release || fail "ID_LIKE=arch missing"
grep -qx 'LOGO=mote-logo' /etc/os-release || fail "LOGO=mote-logo missing"
if pacman -Qo /etc/os-release >/dev/null 2>&1; then fail "/etc/os-release must not be package-owned"; fi
pacman -Qo /usr/lib/os-release >/dev/null || fail "/usr/lib/os-release package ownership missing"


grep -q '^SigLevel *= *Required' /etc/pacman.conf || fail "target pacman.conf uses weak SigLevel"
if [ -f /usr/share/mote/repo.conf ]; then
    grep -q '^\[mote\]' /etc/pacman.conf || fail "target pacman.conf missing [mote] repository section"
    grep -Eq '^Server = https?://' /usr/share/mote/repo.conf || fail "target Mote repository server is not http(s)"
    grep -Eq '^Server = https?://' /etc/pacman.conf || fail "target pacman.conf missing Mote repository server"
    if grep -q 'file://' /etc/pacman.conf; then fail "file:// repository leaked into target pacman.conf"; fi
else
    if grep -Eq '^\s*\[mote\]|file://' /etc/pacman.conf; then
        fail "live-only repository leaked into target pacman.conf"
    fi
fi
grep -Eq '^[[:space:]]*Server[[:space:]]*=[[:space:]]*https://' /etc/pacman.d/mirrorlist || fail "target mirrorlist has no active HTTPS mirror"

[ -f /boot/loader/loader.conf ] || fail "missing systemd-boot loader.conf"
grep -q '^default mote-linux.conf' /boot/loader/loader.conf || fail "loader.conf default entry wrong"
grep -q '^editor no' /boot/loader/loader.conf || fail "boot editor must be disabled"
[ -f /boot/loader/entries/mote-linux.conf ] || fail "missing main boot entry"
[ -f /boot/loader/entries/mote-linux-fallback.conf ] || fail "missing fallback recovery entry"
grep -q '^linux   /vmlinuz-linux' /boot/loader/entries/mote-linux.conf || fail "boot entry kernel path"
grep -q '^initrd  /initramfs-linux.img' /boot/loader/entries/mote-linux.conf || fail "boot entry initrd path"
grep -q 'options root=UUID=' /boot/loader/entries/mote-linux.conf || fail "boot entry root UUID missing"
grep -q 'splash' /boot/loader/entries/mote-linux.conf || fail "boot entry lacks splash for Plymouth theme"
[ -f /usr/share/plymouth/themes/mote/mote.plymouth ] || fail "Mote Plymouth theme missing"
[ -f /usr/share/plymouth/themes/mote/mote.script ] || fail "Mote Plymouth script missing"
grep -Eq '^Theme=mote' /etc/plymouth/plymouthd.conf || fail "Plymouth default theme is not Mote"
grep -Eq '^HOOKS=.*plymouth' /etc/mkinitcpio.conf || fail "plymouth hook missing from mkinitcpio.conf"
if command -v lsinitcpio >/dev/null 2>&1; then
    lsinitcpio /boot/initramfs-linux.img | grep -q 'plymouth/themes/mote' || fail "initramfs does not embed Mote Plymouth theme"
fi
[ -f /usr/share/mote/wallpapers/mote-grid.png ] || fail "Mote Grid wallpaper missing"
[ -f /usr/share/mote/config/mako ] || fail "Mote mako defaults missing"
[ -f /usr/share/mote/config/ironbar/config.json ] || fail "Mote Ironbar defaults missing"
[ -x /usr/bin/mote-wallpaper ] || fail "mote-wallpaper helper missing"
[ -x /usr/bin/mote-screensaver ] || fail "mote-screensaver missing"
[ -x /usr/bin/mote-idle ] || fail "mote-idle manager missing"
[ -x /usr/bin/mote-preview ] || fail "mote-preview isolated preview missing"
[ -x /usr/bin/mote-userdirs ] || fail "mote-userdirs missing"
[ -f /usr/share/mote/config/fcitx5/profile ] || fail "fcitx5 default profile missing"
grep -q 'DefaultIM=pinyin' /usr/share/mote/config/fcitx5/profile || fail "fcitx5 default profile lacks pinyin"
[ -f /usr/share/mote/config/fuzzel/fuzzel.ini ] || fail "Mote fuzzel template missing"
[ -f /usr/share/mote/config/foot/foot.ini ] || fail "Mote foot template missing"
[ -f /etc/xdg/labwc/rc.xml ] || fail "Mote Labwc defaults missing"
[ -f /etc/xdg/labwc/menu.xml ] || fail "Mote Labwc menu defaults missing"
for dup in /etc/skel/.config/fuzzel/fuzzel.ini /etc/skel/.config/foot/foot.ini \
    /etc/skel/.config/labwc/rc.xml /etc/skel/.config/labwc/menu.xml \
    /etc/skel/.config/ironbar/config.json /etc/skel/.config/ironbar/style.css \
    /etc/skel/.config/fcitx5/profile; do
    [ ! -e "$dup" ] || fail "duplicate Mote default leaked to /etc/skel: $dup"
done
grep -q 'load_locale_conf' /usr/bin/mote-session || fail "session wrapper does not load locale.conf"
grep -q 'mote-userdirs init' /usr/bin/mote-session-startup || fail "session startup does not initialize user directories"
[ -x /usr/bin/mote-hw-diag ] || fail "first-login hardware diagnostic missing"
grep -q 'mote-hw-diag --first-login' /usr/bin/mote-session-startup || fail "session startup lacks one-shot hardware diagnostic"
[ -f /var/lib/mote/install-hardware.conf ] || fail "installer hardware diagnostic record missing"
grep -q '^root_uuid=' /var/lib/mote/install-hardware.conf || fail "installer hardware record lacks root UUID"
grep -q '^controller_driver=' /var/lib/mote/install-hardware.conf || fail "installer hardware record lacks controller evidence"
[ -x /usr/bin/mote-bar ] || fail "mote-bar supervisor missing"
[ -x /usr/bin/mote-session-control ] || fail "mote-session-control missing"
[ -x /usr/bin/mote-shell ] || fail "mote-shell default panel missing"
[ -x /usr/bin/mote-config ] || fail "mote-config missing"
grep -q 'bar_provider=mote-shell' /usr/bin/mote-bar || fail "mote-bar default provider is not mote-shell"
(
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    [ "$(HOME="$home" XDG_CONFIG_HOME="$home/.config" mote-config get bar.provider)" = "mote-shell" ] || fail "mote-config default bar.provider is not mote-shell"
)
[ -f /usr/lib/systemd/user/mote-bar.service ] || fail "mote-bar.service missing"
[ -f /usr/lib/systemd/user/mote-idle.service ] || fail "mote-idle.service missing"
[ -f /usr/share/mote/config/ironbar/fallback.json ] || fail "simple fallback bar config missing"
grep -q 'cat mote-bar.service' /usr/bin/mote-session-startup || fail "session startup does not use mote-bar.service"
grep -q 'start mote-idle.service' /usr/bin/mote-session-startup || fail "session startup does not use mote-idle.service"
grep -q '^default_timeout=300' /usr/bin/mote-idle || fail "mote-idle lacks default idle screensaver schedule"
grep -q 'timeout "$lock_timeout"' /usr/bin/mote-idle || fail "mote-idle lacks configurable lock timeout"
grep -q '/usr/bin/mote-idle' /usr/bin/mote-session-startup || fail "session startup does not use mote-idle"
[ -f /usr/share/themes/Mote/labwc/themerc ] || fail "Mote Labwc theme missing"
[ -f /boot/EFI/systemd/systemd-bootx64.efi ] || fail "systemd-boot binary missing from ESP"
[ -f /boot/EFI/BOOT/BOOTX64.EFI ] || fail "EFI fallback loader missing"
root_uuid=$(findmnt -no UUID /)
grep -q "root=UUID=$root_uuid" /boot/loader/entries/mote-linux.conf || fail "boot root UUID mismatch"

grep -q 'tuigreet' /etc/greetd/config.toml || fail "greetd is not configured for tuigreet"
grep -q -- '--cmd /usr/bin/mote-session' /etc/greetd/config.toml || fail "greetd does not launch Mote session"
grep -q -- "--custom-title 'Mote Linux'" /etc/greetd/config.toml || fail "greetd lacks Mote login title"
grep -q -- "--theme 'border=lightblue;text=white;time=gray;title=lightcyan;greet=lightcyan;prompt=lightcyan;input=white;action=gray;button=lightblue;container=black'" /etc/greetd/config.toml || fail "greetd lacks Mote Grid theme"
grep -q -- '--remember' /etc/greetd/config.toml || fail "greetd does not remember the last username"
grep -q -- '--asterisks' /etc/greetd/config.toml || fail "greetd does not show password feedback"
[ -f /usr/share/mote/config/greetd.toml ] || fail "Mote greetd template missing"
[ -L /etc/systemd/system/display-manager.service ] || fail "display-manager.service missing"
[ "$(readlink /etc/systemd/system/display-manager.service)" = "/usr/lib/systemd/system/greetd.service" ] || fail "display-manager is not greetd"
for svc in greetd.service systemd-networkd.service systemd-resolved.service systemd-timesyncd.service; do
    systemctl is-enabled "$svc" >/dev/null 2>&1 || fail "$svc is not enabled"
done

for live_only in \
    /usr/bin/mote-installer \
    /usr/bin/mote-installer-exec \
    /usr/local/bin/mote-live-session \
    /usr/local/bin/mote-live-startup \
    /usr/local/bin/mote-rescue-repo \
    /etc/polkit-1/rules.d/50-mote-installer.rules \
    /usr/share/polkit-1/actions/org.motelinux.installer.policy \
    /etc/systemd/system/getty@tty1.service.d/autologin.conf \
    /etc/systemd/system/serial-getty@ttyS0.service.d/autologin.conf \
    /usr/local/share/mote-live; do
    [ ! -e "$live_only" ] || fail "live-only path leaked into target: $live_only"
done
if grep -q 'mote-live-session' /etc/greetd/config.toml; then fail "live session still configured"; fi
if grep -q '^mote:' /etc/shadow; then
    mode=$(grep '^mote:' /etc/shadow | cut -d: -f2)
    [ -n "$mode" ] && [ "$mode" != "!" ] && [ "$mode" != "*" ] || fail "target user password is not set"
fi
grep -q '^%wheel ALL=(ALL:ALL) ALL' /etc/sudoers.d/10-wheel || fail "sudoers wheel rule missing"
[ -f /etc/machine-id ] || fail "/etc/machine-id missing"
grep -Eq '^[0-9a-f]{32}$' /etc/machine-id || fail "/etc/machine-id is not a fresh 32-char lowercase hex id"
for offline_leftover in /opt/mote/source /opt/mote/repo /usr/share/mote/offline-keyring.gpg; do
    [ ! -e "$offline_leftover" ] || fail "live-only offline source leaked into target: $offline_leftover"
done
pacman -Q fuzzel thunar mote-settings mote-screensaver mote-shell >/dev/null || fail "default desktop packages missing"
pacman -Q flatpak >/dev/null || fail "flatpak missing from default desktop"
pacman -Q yay git base-devel >/dev/null || fail "yay/AUR build prerequisites missing"
pacman -Q mote-motectl >/dev/null || fail "motectl package missing"
[ -x /usr/bin/motectl ] || fail "motectl binary missing"
grep -q '^Url=https://mirrors.cernet.edu.cn/flathub$' /etc/flatpak/remotes.d/flathub.flatpakrepo || fail "CERNET Flathub remote config missing"
pacman -Q ttf-nerd-fonts-symbols >/dev/null || fail "Nerd Font symbols missing for Ironbar icons"
pacman -Q swaylock swayidle brightnessctl power-profiles-daemon iwd impala pacman-contrib arch-audit fcitx5 fcitx5-chinese-addons fcitx5-gtk fcitx5-qt fcitx5-configtool >/dev/null || fail "selected desktop packages missing"
if pacman -Q mote-launcher >/dev/null 2>&1; then fail "optional mote-launcher leaked into default target"; fi
[ -x /usr/bin/mote-open-launcher ] || fail "single launcher entry missing"
grep -q 'command="mote-open-launcher"' /etc/xdg/labwc/rc.xml || fail "W-space does not use single launcher entry"
grep -q 'command="xdg-terminal-exec"' /etc/xdg/labwc/rc.xml || fail "W-Return does not use xdg-terminal-exec"
grep -Eq '^HOOKS=.*microcode' /etc/mkinitcpio.conf || fail "microcode hook missing from mkinitcpio.conf"
microcode_pkgs=$(pacman -Qq intel-ucode amd-ucode 2>/dev/null || true)
[ -n "$microcode_pkgs" ] || fail "no CPU microcode package installed"
early=$(lsinitcpio --early /boot/initramfs-linux.img 2>/dev/null || true)
case "$early" in
    *microcode*) echo "microcode embedded in initramfs-linux.img" ;;
    *) echo "WARN: no early microcode image for this (possibly virtual) CPU; hook and package are configured" ;;
esac
early=$(lsinitcpio --early /boot/initramfs-linux-fallback.img 2>/dev/null || true)
case "$early" in
    *microcode*) echo "microcode embedded in fallback initramfs" ;;
    *) echo "WARN: no early microcode image for fallback (possibly virtual CPU)" ;;
esac
echo "OK: installed-system boot, login and isolation checks"
