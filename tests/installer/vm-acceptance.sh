#!/usr/bin/env bash
# Disposable QEMU acceptance harness for the Mote installer ISO and installed disk.
# It only supports booting the ISO / its qcow2 disk and capturing VNC framebuffers;
# it never touches host block devices.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
qemu_test="$root/scripts/qemu-test.sh"
mode=live
iso=""
state=""
vnc=5911
keep=0
mem=2048
disk_size=32G
no_network=0
fresh_ovmf=0
interactive=0

usage() {
    cat <<EOF
Usage: $0 --state-dir DIR [--iso FILE] [--mode live|installed|all]
          [--vnc-port PORT] [--memory MB] [--disk-size SIZE] [--keep]
          [--no-network] [--fresh-ovmf] [--interactive]
Modes:
  live       boot the ISO to the live installer and capture a framebuffer
  installed  boot an already-installed disk in the same state-dir
  all        live capture, stop, then boot the installed disk
Options: --no-network omits the NIC; --fresh-ovmf starts with fresh OVMF vars;
         --interactive with live pauses after capture until Enter (for manual pre-write tests).
Evidence (serial.log, *.ppm, summary.txt) stays in --state-dir.
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --state-dir) state=${2:?}; shift 2 ;;
        --iso) iso=${2:?}; shift 2 ;;
        --mode) mode=${2:?}; shift 2 ;;
        --vnc-port) vnc=${2:?}; shift 2 ;;
        --memory) mem=${2:?}; shift 2 ;;
        --disk-size) disk_size=${2:?}; shift 2 ;;
        --keep) keep=1; shift ;;
        --no-network) no_network=1; shift ;;
        --fresh-ovmf) fresh_ovmf=1; shift ;;
        --interactive) interactive=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "vm-acceptance: unknown option $1" >&2; exit 2 ;;
    esac
done
[ -n "$state" ] || { usage >&2; exit 2; }
case "$mode" in live|installed|all) ;; *) echo "vm-acceptance: bad --mode $mode" >&2; exit 2 ;; esac
mkdir -p "$state"
state=$(cd "$state" && pwd)
[ -x "$qemu_test" ] || { echo "vm-acceptance: missing $qemu_test" >&2; exit 1; }
command -v python3 >/dev/null || { echo "vm-acceptance: python3 required" >&2; exit 1; }
if [ "$mode" != "installed" ]; then
    [ -n "$iso" ] && [ -f "$iso" ] || { echo "vm-acceptance: --iso FILE required for mode $mode" >&2; exit 2; }
fi
serial="$state/serial.log"
summary="$state/summary.txt"

stop_vm() {
    "$qemu_test" stop --state-dir "$state" >/dev/null 2>&1 || true
}
trap stop_vm EXIT INT TERM

wait_log() {
    local pattern=$1 timeout=${2:-180} waited=0
    while [ "$waited" -lt "$timeout" ]; do
        if [ -f "$serial" ] && grep -Eq "$pattern" "$serial"; then
            return 0
        fi
        sleep 2
        waited=$((waited + 2))
    done
    echo "vm-acceptance: timeout waiting for /$pattern/ in $serial" >&2
    tail -n 60 "$serial" >&2 || true
    return 1
}

wait_file() {
    local file=$1 waited=0
    while [ "$waited" -lt 20 ]; do
        [ -f "$file" ] && [ -s "$file" ] && return 0
        sleep 0.5
        waited=$((waited + 1))
    done
    return 1
}

