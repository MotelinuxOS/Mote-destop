#!/usr/bin/env bash
# Disposable-VM disk guard: create fresh blank qcow2 images and prove that
# rejected/pre-write tests did not modify the target disk image.
set -euo pipefail

usage() {
    cat <<EOF
Usage:
  $0 new --state-dir DIR [--disk-size SIZE]
  $0 baseline --state-dir DIR [--label NAME]
  $0 verify --state-dir DIR [--label NAME]
Commands:
  new       fail unless DIR has no disk.qcow2/OVMF vars; create a blank qcow2
  baseline  record SHA-256 + qemu-img info/map digests of disk.qcow2 (VM stopped)
  verify    assert disk.qcow2 matches the recorded baseline exactly
EOF
}

die() { echo "vm-disk-guard: error: $*" >&2; exit 1; }
hash_file() {
    if command -v sha256sum >/dev/null; then sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null; then shasum -a 256 "$1" | awk '{print $1}'
    else die "missing sha256sum/shasum"
    fi
}
hash_stdin() {
    if command -v sha256sum >/dev/null; then sha256sum | awk '{print $1}'
    elif command -v shasum >/dev/null; then shasum -a 256 | awk '{print $1}'
    else die "missing sha256sum/shasum"
    fi
}
vm_running() {
    local state=$1 pid
    [ -f "$state/qemu.pid" ] || return 1
    pid=$(cat "$state/qemu.pid" 2>/dev/null || true)
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    kill -0 "$pid" 2>/dev/null
}

[ $# -ge 1 ] || { usage >&2; exit 2; }
cmd=$1; shift
state=""; label=default; disk_size=32G
while [ $# -gt 0 ]; do
    case "$1" in
        --state-dir) state=${2:?}; shift 2 ;;
        --label) label=${2:?}; shift 2 ;;
        --disk-size) disk_size=${2:?}; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown option $1" ;;
    esac
done
[ -n "$state" ] || { usage >&2; exit 2; }
[[ "$label" =~ ^[A-Za-z0-9._-]+$ ]] || die "bad label"
command -v qemu-img >/dev/null || die "qemu-img is required"
disk="$state/disk.qcow2"
meta="$state/disk-baseline.$label.txt"

case "$cmd" in
    new)
        mkdir -p "$state"
        [ ! -e "$disk" ] || die "$disk already exists; use a new state-dir per test variant"
        [ ! -e "$state/ovmf_vars.fd" ] || die "$state/ovmf_vars.fd already exists; use a new state-dir per test variant"
        qemu-img create -f qcow2 "$disk" "$disk_size" >/dev/null
        echo "created blank disk: $disk ($disk_size, qcow2)"
        ;;
    baseline)
        [ -f "$disk" ] || die "missing $disk"
        vm_running "$state" && die "VM is running; stop it before taking a baseline"
        file_hash=$(hash_file "$disk")
        info_hash=$(qemu-img info --output=json "$disk" | hash_stdin)
        map_hash=$(qemu-img map --output=json "$disk" | hash_stdin)
        {
            echo "file_sha256=$file_hash"
            echo "info_sha256=$info_hash"
            echo "map_sha256=$map_hash"
        } > "$meta"
        echo "baseline recorded: $meta"
        ;;
    verify)
        [ -f "$disk" ] || die "missing $disk"
        [ -f "$meta" ] || die "missing baseline $meta; run baseline before the test"
        vm_running "$state" && die "VM is running; stop it before verifying zero-write"
        expected_file=$(sed -n 's/^file_sha256=//p' "$meta")
        expected_info=$(sed -n 's/^info_sha256=//p' "$meta")
        expected_map=$(sed -n 's/^map_sha256=//p' "$meta")
        actual_file=$(hash_file "$disk")
        actual_info=$(qemu-img info --output=json "$disk" | hash_stdin)
        actual_map=$(qemu-img map --output=json "$disk" | hash_stdin)
        ok=1
        [ "$actual_file" = "$expected_file" ] || { echo "vm-disk-guard: disk bytes changed" >&2; ok=0; }
        [ "$actual_info" = "$expected_info" ] || { echo "vm-disk-guard: qcow2 info changed" >&2; ok=0; }
        [ "$actual_map" = "$expected_map" ] || { echo "vm-disk-guard: allocation map changed" >&2; ok=0; }
        if [ "$ok" -ne 1 ]; then
            die "target disk was modified; compare with the baseline and treat this variant as FAIL"
        fi
        echo "OK: target disk unchanged since baseline ($label)"
        ;;
    *) usage >&2; exit 2 ;;
esac
