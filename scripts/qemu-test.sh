#!/usr/bin/env bash
# Disposable QEMU VM launcher for Mote ISO/install smoke tests.
# Safety: only operates on a qcow2 disk inside --state-dir; never accepts host block devices.
# UEFI (OVMF) only; VNC binds to 127.0.0.1 only.
set -euo pipefail

QEMU=${QEMU:-qemu-system-x86_64}
QEMU_IMG=${QEMU_IMG:-qemu-img}

die() { echo "qemu-test: error: $*" >&2; exit 1; }
usage() {
    cat <<EOF
Usage:
  $0 start --state-dir DIR [--iso FILE] [--vnc-port PORT] [--boot iso|disk]
           [--memory MB] [--cpus N] [--disk-size SIZE]
           [--no-network] [--fresh-ovmf] [--serial-socket]
  $0 status --state-dir DIR
  $0 capture --state-dir DIR FILE.ppm
  $0 stop --state-dir DIR
  $0 clean --state-dir DIR [--all]

Environment: QEMU (default qemu-system-x86_64), QEMU_IMG, OVMF_CODE, QEMU_ACCEL.
All runtime state (disk.qcow2, qemu.pid, serial.log, qmp.sock, vnc.info) stays in state-dir.
EOF
}

[ $# -ge 1 ] || { usage >&2; exit 2; }
cmd=$1; shift
STATE=""; ISO=""; VNC_PORT=5911; BOOT=iso; MEM=2048; CPUS=2; DISK_SIZE="20G"; CLEAN_ALL=0; SERIAL_SOCKET=0; NO_NETWORK=0; FRESH_OVMF=0; POS=""
while [ $# -gt 0 ]; do
    case "$1" in
        --state-dir) STATE=${2:?}; shift 2 ;;
        --iso) ISO=${2:?}; shift 2 ;;
        --vnc-port) VNC_PORT=${2:?}; shift 2 ;;
        --boot) BOOT=${2:?}; shift 2 ;;
        --memory) MEM=${2:?}; shift 2 ;;
        --cpus) CPUS=${2:?}; shift 2 ;;
        --disk-size) DISK_SIZE=${2:?}; shift 2 ;;
        --all) CLEAN_ALL=1; shift ;;
        --serial-socket) SERIAL_SOCKET=1; shift ;;
        --no-network) NO_NETWORK=1; shift ;;
        --fresh-ovmf) FRESH_OVMF=1; shift ;;
        -h|--help) usage; exit 0 ;;
        -*) die "unknown option $1" ;;
        *) [ -z "$POS" ] || die "unexpected argument: $1"; POS=$1; shift ;;
    esac
done
[ -n "$STATE" ] || die "--state-dir is required"
# Unix socket paths are limited to ~104 bytes; keep QMP in a short deterministic dir.
RUNDIR="/tmp/mote-qemu-$(printf '%s' "$STATE" | cksum | awk '{print $1}')"
QMP="$RUNDIR/qmp.sock"
PIDFILE="$STATE/qemu.pid"
DISK="$STATE/disk.qcow2"

find_ovmf() {
    if [ -n "${OVMF_CODE:-}" ]; then echo "$OVMF_CODE"; return; fi
    for f in \
        /opt/homebrew/share/qemu/edk2-x86_64-code.fd \
        /usr/share/edk2/x64/OVMF_CODE.4m.fd \
        /usr/share/edk2/x64/OVMF_CODE.fd \
        /usr/share/ovmf/x64/OVMF_CODE.fd \
        /usr/share/OVMF/OVMF_CODE.fd; do
        [ -r "$f" ] && { echo "$f"; return; }
    done
    return 1
}

find_ovmf_vars() {
    if [ -n "${OVMF_VARS:-}" ]; then echo "$OVMF_VARS"; return; fi
    for f in \
        /opt/homebrew/share/qemu/edk2-x86_64-vars.fd \
        /opt/homebrew/share/qemu/edk2-i386-vars.fd \
        /usr/share/edk2/x64/OVMF_VARS.4m.fd \
        /usr/share/edk2/x64/OVMF_VARS.fd \
        /usr/share/ovmf/x64/OVMF_VARS.fd \
        /usr/share/OVMF/OVMF_VARS.fd; do
        [ -r "$f" ] && { echo "$f"; return; }
    done
    return 1
}

qmp_cmd() {
    python3 - "$QMP" "$1" <<'PY'
import json, socket, sys, time
sock_path, cmd = sys.argv[1], sys.argv[2]
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(5)
s.connect(sock_path)
buf = b""
def recv_lines(want=1, timeout=10):
    global buf
    end = time.time() + timeout
    lines = []
    while time.time() < end:
        while b"\n" in buf:
            line, buf = buf.split(b"\n", 1)
            if line.strip():
                lines.append(line.decode(errors="replace"))
                if len(lines) >= want:
                    return lines
        try:
            d = s.recv(65536)
            if not d:
                break
            buf += d
        except socket.timeout:
            break
    return lines

recv_lines(1, 5)  # QMP greeting
s.sendall(json.dumps({"execute": "qmp_capabilities"}).encode() + b"\n")
recv_lines(1, 5)
obj = json.loads(cmd) if cmd.lstrip().startswith("{") else {"execute": cmd}
s.sendall(json.dumps(obj).encode() + b"\n")
out = recv_lines(1, 10)
print("\n".join(out))
PY
}

