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
    pacman -Q mote-branding fastfetch >/dev/null
    test -x /usr/bin/mote-fetch
    HOME="$home" XDG_CONFIG_HOME="$home/.config" fastfetch --pipe false -s os > output
    grep -Fq "$(head -1 /usr/share/mote/fastfetch/logo.txt)" output || fail "default Mote logo missing"
)

command -v mote-installer >/dev/null || fail "mote-installer not installed"
command -v mote-installer-exec >/dev/null || fail "mote-installer-exec not installed"
id -u mote >/dev/null || fail "live unprivileged user mote is missing"

grep -q 'org.freedesktop.policykit.exec.path">/usr/bin/mote-installer-exec<' \
    /usr/share/polkit-1/actions/org.motelinux.installer.policy || fail "polkit action missing"
grep -q 'subject.user == "mote"' /etc/polkit-1/rules.d/50-mote-installer.rules || fail "polkit rule missing"
grep -q '^\[initial_session\]' /etc/greetd/config.toml || fail "live greetd initial session missing"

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