check_graphics() {
    local ppm=$1 label=$2
    python3 - "$ppm" "$label" <<'PY'
import sys
ppm, label = sys.argv[1], sys.argv[2]
with open(ppm, "rb") as f:
    data = f.read()
# Parse enough of a binary PPM to sample pixels.
pos = 0
def token():
    global pos
    while pos < len(data):
        c = data[pos:pos+1]
        if c.isspace():
            pos += 1
        elif c == b'#':
            while pos < len(data) and data[pos:pos+1] != b'\n':
                pos += 1
        else:
            break
    start = pos
    while pos < len(data) and not data[pos:pos+1].isspace():
        pos += 1
    return data[start:pos]
magic = token()
if magic != b'P6':
    sys.exit(f"{label}: not a binary PPM (magic={magic!r})")
w, h = int(token()), int(token())
maxval = int(token())
pos += 1
if maxval != 255:
    sys.exit(f"{label}: unexpected maxval {maxval}")
pixels = w * h
body = data[pos:pos + pixels * 3]
if len(body) < pixels * 3:
    sys.exit(f"{label}: truncated PPM ({len(body)} < {pixels*3})")
colors = set()
step = max(1, pixels // 12000)
for i in range(0, pixels, step):
    colors.add(body[i*3:i*3+3])
if len(colors) < 8:
    sys.exit(f"{label}: frame looks blank or solid ({len(colors)} sampled colors, {w}x{h})")
print(f"{label}: graphical frame {w}x{h}, sampled colors={len(colors)}")
PY
}

capture() {
    local out=$1 label=$2
    rm -f "$out"
    "$qemu_test" capture --state-dir "$state" "$out" >/dev/null
    wait_file "$out" || { echo "vm-acceptance: no framebuffer at $out" >&2; exit 1; }
    check_graphics "$out" "$label"
}

: > "$summary"
if [ -n "$iso" ]; then
    if command -v sha256sum >/dev/null; then
        echo "iso_sha256=$(sha256sum "$iso" | awk '{print $1}')" >> "$summary"
    elif command -v shasum >/dev/null; then
        echo "iso_sha256=$(shasum -a 256 "$iso" | awk '{print $1}')" >> "$summary"
    fi
fi
echo "mode=$mode" >> "$summary"

if [ "$mode" = "live" ] || [ "$mode" = "all" ]; then
    : > "$serial"
    live_args=(start --state-dir "$state" --iso "$iso" --boot iso
        --vnc-port "$vnc" --memory "$mem" --disk-size "$disk_size")
    [ "$no_network" -eq 1 ] && live_args+=(--no-network)
    [ "$fresh_ovmf" -eq 1 ] && live_args+=(--fresh-ovmf)
    "$qemu_test" "${live_args[@]}"
    echo "waiting for live graphical session (serial=$serial, vnc=127.0.0.1:$vnc)..."
    wait_log 'Started.*(greetd\.service|Greeter daemon)' 240
    wait_log 'Reached target.*(graphical\.target|Graphical Interface)' 240 || true
    sleep 4
    capture "$state/live.ppm" "live installer"
    echo "live_capture=live.ppm" >> "$summary"
    if [ "$mode" = "all" ]; then
        echo
        echo "Live image captured. Perform the GUI install through VNC 127.0.0.1:$vnc,"
        echo "then press Enter here after the installer reports completion (before rebooting)."
        read -r _
    elif [ "$interactive" -eq 1 ]; then
        echo
        echo "Live VM is ready on VNC 127.0.0.1:$vnc. Perform the pre-write/rejection action,"
        echo "then press Enter here to stop the VM and verify the disk image stayed unchanged."
        read -r _
    fi
    stop_vm
fi

if [ "$mode" = "installed" ] || [ "$mode" = "all" ]; then
    if [ ! -f "$state/disk.qcow2" ]; then
        echo "vm-acceptance: $state/disk.qcow2 missing; install first or use --mode all" >&2
        exit 1
    fi
    : > "$serial"
    installed_args=(start --state-dir "$state" --boot disk
        --vnc-port "$vnc" --memory "$mem" --disk-size "$disk_size")
    [ "$no_network" -eq 1 ] && installed_args+=(--no-network)
    [ "$fresh_ovmf" -eq 1 ] && installed_args+=(--fresh-ovmf)
    "$qemu_test" "${installed_args[@]}"
    echo "waiting for installed graphical login (serial=$serial, vnc=127.0.0.1:$vnc)..."
    wait_log 'Started.*(greetd\.service|Greeter daemon)' 180
    wait_log 'Reached target.*(graphical\.target|Graphical Interface)' 240 || true
    sleep 4
    capture "$state/boot.ppm" "installed login"
    if grep -Eq 'mote-live-session|mote-live-startup|mote-installer' "$serial"; then
        echo "vm-acceptance: live-only session/installer appeared in installed boot log" >&2
        exit 1
    fi
    echo "boot_capture=boot.ppm" >> "$summary"
    stop_vm
fi

if [ "$keep" -eq 0 ]; then
    rm -f "$state/qemu.pid" "$state/qmp.sock" "$state/vnc.info"
fi
echo "vm-acceptance: evidence in $state"
cat "$summary"
echo "Note: GUI installation itself is interactive via VNC; use live-check.sh and installed-system-check.sh in the VM to verify probe protection and post-install isolation."
