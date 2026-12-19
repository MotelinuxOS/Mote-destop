"""Build gate only: compare Live pkglist on stdin with a verified target manifest."""
import json
import sys

COMMON = frozenset("""
linux linux-firmware intel-ucode amd-ucode mkinitcpio e2fsprogs dosfstools
mesa iwd pipewire wireplumber
""".split())
TARGET = COMMON | {"vulkan-icd-loader", "vulkan-intel", "vulkan-radeon", "vulkan-swrast"}
LIVE = COMMON | {"mkinitcpio-archiso", "squashfs-tools"}


def index(rows, label):
    result = {}
    for name, version in rows:
        if not all(isinstance(x, str) and len(x.split()) == 1 and x == x.strip()
                   for x in (name, version)):
            raise ValueError(f"{label}: invalid package entry")
        if name in result:
            raise ValueError(f"{label}: duplicate package {name}")
        result[name] = version
    return result


def check(lines, manifest):
    live = index((line.split() for line in lines if line.strip()), "Live")
    target = index(((p["name"], p["version"]) for p in manifest["packages"]), "target")
    errors = []
    for label, required, packages in (("Live", LIVE, live), ("target", TARGET, target)):
        missing = sorted(required - packages.keys())
        if missing:
            errors.append(f"{label} missing: {', '.join(missing)}")
    if errors:
        raise ValueError("; ".join(errors))
    if live["linux"] != target["linux"]:
        raise ValueError(f"linux version mismatch: Live={live['linux']} target={target['linux']}")
    return {name: [live[name], target[name]] for name in sorted(COMMON)
            if live[name] != target[name]}


if __name__ == "__main__":
    try:
        with open(sys.argv[1], encoding="utf-8") as source:
            drift = check(sys.stdin, json.load(source))
    except (OSError, ValueError, TypeError, KeyError, IndexError) as error:
        sys.exit(f"driver-baseline: FAIL: {error}")
    if drift:
        print("driver-baseline: REVIEW [Live,target]:", json.dumps(drift), file=sys.stderr)
    print("driver-baseline: OK (package inventory only)")
