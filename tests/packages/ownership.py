#!/usr/bin/env python3
"""Read-only P0 package ownership audit (ADR 0012, repository-migration P0)."""
import json
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
registry_path = root / "packages/ownership.json"
errors = []
warnings = []

def err(msg):
    errors.append(msg)

def parse_pkgbuild(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    def array(name):
        m = re.search(r"^\s*" + re.escape(name) + r"=\((.*?)\)", text, re.S | re.M)
        if m:
            out = []
            for tok in m.group(1).split():
                tok = tok.strip().strip("'\"")
                if tok and not tok.startswith("#"):
                    out.append(tok)
            return out
        m = re.search(r"^\s*" + re.escape(name) + r"=([^\n]+)", text, re.M)
        if not m:
            return []
        return [x.strip().strip("'\"") for x in m.group(1).split() if x.strip()]
    m = re.search(r"^\s*pkgname=([^\n]+)", text, re.M)
    name = m.group(1).strip().strip("'\"") if m else ""
    return name, array("depends"), array("license")

try:
    doc = json.loads(registry_path.read_text(encoding="utf-8"))
except Exception as exc:
    print(f"package-ownership: cannot read {registry_path}: {exc}", file=sys.stderr)
    sys.exit(2)

if doc.get("schema") != 1:
    err("schema must be 1")
entries = doc.get("entries")
if not isinstance(entries, list) or not entries:
    print("package-ownership: registry has no entries", file=sys.stderr)
    sys.exit(1)

required = [
    "name", "repository", "pkgbuild", "source_inputs", "release_owner",
    "product_scope", "runtime_depends", "generated_files", "license",
    "tests", "rollback_candidate", "upgrade_action",
]
seen_names = {}
seen_recipes = {}
by_name = {}
for i, entry in enumerate(entries):
    label = entry.get("name", f"entry[{i}]")
    if not isinstance(entry, dict):
        err(f"{label}: entry must be an object")
        continue
    for field in required:
        if field not in entry:
            err(f"{label}: missing required field {field}")
    for field in ("name", "repository", "pkgbuild", "release_owner", "product_scope", "rollback_candidate", "upgrade_action"):
        if not isinstance(entry.get(field), str) or not entry.get(field, "").strip():
            err(f"{label}: {field} must be a non-empty string")
    for field in ("source_inputs", "runtime_depends", "generated_files", "license", "tests"):
        val = entry.get(field)
        if not isinstance(val, list) or not val or not all(isinstance(x, str) and x.strip() for x in val):
            err(f"{label}: {field} must be a non-empty list of strings")
    name = entry.get("name")
    if isinstance(name, str):
        if name in seen_names:
            err(f"duplicate package entry: {name}")
        seen_names[name] = entry
        by_name[name] = entry
    pkgbuild = entry.get("pkgbuild")
    if isinstance(pkgbuild, str):
        resolved = (root / pkgbuild).resolve()
        if str(resolved) in seen_recipes:
            err(f"duplicate recipe owner for {pkgbuild}: {seen_recipes[str(resolved)]} and {name}")
        seen_recipes[str(resolved)] = name
    # local source paths must exist
    if entry.get("repository") == "mote-desktop":
        for item in entry.get("source_inputs", []):
            if not (root / item).exists():
                if item.startswith("../"):
                    warnings.append(f"{label}: cross-repo source input not checked out: {item}")
                else:
                    err(f"{label}: source input does not exist: {item}")
        for path in entry.get("generated_files", []):
            if not path.startswith("/"):
                err(f"{label}: generated file path must be absolute: {path}")

# Every local package recipe must be registered exactly once; registry metadata must match PKGBUILD.
local_pkgs = sorted(p.parent.name for p in (root / "packages").glob("*/PKGBUILD"))
registered_local = sorted(n for n, e in by_name.items() if e.get("repository") == "mote-desktop")
if local_pkgs != registered_local:
    missing = sorted(set(local_pkgs) - set(registered_local))
    extra = sorted(set(registered_local) - set(local_pkgs))
    if missing:
        err(f"unregistered local packages: {', '.join(missing)}")
    if extra:
        err(f"registered local packages with no PKGBUILD: {', '.join(extra)}")

for name in registered_local:
    entry = by_name[name]
    pkgbuild = root / entry["pkgbuild"]
    pkgname, depends, licenses = parse_pkgbuild(pkgbuild)
    if pkgname != name:
        err(f"{name}: PKGBUILD pkgname is {pkgname!r}")
    if sorted(entry.get("runtime_depends", [])) != sorted(depends):
        err(f"{name}: runtime_depends differs from PKGBUILD depends")
    if sorted(entry.get("license", [])) != sorted(licenses):
        err(f"{name}: license differs from PKGBUILD license")

# External recipes: verify when the sibling workspace is present; otherwise note NOT_CHECKED.
for entry in entries:
    if entry.get("repository") == "mote-desktop":
        continue
    recipe = root / entry["pkgbuild"]
    if not recipe.exists():
        warnings.append(f"{entry['name']}: sibling recipe not present at {entry['pkgbuild']} (NOT_CHECKED)")
        continue
    pkgname, depends, licenses = parse_pkgbuild(recipe)
    if pkgname != entry["name"]:
        err(f"{entry['name']}: external PKGBUILD pkgname is {pkgname!r}")
    if sorted(entry.get("runtime_depends", [])) != sorted(depends):
        err(f"{entry['name']}: external runtime_depends differs from PKGBUILD depends")
    if sorted(entry.get("license", [])) != sorted(licenses):
        err(f"{entry['name']}: external license differs from PKGBUILD license")
    for item in entry.get("source_inputs", []):
        if not (root / item).exists():
            warnings.append(f"{entry['name']}: external source input not present: {item}")

# Duplicate recipes in sibling repos under the same workspace must be explicitly recorded.
conflicts = doc.get("conflicts", [])
if not isinstance(conflicts, list):
    err("conflicts must be a list")
    conflicts = []
recorded_duplicates = set()
for c in conflicts:
    if not isinstance(c, dict) or not c.get("id") or not c.get("resolution"):
        err("conflict entries need id and resolution")
        continue
    dup = c.get("duplicate_path")
    if dup:
        recorded_duplicates.add(str((root / dup).resolve()))

parent = root.parent
if parent.is_dir():
    sibling_recipes = []
    for recipe in sorted(parent.glob("*/packages/*/PKGBUILD")):
        try:
            if recipe.resolve().is_relative_to(root):
                continue
        except ValueError:
            pass
        if recipe.parent.parent.parent.name == root.name:
            continue
        pkgname, _, _ = parse_pkgbuild(recipe)
        if pkgname:
            sibling_recipes.append((pkgname, recipe.resolve()))
    for pkgname, recipe in sibling_recipes:
        owner = by_name.get(pkgname)
        if not owner:
            continue
        owner_path = (root / owner["pkgbuild"]).resolve()
        if recipe == owner_path:
            continue
        if str(recipe) not in recorded_duplicates:
            err(f"unrecorded duplicate recipe for {pkgname}: {recipe} (owner: {owner_path})")

for w in warnings:
    print(f"NOTE: {w}", file=sys.stderr)
if errors:
    for e in errors:
        print(f"FAIL: {e}", file=sys.stderr)
    sys.exit(1)
open_conflicts = sum(1 for c in conflicts if isinstance(c, dict) and c.get("status") in ("open", "open-gap"))
print(f"OK: package ownership registry ({len(registered_local)} local, {len(entries) - len(registered_local)} external; recorded conflicts: {len(conflicts)}, open: {open_conflicts})")
