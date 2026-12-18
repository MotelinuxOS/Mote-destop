#!/usr/bin/env python3
"""M2.2 evidence: flea --ui-state old->new->old round-trip on a temporary XDG_STATE_HOME.

Runs on the Mac and drives the test machine over ssh (inline python3 script).
The real state directory is never touched: every run uses a fresh
`mktemp -d` as XDG_STATE_HOME and deletes it at the end.

Usage:
    SSHPASS=<password> python3 m22_state_roundtrip.py [--json OUT.json]

Env overrides:
    FLEA_SSH_HOST  default 192.168.31.215
    FLEA_SSH_USER  default yxxbc
    FLEA_BIN       default ~/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64/flea
                   (expanded on the remote side)

Requires sshpass on the Mac (Homebrew: /opt/homebrew/bin/sshpass) and python3
on the remote. ssh may sporadically answer "Permission denied"; the transport
retries 3 times with a 3 s pause.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time

DEFAULT_HOST = "192.168.31.215"
DEFAULT_USER = "yxxbc"
DEFAULT_BIN = "~/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64/flea"

# ---------------------------------------------------------------------------
# Remote (Linux) probe, executed as `python3 -` with FLEA_BIN in argv[1].
# Emits one JSON object on stdout.
# ---------------------------------------------------------------------------
REMOTE_PROBE = r'''
import hashlib, json, os, shutil, subprocess, sys, tempfile

flea = os.path.expanduser(sys.argv[1])
steps = []
checks = []

def check(name, ok, detail=""):
    checks.append({"name": name, "ok": bool(ok), "detail": str(detail)})

root = tempfile.mkdtemp(prefix="flea-m22-state-")
state_dir = os.path.join(root, "state")
os.makedirs(state_dir)
env = dict(os.environ)
env["XDG_STATE_HOME"] = state_dir
state_file = os.path.join(state_dir, "flea", "ui.json")
lock_file = state_file + ".lock"

def run(patch=None, label=""):
    args = [flea, "--ui-state"]
    if patch is not None:
        args.append(patch)
    p = subprocess.run(args, env=env, capture_output=True, text=True, timeout=30)
    try:
        doc = json.loads(p.stdout) if p.stdout.strip() else None
    except Exception:
        doc = None
    return {
        "label": label,
        "argv": args[1:],
        "rc": p.returncode,
        "stdout": p.stdout,
        "stderr": p.stderr,
        "doc": doc,
    }

def snapshot():
    out = {}
    if os.path.isdir(state_dir):
        for dirpath, _dirs, files in os.walk(state_dir):
            for fn in files:
                fp = os.path.join(dirpath, fn)
                rel = os.path.relpath(fp, state_dir)
                raw = open(fp, "rb").read()
                out[rel] = {
                    "size": len(raw),
                    "sha256": hashlib.sha256(raw).hexdigest(),
                    "text": raw.decode("utf-8", "replace"),
                }
    return out

def file_doc():
    if not os.path.exists(state_file):
        return None
    try:
        return json.load(open(state_file))
    except Exception:
        return None

def compact(step):
    """Drop giant stdout from the JSON report; keep doc + short excerpts."""
    d = dict(step)
    d.pop("stdout", None)
    return d

def diff_docs(a, b, limit=20):
    """Flat diff of two state docs (top-level keys, one level into objects)."""
    def flat(d, prefix=""):
        out = {}
        if isinstance(d, dict):
            for k, v in d.items():
                key = prefix + k
                if isinstance(v, dict):
                    out[key] = v
                    for k2, v2 in v.items():
                        out[key + "." + k2] = v2
                else:
                    out[key] = v
        return out
    fa, fb = flat(a or {}), flat(b or {})
    changed = []
    for k in sorted(set(fa) | set(fb)):
        if fa.get(k) != fb.get(k):
            changed.append({"key": k, "before": fa.get(k), "after": fb.get(k)})
    return {"count": len(changed), "entries": changed[:limit]}

version = subprocess.run([flea, "--version"], capture_output=True, text=True).stdout.strip()

# --- 1) empty state, read only -------------------------------------------
before = snapshot()
s1 = run(None, "1 read on empty state")
after = snapshot()
doc1 = s1["doc"] or {}
steps.append({**compact(s1),
              "state_files_before": sorted(before),
              "state_files_after": sorted(after),
              "diff": diff_docs({}, doc1),
              "notes": "no-arg --ui-state is read-only"})
check("empty state: exit 0", s1["rc"] == 0, s1["rc"])
check("empty state: stderr empty", s1["stderr"] == "", repr(s1["stderr"]))
check("empty state: read writes no file", after == {}, sorted(after))
check("empty state: stateVersion == 4", doc1.get("stateVersion") == 4, doc1.get("stateVersion"))
check("empty state: defaults sort={key:name,reverse:false}",
      doc1.get("sort") == {"key": "name", "reverse": False}, doc1.get("sort"))
check("empty state: defaults keys=default", doc1.get("keys") == "default", doc1.get("keys"))
check("empty state: defaults lastPath=''", doc1.get("lastPath") == "", repr(doc1.get("lastPath")))
check("empty state: doc has 49 top-level keys", len(doc1) == 49, len(doc1))
default_doc = doc1

# --- 2) write patch -------------------------------------------------------
PATCH_A = '{"sort":{"key":"size","reverse":true},"lastPath":"/tmp/m0-samples/normal","keys":"vim"}'
snap_b = snapshot()
s2 = run(PATCH_A, "2 write patch A")
snap_a = snapshot()
doc2 = s2["doc"] or {}
steps.append({**compact(s2),
              "state_files_before": sorted(snap_b),
              "state_files_after": sorted(snap_a),
              "diff": diff_docs(doc1, doc2),
              "notes": "patch writes $XDG_STATE_HOME/flea/ui.json and prints merged doc"})
check("write A: exit 0", s2["rc"] == 0, s2["rc"])
check("write A: stderr empty", s2["stderr"] == "", repr(s2["stderr"]))
check("write A: ui.json created", "flea/ui.json" in snap_a, sorted(snap_a))
check("write A: lock file present", "flea/ui.json.lock" in snap_a, sorted(snap_a))
check("write A: stdout equals file bytes", s2["stdout"] == snap_a.get("flea/ui.json", {}).get("text", None))
check("write A: sort applied", doc2.get("sort") == {"key": "size", "reverse": True}, doc2.get("sort"))
check("write A: lastPath applied", doc2.get("lastPath") == "/tmp/m0-samples/normal", doc2.get("lastPath"))
check("write A: keys applied", doc2.get("keys") == "vim", doc2.get("keys"))
check("write A: other fields untouched (stateVersion)", doc2.get("stateVersion") == 4, doc2.get("stateVersion"))

# --- 3a) read back --------------------------------------------------------
s3 = run(None, "3a read back after patch A")
doc3 = s3["doc"] or {}
steps.append({**compact(s3), "diff": diff_docs(doc2, doc3),
              "notes": "second read returns the merged doc unchanged"})
check("read back: exit 0", s3["rc"] == 0, s3["rc"])
check("read back: identical to doc2", doc3 == doc2,
      diff_docs(doc2, doc3))

# --- 3b) nested partial patch merges into the object ---------------------
s3b = run('{"sort":{"reverse":false}}', "3b nested partial sort patch")
doc3b = s3b["doc"] or {}
steps.append({**compact(s3b), "diff": diff_docs(doc3, doc3b),
              "notes": "partial patch on nested object merges (sort.key kept)"})
check("nested merge: exit 0", s3b["rc"] == 0, s3b["rc"])
check("nested merge: sort.key kept, reverse flipped",
      doc3b.get("sort") == {"key": "size", "reverse": False}, doc3b.get("sort"))
# put reverse back to true so the rest of the evidence matches patch A
run('{"sort":{"reverse":true}}', "3b restore reverse")

# --- 3c) unknown field -> rejected, state unchanged -----------------------
snap_b = snapshot()
s4 = run('{"zzzUnknown":123}', "3c unknown top-level key")
snap_a = snapshot()
steps.append({**compact(s4),
              "state_unchanged": snap_b == snap_a,
              "notes": "unknown key is rejected; file bytes unchanged"})
check("unknown key: exit 2", s4["rc"] == 2, s4["rc"])
check("unknown key: stderr message", "zzzUnknown" in s4["stderr"], s4["stderr"])
check("unknown key: state unchanged", snap_b == snap_a)
check("unknown key: stdout empty", s4["stdout"] == "", s4["stdout"][:120])

# unknown key mixed with a valid key -> whole patch rejected (atomic)
snap_b = snapshot()
s4b = run('{"lastPath":"/tmp/should-not-stick","zzzUnknown":123}', "3c-2 unknown+valid key")
snap_a = snapshot()
steps.append({**compact(s4b),
              "state_unchanged": snap_b == snap_a,
              "notes": "whole patch rejected, valid sibling key not applied"})
check("unknown+valid: exit 2", s4b["rc"] == 2, s4b["rc"])
check("unknown+valid: state unchanged", snap_b == snap_a)
check("unknown+valid: lastPath still /tmp/m0-samples/normal",
      (file_doc() or {}).get("lastPath") == "/tmp/m0-samples/normal", (file_doc() or {}).get("lastPath"))

# --- 3d) stateVersion in a patch -> rejected ------------------------------
snap_b = snapshot()
s5 = run('{"stateVersion":5}', "3d patch tries to set stateVersion")
snap_a = snapshot()
steps.append({**compact(s5),
              "state_unchanged": snap_b == snap_a,
              "notes": "stateVersion is owned by flea; patches cannot change it"})
check("stateVersion patch: exit 2", s5["rc"] == 2, s5["rc"])
check("stateVersion patch: stderr message", "stateVersion" in s5["stderr"], s5["stderr"])
check("stateVersion patch: state unchanged", snap_b == snap_a)

# --- 3e) another patch keeps earlier fields ------------------------------
s6 = run('{"lastPath":"/tmp/other"}', "3e patch B (lastPath only)")
doc6 = s6["doc"] or {}
steps.append({**compact(s6), "diff": diff_docs(doc3, doc6),
              "notes": "patch B only changes lastPath; sort/keys survive"})
check("patch B: exit 0", s6["rc"] == 0, s6["rc"])
check("patch B: lastPath changed", doc6.get("lastPath") == "/tmp/other", doc6.get("lastPath"))
check("patch B: keys still vim", doc6.get("keys") == "vim", doc6.get("keys"))
check("patch B: sort still size/reverse", doc6.get("sort") == {"key": "size", "reverse": True}, doc6.get("sort"))

# --- 4) simulated newer doc (stateVersion 5) -> old flea behavior --------
stale = json.load(open(state_file))
stale["lastPath"] = "/tmp/from-newer"
stale["stateVersion"] = 5
stale["zzzFutureField"] = {"shape": 1}
json.dump(stale, open(state_file, "w"), indent=2)
newer_text = open(state_file).read()

s7 = run(None, "4a old flea reads stateVersion 5 doc")
doc7 = s7["doc"] or {}
steps.append({**compact(s7),
              "file_bytes_unchanged": open(state_file).read() == newer_text,
              "diff": diff_docs(stale, doc7),
              "notes": "read on newer/unknown-schema doc silently falls back to defaults; file not modified"})
check("newer doc read: exit 0", s7["rc"] == 0, s7["rc"])
check("newer doc read: stderr empty", s7["stderr"] == "", repr(s7["stderr"]))
check("newer doc read: defaults returned (stateVersion 4)",
      doc7.get("stateVersion") == 4 and doc7.get("lastPath") == "", (doc7.get("stateVersion"), doc7.get("lastPath")))
check("newer doc read: future field not in output", "zzzFutureField" not in doc7)
check("newer doc read: file on disk untouched", open(state_file).read() == newer_text)

s8 = run('{"lastPath":"/tmp/should-refuse"}', "4b old flea writes while doc is newer")
steps.append({**compact(s8),
              "file_bytes_unchanged": open(state_file).read() == newer_text,
              "notes": "write refuses foreign/newer-schema doc and leaves file untouched"})
check("newer doc write: exit 2", s8["rc"] == 2, s8["rc"])
check("newer doc write: stderr mentions foreign/newer", "foreign or newer-schema" in s8["stderr"], s8["stderr"])
check("newer doc write: file on disk untouched", open(state_file).read() == newer_text)

# --- 5) forward-compatible doc: stateVersion 4 + unknown field -----------
compat = json.load(open(state_file))
compat["stateVersion"] = 4
compat["zzzFutureField"] = {"shape": 1}
compat["lastPath"] = "/tmp/compat"
json.dump(compat, open(state_file, "w"), indent=2)

s9 = run(None, "5a read v4 doc with unknown extra field")
doc9 = s9["doc"] or {}
steps.append({**compact(s9), "diff": diff_docs(compat, doc9),
              "notes": "v4 doc with unknown field: known values and the unknown field are both kept in the printed doc"})
check("compat read: exit 0", s9["rc"] == 0, s9["rc"])
check("compat read: known values kept", doc9.get("lastPath") == "/tmp/compat", doc9.get("lastPath"))
check("compat read: unknown field kept in output", doc9.get("zzzFutureField") == {"shape": 1}, doc9.get("zzzFutureField"))

s10 = run('{"keys":"default"}', "5b write on v4 doc with unknown extra field")
doc10 = s10["doc"] or {}
disk10 = file_doc() or {}
steps.append({**compact(s10),
              "unknown_field_preserved_on_disk": "zzzFutureField" in disk10,
              "diff": diff_docs(doc9, doc10),
              "notes": "write keeps unknown top-level field in the file (pass-through)"})
check("compat write: exit 0", s10["rc"] == 0, s10["rc"])
check("compat write: unknown field preserved on disk", "zzzFutureField" in disk10, sorted(disk10))
check("compat write: keys applied", disk10.get("keys") == "default", disk10.get("keys"))

# --- 6) older doc (stateVersion 3) -> migrated on read/write --------------
old = json.load(open(state_file))
old.pop("zzzFutureField", None)
old["stateVersion"] = 3
old["lastPath"] = "/tmp/old-v3"
json.dump(old, open(state_file, "w"), indent=2)

s11 = run(None, "6a read stateVersion 3 doc")
doc11 = s11["doc"] or {}
steps.append({**compact(s11), "diff": diff_docs(old, doc11),
              "notes": "older doc is upgraded in memory to stateVersion 4"})
check("old v3 read: exit 0", s11["rc"] == 0, s11["rc"])
check("old v3 read: lastPath kept", doc11.get("lastPath") == "/tmp/old-v3", doc11.get("lastPath"))
check("old v3 read: printed stateVersion == 4", doc11.get("stateVersion") == 4, doc11.get("stateVersion"))

s12 = run('{"lastPath":"/tmp/old-v3-written"}', "6b write on stateVersion 3 doc")
disk12 = file_doc() or {}
steps.append({**compact(s12),
              "diff": diff_docs(doc11, s12["doc"] or {}),
              "notes": "write persists the migrated doc (stateVersion 4)"})
check("old v3 write: exit 0", s12["rc"] == 0, s12["rc"])
check("old v3 write: disk stateVersion == 4", disk12.get("stateVersion") == 4, disk12.get("stateVersion"))

# --- 7) invalid patch inputs ----------------------------------------------
invalid = []
for label, patch in [("bad JSON", "{bad"), ("JSON array", "[1,2]"),
                     ("bad value type", '{"keys":123}'),
                     ("bad enum", '{"keys":"nope"}'),
                     ("bad sort key", '{"sort":{"key":"mtime"}}')]:
    r = run(patch, label)
    invalid.append({"label": label, "patch": patch, "rc": r["rc"],
                    "stderr": r["stderr"].strip(), "stdout_empty": r["stdout"] == ""})
    check("invalid patch (%s): exit 2 + non-empty stderr" % label,
          r["rc"] == 2 and r["stderr"] != "" and r["stdout"] == "",
          (r["rc"], r["stderr"].strip()))

# --- 8) corrupt file ------------------------------------------------------
open(state_file, "w").write("not json\n")
s13 = run(None, "8a read corrupt ui.json")
doc13 = s13["doc"] or {}
steps.append({**compact(s13), "notes": "corrupt file read as defaults, exit 0"})
check("corrupt read: exit 0 defaults", s13["rc"] == 0 and doc13.get("stateVersion") == 4,
      (s13["rc"], doc13.get("stateVersion")))

# --- 9) read never creates anything in a fresh state home ----------------
fresh = os.path.join(root, "fresh")
os.makedirs(fresh)
env["XDG_STATE_HOME"] = fresh
p = subprocess.run([flea, "--ui-state"], env=env, capture_output=True, text=True)
created = []
for dirpath, _dirs, files in os.walk(fresh):
    for fn in files:
        created.append(os.path.relpath(os.path.join(dirpath, fn), fresh))
steps.append({"label": "9 read in fresh XDG_STATE_HOME",
              "argv": ["--ui-state"], "rc": p.returncode,
              "stderr": p.stderr, "doc": None,
              "state_files_after": sorted(created),
              "notes": "read-only leaves fresh state dir empty"})
check("fresh read: exit 0 and creates nothing", p.returncode == 0 and created == [], created)

# cleanup
shutil.rmtree(root, ignore_errors=True)

print(json.dumps({
    "flea": flea,
    "version": version,
    "default_doc": default_doc,
    "steps": steps,
    "invalid_patches": invalid,
    "checks": checks,
}, indent=2))
'''


def ssh_available():
    return shutil.which("sshpass") and shutil.which("ssh")


def run_remote(host, user, password, remote_bin):
    cmd = [
        "sshpass", "-e", "ssh",
        "-o", "StrictHostKeyChecking=no",
        "-o", "ConnectTimeout=10",
        "%s@%s" % (user, host),
        "python3 - %s" % remote_bin,
    ]
    env = dict(os.environ)
    env["SSHPASS"] = password
    last = None
    for attempt in range(1, 4):
        p = subprocess.run(cmd, input=REMOTE_PROBE, env=env,
                           capture_output=True, text=True, timeout=180)
        if p.returncode == 0 and p.stdout.strip().startswith("{"):
            return json.loads(p.stdout)
        last = "attempt %d rc=%d stderr=%s" % (attempt, p.returncode, p.stderr.strip()[:400])
        if "Permission denied" in p.stderr or p.returncode == 255:
            time.sleep(3)
            continue
        break
    raise SystemExit("remote probe failed: " + (last or "unknown"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", metavar="PATH", help="also write the raw JSON report here")
    ap.add_argument("--host", default=os.environ.get("FLEA_SSH_HOST", DEFAULT_HOST))
    ap.add_argument("--user", default=os.environ.get("FLEA_SSH_USER", DEFAULT_USER))
    ap.add_argument("--bin", dest="remote_bin",
                    default=os.environ.get("FLEA_BIN", DEFAULT_BIN))
    args = ap.parse_args()

    password = os.environ.get("SSHPASS", "")
    if not password:
        raise SystemExit("set SSHPASS to the ssh password (looked up via sshpass -e)")
    if not ssh_available():
        raise SystemExit("sshpass/ssh not found in PATH")

    report = run_remote(args.host, args.user, password, args.remote_bin)
    if args.json:
        with open(args.json, "w") as f:
            json.dump(report, f, indent=2, ensure_ascii=False)

    print("flea:", report["flea"], "version", report["version"])
    for s in report["steps"]:
        print("[%s] rc=%s stderr=%r" % (s["label"], s["rc"], s["stderr"].strip()))
        if s.get("diff"):
            d = s["diff"]
            print("    diff: %d field(s)%s" % (
                d["count"],
                "" if d["count"] == 0 else " e.g. " + ", ".join(
                    "%s: %s -> %s" % (e["key"], json.dumps(e["before"]),
                                      json.dumps(e["after"]))
                    for e in d["entries"][:4])))
    for inv in report["invalid_patches"]:
        print("[invalid %s] rc=%s stderr=%r" % (inv["label"], inv["rc"], inv["stderr"]))

    passed = sum(1 for c in report["checks"] if c["ok"])
    total = len(report["checks"])
    for c in report["checks"]:
        if not c["ok"]:
            print("FAIL", c["name"], "->", c["detail"])
    print("CHECKS %d/%d" % (passed, total))
    return 0 if passed == total else 1


if __name__ == "__main__":
    sys.exit(main())