case "$cmd" in
    start)
        command -v "$QEMU" >/dev/null || die "missing $QEMU"
        mkdir -p "$STATE" "$RUNDIR"
        [ -f "$DISK" ] || "$QEMU_IMG" create -f qcow2 "$DISK" "$DISK_SIZE" >/dev/null
        fw=$(find_ovmf) || die "OVMF not found; set OVMF_CODE to an x86_64 OVMF code image"
        vars_tpl=$(find_ovmf_vars) || die "OVMF vars template not found; set OVMF_VARS"
        vars="$STATE/ovmf_vars.fd"
        [ "$FRESH_OVMF" -eq 1 ] && rm -f "$vars"
        [ -f "$vars" ] || cp "$vars_tpl" "$vars"

        accel_args=()
        if [ -n "${QEMU_ACCEL:-}" ]; then
            accel_args=(-accel "$QEMU_ACCEL")
        elif [ -e /dev/kvm ]; then
            accel_args=(-accel kvm)
        elif [ "$(uname -s)" = "Darwin" ] && [ "$(uname -m)" = "x86_64" ]; then
            accel_args=(-accel hvf)
        else
            accel_args=(-accel tcg,thread=multi)
        fi

        [ "$VNC_PORT" -ge 5900 ] && [ "$VNC_PORT" -le 5999 ] || die "--vnc-port must be 5900..5999"
        display=$((VNC_PORT - 5900))

        args=(
            -machine q35 -m "$MEM" -smp "$CPUS"
            "${accel_args[@]}"
            -drive "if=pflash,format=raw,readonly=on,file=$fw"
            -drive "if=pflash,format=raw,file=$vars"
            -drive "file=$DISK,if=virtio,format=qcow2"
            -display none -vnc "127.0.0.1:$display"
            -qmp "unix:$QMP,server=on,wait=off"
            -pidfile "$PIDFILE"
            -daemonize
        )
        if [ "$NO_NETWORK" -eq 1 ]; then
            args+=(-nic none)
        else
            args+=(-netdev user,id=n0 -device virtio-net-pci,netdev=n0)
        fi
        if [ "$SERIAL_SOCKET" -eq 1 ]; then
            args+=(-serial "unix:$RUNDIR/serial.sock,server=on,wait=off")
            echo "$RUNDIR/serial.sock" > "$STATE/serial.sock.path"
        else
            args+=(-serial "file:$STATE/serial.log")
        fi
        if [ "$BOOT" = "iso" ]; then
            [ -n "$ISO" ] && [ -f "$ISO" ] || die "--iso FILE is required for --boot iso"
            args+=(-drive "file=$ISO,media=cdrom,readonly=on")
        elif [ "$BOOT" != "disk" ]; then
            die "--boot must be iso or disk"
        fi
        "$QEMU" "${args[@]}"
        echo "started pid=$(cat "$PIDFILE") serial=$STATE/serial.log vnc=127.0.0.1:$display state=$STATE"
        ;;
    status)
        [ -f "$PIDFILE" ] || die "no pidfile in $STATE"
        pid=$(cat "$PIDFILE")
        if kill -0 "$pid" 2>/dev/null; then echo "running pid=$pid state=$STATE"; else echo "not running (pid=$pid)"; exit 1; fi
        ;;
    capture)
        [ -n "$POS" ] || die "capture requires output file"
        out=$POS
        [ -S "$QMP" ] || die "QMP socket not found: $QMP"
        qmp_cmd "{\"execute\":\"screendump\",\"arguments\":{\"filename\":\"$out\"}}"
        ;;
    stop)
        if [ -S "$QMP" ]; then
            qmp_cmd '{"execute":"quit"}' >/dev/null 2>&1 || true
        fi
        if [ -f "$PIDFILE" ]; then
            pid=$(cat "$PIDFILE")
            for _ in 1 2 3 4 5; do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
            kill -0 "$pid" 2>/dev/null && kill "$pid" 2>/dev/null || true
        fi
        echo "stopped $STATE"
        ;;
    clean)
        if [ -f "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
            "$0" stop --state-dir "$STATE" >/dev/null || true
        fi
        rm -f "$PIDFILE" "$QMP" "$STATE/serial.log" "$STATE/serial.sock.path" "$STATE/vnc.info"
        rm -f "$RUNDIR/serial.sock" 2>/dev/null || true
        rmdir "$RUNDIR" 2>/dev/null || true
        if [ "$CLEAN_ALL" -eq 1 ]; then rm -f "$DISK"; fi
        echo "cleaned runtime state in $STATE (disk kept unless --all)"
        ;;
    *) usage >&2; exit 2 ;;
esac
