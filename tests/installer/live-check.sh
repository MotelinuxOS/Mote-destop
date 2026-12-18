#!/usr/bin/env bash
# Run inside the Mote live environment (rescue root console) to verify read-only probing
# and data protection. Set EXPECT_DEV=/dev/vda for a fresh blank test disk.
set -euo pipefail
fail() { echo "live-check: FAIL: $*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || fail "run as root in the live rescue console"
# Exercise plain fastfetch without the tester's personal overrides.
(
    home=$(mktemp -d)
    trap 'rm -rf "$home"' EXIT
    cd "$home"
    pacman -Q mote-branding mote-plymouth plymouth swaybg mote-screensaver fastfetch >/dev/null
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

command -v mote-installer >/dev/null || fail "mote-installer not installed"
command -v mote-installer-exec >/dev/null || fail "mote-installer-exec not installed"
[ -x /usr/bin/mote-system-config ] || fail "mote-system-config missing (rescue repo repair unavailable)"
mote-system-config --help 2>&1 | grep -q 'repo repair' || fail "mote-system-config lacks repo repair mode"
[ -x /usr/local/bin/mote-rescue-repo ] || fail "mote-rescue-repo missing"
if /usr/local/bin/mote-rescue-repo / >/tmp/mote-rescue-root.out 2>&1; then
    fail "mote-rescue-repo accepted the Live root / as repair target"
fi
id -u mote >/dev/null || fail "live unprivileged user mote is missing"

grep -q 'org.freedesktop.policykit.exec.path">/usr/bin/mote-installer-exec<' \
    /usr/share/polkit-1/actions/org.motelinux.installer.policy || fail "polkit action missing"
grep -q 'subject.user == "mote"' /etc/polkit-1/rules.d/50-mote-installer.rules || fail "polkit rule missing"
grep -q '^\[initial_session\]' /etc/greetd/config.toml || fail "live greetd initial session missing"
[ -f /usr/share/plymouth/themes/mote/mote.plymouth ] || fail "Mote Plymouth theme missing"
[ -f /usr/share/plymouth/themes/mote/mote.script ] || fail "Mote Plymouth script missing"
grep -Eq '^Theme=mote' /etc/plymouth/plymouthd.conf || fail "Plymouth default theme is not Mote"
grep -q 'plymouth' /etc/mkinitcpio.conf.d/archiso.conf || fail "live mkinitcpio.conf.d lacks plymouth hook"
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
[ -f /usr/share/mote/config/fuzzel/fuzzel.ini ] || fail "Mote fuzzel template missing"
[ -f /usr/share/mote/config/foot/foot.ini ] || fail "Mote foot template missing"
[ -f /etc/xdg/labwc/rc.xml ] || fail "Mote Labwc defaults missing"
for dup in /etc/skel/.config/fuzzel/fuzzel.ini /etc/skel/.config/foot/foot.ini \
    /etc/skel/.config/labwc/rc.xml /etc/skel/.config/labwc/menu.xml \
    /etc/skel/.config/ironbar/config.json /etc/skel/.config/ironbar/style.css \
    /etc/skel/.config/fcitx5/profile; do
    [ ! -e "$dup" ] || fail "duplicate Mote default leaked to /etc/skel: $dup"
done
[ -f /usr/share/themes/Mote/labwc/themerc ] || fail "Mote Labwc theme missing"

echo "== offline source artifact =="
for f in /opt/mote/source/manifest.json /opt/mote/source/manifest.json.sig /opt/mote/source/root.squashfs /usr/share/mote/offline-keyring.gpg; do
    [ -f "$f" ] || fail "offline source file missing: $f"
done
command -v gpgv >/dev/null || fail "gpgv missing in live environment"
pacman -Q ttf-nerd-fonts-symbols >/dev/null || fail "Nerd Font symbols missing for Ironbar icons"
gpgv --keyring /usr/share/mote/offline-keyring.gpg /opt/mote/source/manifest.json.sig /opt/mote/source/manifest.json >/dev/null     || fail "offline manifest signature verification failed"
python3 - <<'PYSRC'
import hashlib, json, os, sys
m = json.load(open("/opt/mote/source/manifest.json", encoding="utf-8"))
assert m.get("format_version") == 1, m.get("format_version")
assert m.get("arch") == "x86_64", m.get("arch")
assert m.get("image") == "root.squashfs", m.get("image")
h = hashlib.sha256()
with open("/opt/mote/source/root.squashfs", "rb") as f:
    for chunk in iter(lambda: f.read(1024 * 1024), b""):
        h.update(chunk)
assert h.hexdigest() == m["image_sha256"], "offline image digest mismatch"
assert os.path.getsize("/opt/mote/source/root.squashfs") == m["image_size"]
names = {p["name"] for p in m.get("packages", [])}
for required in ("mote-desktop", "mote-session", "mote-shell", "mote-settings", "mote-screensaver", "mote-branding", "mote-plymouth", "plymouth", "swaybg", "foot", "thunar"):
    assert required in names, f"offline manifest missing package {required}"
if os.path.exists("/opt/mote/source/DEV_UNSIGNED"):
    print("WARN: development-only embedded offline signing key")
print("offline source:", m["version"], "expanded:", m["expanded_size"], "files:", m["file_count"])
PYSRC

echo "== read-only probe as unprivileged live user =="
probe=$(runuser -u mote -- /usr/bin/mote-installer --probe)
printf '%s\n' "$probe" > /tmp/mote-probe.json
PROBE_JSON="$probe" EXPECT_DEV="${EXPECT_DEV:-}" python3 - <<'PY'
import json, os, sys
r = json.loads(os.environ["PROBE_JSON"])
if r.get("error"):
    sys.exit("probe error: " + r["error"])
if not r.get("uefi"):
    sys.exit("not booted in UEFI mode")
if r.get("arch") != "x86_64":
    sys.exit("unexpected arch: " + str(r.get("arch")))
disks = r.get("disks", [])
if not disks:
    sys.exit("no disks probed")
live = r.get("live_medium")
for d in disks:
    if d["eligible"]:
        assert not d["boot_medium"], d["identity"]["path"]
        assert d["partitions"] == [], d["identity"]["path"]
        assert d["mountpoints"] == [], d["identity"]["path"]
        assert d["filesystem"] is None and d["partition_table"] is None, d["identity"]["path"]
        assert not d["read_only"] and not d["unverified"] and not d["swap"], d["identity"]["path"]
    if d["boot_medium"]:
        assert not d["eligible"], "live medium must not be selectable"
if live:
    print("live medium excluded:", live)
print("probed disks:", len(disks), "eligible:", [d["identity"]["path"] for d in disks if d["eligible"]])
expect = os.environ.get("EXPECT_DEV", "").strip()
if expect:
    match = [d for d in disks if d["identity"]["path"] == expect]
    if not match or not match[0]["eligible"]:
        sys.exit(f"expected blank eligible disk {expect}, got {match}")
PY

echo "== executor CLI modes =="
/usr/bin/mote-installer-exec --help >/dev/null || fail "executor help failed"
if runuser -u mote -- /usr/bin/mote-installer-exec --check-plan /nonexistent >/tmp/mote-check.out 2>/tmp/mote-check.err; then
    fail "check-plan on missing file unexpectedly succeeded"
fi
grep -q '"ok":false' /tmp/mote-check.out || fail "check-plan did not report a reason"
# Non-root invocation must refuse before reading credentials or touching disks.
if runuser -u mote -- /usr/bin/mote-installer-exec --plan /nonexistent </dev/null >/tmp/mote-nonroot.out 2>&1; then
    fail "non-root executor invocation unexpectedly succeeded"
fi
grep -q '"event":"failed"' /tmp/mote-nonroot.out || fail "non-root refusal did not emit a failure event"
grep -q '"writable":false' /tmp/mote-nonroot.out || fail "non-root refusal must not claim writable"
if grep -R -- '--password' /usr/bin/mote-installer* /etc/polkit-1 /usr/share/polkit-1 >/dev/null 2>&1; then
    fail "password appeared on command-line paths"
fi

echo "OK: live probe, protection and executor refusal checks"
