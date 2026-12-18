#!/usr/bin/env python3
"""Check the M0.3 sample transcript has the expected shape (the 'expected assertions')."""
import json, sys

def main(path):
    d = json.load(open(path))
    by = {e["case"]: e for e in d}
    ok = []
    e = by["empty"]; assert e["responses"][0]["t"] == "listed" and e["responses"][0]["n"] == 0
    assert e["responses"][1]["t"] == "rows" and e["responses"][1]["rows"] == [] and e["responses"][1]["start"] == 0
    ok.append("empty: n=0, rows=[]")
    e = by["normal"]; assert e["responses"][0]["n"] == 6 and len(e["responses"][1]["rows"]) == 6
    names = [r["n"] for r in e["responses"][1]["rows"]]
    assert "sub" in names and "a b.txt" in names and "中文 名称.txt" in names
    assert set("n d s m b p i t k source v".split()) <= set(e["responses"][1]["rows"][0])
    ok.append("normal: n=6, rows=6, required fields")
    e = by["permission-denied"]; r = e["responses"][0]
    assert r["t"] == "error" and r["where"] == "scan" and "permission denied" in r["msg"]
    ok.append("permission: error/scan")
    e = by["select-beyond-first-screen"]; r = e["responses"][1]
    assert r["t"] == "rows" and r["start"] == 390 and r["rows"][0]["n"] == "f390.txt" and r["rows"][-1]["n"] == "f409.txt"
    assert any(x["n"] == "f400.txt" for x in r["rows"])
    ok.append("select beyond first screen: start=390 includes f400")
    e = by["rapid-a-b-c"]; rs = e["responses"]
    assert [x["path"] for x in rs if x["t"] == "listed"] == ["/tmp/m0-samples/A", "/tmp/m0-samples/B", "/tmp/m0-samples/C"]
    ls = [x["listing"] for x in rs if x["t"] == "rows"]; assert ls == sorted(ls) and len(set(ls)) == 3
    assert [x["rows"][0]["n"] for x in rs if x["t"] == "rows"] == ["a1.txt", "b1.txt", "c1.txt"]
    ok.append("rapid A->B->C: ordered listed, distinct listing numbers, final C")
    e = by["async-changed"]; assert e["responses"][0]["t"] == "changed" and e["responses"][0]["path"] == "/tmp/m0-samples/normal"
    ok.append("async changed: unsolicited changed line")
    e = by["stale-listing"]; r = e["responses"][0]
    assert r["t"] == "error" and r["where"] == "stale" and r["path"] == "paths"
    ok.append("stale listing: error/stale/paths")
    print("PASS:", "; ".join(ok))

if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "../raw/m0-samples-result.json")
