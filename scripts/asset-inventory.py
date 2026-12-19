#!/usr/bin/env python3
"""Read-only C4 asset inventory for ADR 0012 P0.

Hashes image/font/cursor assets across the current workspace repositories and
reports identical-content groups for license/master review. It never writes
files and does not infer that equal hashes mean equal licensing.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path

ASSET_EXTENSIONS = {
    ".svg", ".png", ".jpg", ".jpeg", ".webp", ".ttf", ".otf", ".woff", ".woff2",
    ".ico", ".cur", ".xcur", ".cape", ".pdf",
}
SKIP_DIRS = {".git", "node_modules", "target", "__pycache__", "dist"}

# Repository -> relative roots to inspect (missing siblings are reported only in
# workspace mode and never treated as an asset).
REPO_ROOTS = {
    "mote-desktop": [
        "branding",
        "packages/mote-cursors/Mote-Crystal",
        "packages/mote-plymouth",
        "packages/mote-session",
    ],
    "mote-branding": ["branding"],
    "mote-design": ["assets", "build/next"],
    "mote-cursors": ["."],
    "mote-wallpapers-previous": ["."],
}

LICENSE_NAMES = ("LICENSE", "MOTE-LICENSE.txt", "MIT-legacy.txt", "OFL-1.1.txt", "FONTS.md")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def asset_kind(repo: str, rel: str) -> str:
    low = rel.lower()
    if "wallpaper" in low or repo == "mote-wallpapers-previous":
        return "wallpaper"
    if "font" in low or low.endswith((".ttf", ".otf", ".woff", ".woff2")):
        return "font"
    if "plymouth" in low:
        return "boot-theme"
    if "cursor" in low or "crystal" in low or repo == "mote-cursors":
        return "cursor"
    if "icon" in low:
        return "icon"
    return "image-or-artwork"


def source_class(repo: str, rel: str) -> str:
    low = rel.lower()
    if repo == "mote-wallpapers-previous":
        return "historical-previous"
    if any(part in low for part in ("/build/", "previews/", "preview.", "specimen.", "compare.")):
        return "derived-or-preview"
    return "candidate-master-or-source"


def collect_licenses(repo_dir: Path) -> list[str]:
    found = []
    if not repo_dir.is_dir():
        return found
    for base, dirs, files in os.walk(repo_dir):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not d.startswith("."))
        rel_base = Path(base).relative_to(repo_dir)
        for name in sorted(files):
            if name in LICENSE_NAMES or "license" in name.lower():
                found.append((rel_base / name).as_posix())
    return sorted(set(found))


def inventory(workspace: Path) -> dict:
    entries = []
    repos_report = {}
    for repo, roots in sorted(REPO_ROOTS.items()):
        repo_dir = workspace / repo
        licenses = collect_licenses(repo_dir)
        repos_report[repo] = {
            "present": repo_dir.is_dir(),
            "license_files": licenses,
            "asset_count": 0,
        }
        if not repo_dir.is_dir():
            continue
        for root in roots:
            start = repo_dir / root
            if not start.exists():
                continue
            if start.is_file():
                candidates = [start]
            else:
                candidates = []
                for base, dirs, files in os.walk(start):
                    dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not d.startswith("."))
                    for name in sorted(files):
                        if name == ".DS_Store":
                            continue
                        p = Path(base) / name
                        if p.suffix.lower() in ASSET_EXTENSIONS:
                            candidates.append(p)
            for path in sorted(candidates):
                # Avoid double-counting when roots overlap.
                rel = path.relative_to(repo_dir).as_posix()
                digest = sha256_file(path)
                entries.append({
                    "repository": repo,
                    "path": rel,
                    "sha256": digest,
                    "bytes": path.stat().st_size,
                    "kind": asset_kind(repo, rel),
                    "source_class": source_class(repo, rel),
                    "license_files_available_in_repo": bool(licenses),
                })
                repos_report[repo]["asset_count"] += 1
    # Deduplicate entries by (repository, path), keeping first deterministic record.
    unique = {}
    for e in entries:
        unique[(e["repository"], e["path"])] = e
    entries = [unique[k] for k in sorted(unique)]
    groups = {}
    for e in entries:
        groups.setdefault(e["sha256"], []).append(e)
    duplicates = []
    for digest, members in sorted(groups.items()):
        if len(members) < 2:
            continue
        repos = sorted({m["repository"] for m in members})
        duplicates.append({
            "sha256": digest,
            "bytes": members[0]["bytes"],
            "kind": sorted({m["kind"] for m in members}),
            "repositories": repos,
            "cross_repo": len(repos) > 1,
            "license_review_required": len(repos) > 1,
            "paths": [f"{m['repository']}:{m['path']}" for m in members],
        })
    return {
        "schema": 1,
        "scope": "ADR 0012 P0 C4 read-only asset inventory",
        "repositories": repos_report,
        "totals": {
            "assets": len(entries),
            "duplicate_groups": len(duplicates),
            "cross_repo_duplicate_groups": sum(1 for d in duplicates if d["cross_repo"]),
        },
        "duplicates": duplicates,
        "entries": entries,
        "notes": [
            "Equal content hashes do not prove equal licensing; license files and history must be reviewed per file before any master decision.",
            "Different resolutions/derived previews are not treated as duplicates.",
            "This report does not change source paths, packages, license terms, or release ownership.",
        ],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", type=Path, default=Path(__file__).resolve().parents[2],
                        help="workspace root containing mote-desktop and sibling repos")
    args = parser.parse_args()
    workspace = args.workspace.resolve()
    if not (workspace / "mote-desktop").is_dir() and not workspace.name == "mote-desktop":
        # Allow passing mote-desktop itself in a minimal test workspace.
        if not (workspace / "branding").is_dir():
            print(f"asset-inventory: workspace not found: {workspace}", file=sys.stderr)
            return 2
        workspace = workspace.parent
    print(json.dumps(inventory(workspace), ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
