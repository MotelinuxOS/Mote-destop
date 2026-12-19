#!/usr/bin/env python3
"""Read-only regression checks for ADR 0012 P0 C1 branding recipe comparison."""
import json
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
saved_path = root / "docs/evidence/branding-recipes-2026-12-19/comparison.json"
if not saved_path.is_file():
    print("branding-recipe-test: FAIL: comparison evidence missing", file=sys.stderr)
    raise SystemExit(1)
saved = json.loads(saved_path.read_text(encoding="utf-8"))
if saved.get("schema") != 1:
    print("branding-recipe-test: FAIL: schema mismatch", file=sys.stderr)
    raise SystemExit(1)
owner = saved.get("release_recommendation", {}).get("unique_release_owner", "")
if "mote-desktop/packages/mote-branding/PKGBUILD" not in owner:
    print("branding-recipe-test: FAIL: canonical desktop owner missing", file=sys.stderr)
    raise SystemExit(1)
diffs = saved.get("metadata_differences", {})
for key in ("depends", "generated_paths", "optdepends", "source"):
    if key not in diffs or not diffs[key].get("desktop_only"):
        print(f"branding-recipe-test: FAIL: expected desktop-only difference for {key}", file=sys.stderr)
        raise SystemExit(1)
tree = saved.get("source_trees", {})
if tree.get("same_count", 0) < 1 or not tree.get("sibling_only"):
    print("branding-recipe-test: FAIL: source tree comparison incomplete", file=sys.stderr)
    raise SystemExit(1)
sibling = root.parent / "mote-branding/packages/mote-branding/PKGBUILD"
if sibling.is_file():
    fresh = json.loads(subprocess.check_output(
        [sys.executable, str(root / "scripts/branding-recipe-audit.py")], text=True
    ))
    if fresh != saved:
        print("branding-recipe-test: FAIL: committed comparison differs from workspace fixture", file=sys.stderr)
        raise SystemExit(1)
print("OK: branding recipe comparison checks (canonical Desktop recipe recorded)")
