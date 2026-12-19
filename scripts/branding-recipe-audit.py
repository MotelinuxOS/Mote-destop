#!/usr/bin/env python3
"""Read-only comparison of the two mote-branding release recipes (ADR 0012 P0 C1)."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
from pathlib import Path

FIELDS = ("pkgname", "pkgver", "pkgrel", "pkgdesc", "depends", "optdepends", "backup", "license")
ARRAYS = {"depends", "optdepends", "backup", "license"}

def parse_pkgbuild(path: Path) -> dict:
    text = path.read_text(encoding="utf-8", errors="replace")
    out = {}
    for field in FIELDS:
        if field in ARRAYS:
            m = re.search(r"^\s*" + field + r"=\((.*?)\)", text, re.S | re.M)
            vals = []
            if m:
                body = m.group(1)
                quoted = re.findall(r"'([^']*)'|\"([^\"]*)\"", body)
                if quoted:
                    vals = [a or b for a, b in quoted if (a or b).strip()]
                else:
                    vals = [tok.strip() for tok in body.split() if tok.strip() and not tok.strip().startswith("#")]
            out[field] = vals
        else:
            m = re.search(r"^\s*" + field + r"=(.*)$", text, re.M)
            out[field] = m.group(1).strip().strip("'\"") if m else ""
    m = re.search(r"^\s*source=\((.*?)\)", text, re.S | re.M)
    sources = []
    if m:
        for tok in m.group(1).split():
            tok = tok.strip().strip("'\"")
            if tok and not tok.startswith("#") and not tok.startswith("'") and not set(tok) <= {"0", "a", "b", "c", "d", "e", "f"}:
                if len(tok) != 64:
                    sources.append(tok)
    out["source"] = sources
    generated = set()
    for match in re.finditer(r'\$pkgdir(/[^\s"\'\\]+)', text):
        path = match.group(1).replace("${pkgname}", "mote-branding")
        generated.add(path)
    # Package functions create a few paths through variables; record the stable
    # high-level prefixes explicitly for comparison in this audit.
    if "/usr/share/icons/Mote" in text:
        generated.add("/usr/share/icons/Mote/*")
    if "/etc/gtk-3.0" in text:
        generated.add("/etc/gtk-3.0/settings.ini")
    if "/etc/gtk-4.0" in text:
        generated.add("/etc/gtk-4.0/settings.ini")
    if "MoteDisplay-Regular.ttf" in text:
        generated.add("/usr/share/fonts/truetype/mote/MoteDisplay-Regular.ttf")
    out["generated_paths"] = sorted(generated)
    return out

def tree_hashes(root: Path) -> dict[str, str]:
    result = {}
    if not root.is_dir():
        return result
    for p in sorted(root.rglob("*")):
        if p.is_file() and ".git" not in p.parts and p.name != ".DS_Store":
            result[p.relative_to(root).as_posix()] = hashlib.sha256(p.read_bytes()).hexdigest()
    return result

def compare(workspace: Path) -> dict:
    desktop_pkg = workspace / "mote-desktop/packages/mote-branding/PKGBUILD"
    sibling_pkg = workspace / "mote-branding/packages/mote-branding/PKGBUILD"
    d_meta = parse_pkgbuild(desktop_pkg) if desktop_pkg.is_file() else {}
    s_meta = parse_pkgbuild(sibling_pkg) if sibling_pkg.is_file() else {}
    diffs = {}
    for field in FIELDS + ("source", "generated_paths"):
        dv, sv = d_meta.get(field, []), s_meta.get(field, [])
        if isinstance(dv, list) or isinstance(sv, list):
            dset, sset = set(dv or []), set(sv or [])
            if dset != sset:
                diffs[field] = {"desktop_only": sorted(dset - sset), "sibling_only": sorted(sset - dset)}
        elif dv != sv:
            diffs[field] = {"desktop": dv, "sibling": sv}
    d_tree = tree_hashes(workspace / "mote-desktop/branding")
    s_tree = tree_hashes(workspace / "mote-branding/branding")
    same = sorted(k for k in d_tree if s_tree.get(k) == d_tree[k])
    return {
        "schema": 1,
        "scope": "ADR 0012 P0 C1 read-only recipe/tree comparison",
        "recipes": {
            "desktop": "mote-desktop/packages/mote-branding/PKGBUILD",
            "sibling": "mote-branding/packages/mote-branding/PKGBUILD",
        },
        "metadata_differences": diffs,
        "release_recommendation": {
            "unique_release_owner": "mote-desktop/packages/mote-branding/PKGBUILD (current [mote] build path scripts/build-branding)",
            "reason": "Desktop recipe is the newer functional superset; sibling recipe omits font, Mote icon theme, GTK settings and cursor optdepends.",
            "required_action": "Do not publish sibling recipe. In P4, reconcile master/generator-only files and freeze or replace the sibling recipe after authorized handoff; preserve paths and licenses.",
        },
        "source_trees": {
            "desktop_count": len(d_tree),
            "sibling_count": len(s_tree),
            "same_count": len(same),
            "desktop_only": sorted(set(d_tree) - set(s_tree)),
            "sibling_only": sorted(set(s_tree) - set(d_tree)),
            "different_content": sorted(k for k in d_tree if k in s_tree and d_tree[k] != s_tree[k]),
        },
        "notes": [
            "Same source content in both branding trees does not prove license equivalence; license files remain per-repository.",
            "Sibling-only generator/design files are candidates for master ownership in P4 and must not be deleted in P0.",
        ],
    }

def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    print(json.dumps(compare(args.workspace.resolve()), ensure_ascii=False, indent=2, sort_keys=True))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
