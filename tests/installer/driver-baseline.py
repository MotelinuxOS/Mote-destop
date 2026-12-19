"""Offline failure injection for the ISO driver inventory gate."""
import runpy
from pathlib import Path

root = Path(__file__).resolve().parents[2]
gate = runpy.run_path(str(root / "scripts/check-driver-baseline.py"))
check = gate["check"]
live = [f"{name} 1" for name in sorted(gate["LIVE"])]
target = {name: "1" for name in gate["TARGET"]}


def manifest(packages):
    return {"packages": [{"name": k, "version": v} for k, v in packages.items()],
            "local_packages": [{"name": "linux-firmware", "version": "1"}]}


def reject(lines, data, reason):
    try:
        check(lines, data)
    except ValueError as error:
        if reason in str(error):
            return
        raise
    raise AssertionError(f"accepted {reason}")


assert check(live, manifest(target)) == {}
assert check(live, manifest(dict(target, mesa="2"))) == {"mesa": ["1", "2"]}
reject(live, manifest(dict(target, linux="2")), "linux version mismatch")
reject(live + live[:1], manifest(target), "duplicate")
reject(live, {"packages": manifest(target)["packages"] * 2}, "duplicate")
for name in gate["LIVE"]:
    reject([row for row in live if row.split()[0] != name], manifest(target), "Live missing")
for name in target:
    reject(live, manifest({k: v for k, v in target.items() if k != name}), "target missing")
print("OK: driver baseline inventory and negative cases")
