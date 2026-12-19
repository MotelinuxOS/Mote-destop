#!/usr/bin/env python3
"""Read-only regression tests for ADR 0012 P0 C4 asset inventory."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[2]
tool = root / "scripts/asset-inventory.py"
report = root / "docs/evidence/asset-inventory-2026-12-19/inventory.json"

def fail(message):
    print(f"asset-inventory-test: FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)

if not tool.is_file():
    fail("asset-inventory.py missing")
with tempfile.TemporaryDirectory() as td:
    ws = Path(td) / "workspace"
    for repo, rel, content in [
        ("mote-desktop", "branding/icons/logo.svg", b"<svg>same</svg>"),
        ("mote-branding", "branding/icons/logo.svg", b"<svg>same</svg>"),
        ("mote-design", "assets/icons/only-design.svg", b"<svg>unique</svg>"),
        ("mote-branding", "branding/LICENSE", b"MIT"),
        ("mote-desktop", "branding/MOTE-LICENSE.txt", b"MIT"),
    ]:
        p = ws / repo / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content)
    before = sorted(p.relative_to(ws).as_posix() for p in ws.rglob("*") if p.is_file())
    out1 = subprocess.check_output([sys.executable, str(tool), "--workspace", str(ws)], text=True)
    out2 = subprocess.check_output([sys.executable, str(tool), "--workspace", str(ws)], text=True)
    if out1 != out2:
        fail("inventory is not deterministic")
    after = sorted(p.relative_to(ws).as_posix() for p in ws.rglob("*") if p.is_file())
    if before != after:
        fail("inventory wrote files into workspace")
    data = json.loads(out1)
    if data.get("schema") != 1:
        fail("schema is not 1")
    if data["totals"]["assets"] != 3:
        fail(f"expected 3 assets, got {data['totals']['assets']}")
    dup = [g for g in data["duplicates"] if g["repositories"] == ["mote-branding", "mote-desktop"]]
    if len(dup) != 1 or not dup[0]["cross_repo"] or not dup[0]["license_review_required"]:
        fail("cross-repo duplicate group not reported correctly")
    if data["repositories"]["mote-desktop"]["license_files"] != ["branding/MOTE-LICENSE.txt"]:
        fail("desktop license file discovery wrong")
    if data["repositories"]["mote-branding"]["license_files"] != ["branding/LICENSE"]:
        fail("branding license file discovery wrong")
    if data["repositories"]["mote-cursors"]["present"]:
        fail("missing sibling repo reported present")

if not report.is_file():
    fail("committed workspace inventory report missing")
saved = json.loads(report.read_text(encoding="utf-8"))
if saved.get("schema") != 1 or not saved.get("entries"):
    fail("saved asset inventory is empty or invalid")
if saved["totals"]["duplicate_groups"] < 1:
    fail("saved asset inventory has no duplicate findings")
print(f"OK: asset inventory checks (saved: {saved['totals']['assets']} assets, {saved['totals']['duplicate_groups']} duplicate groups, {saved['totals']['cross_repo_duplicate_groups']} cross-repo)")
