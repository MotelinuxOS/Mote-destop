#!/usr/bin/env python3
"""M0.3 behavior samples: drive the real flea --backend and record requests/responses.

Run: python3 m0_behavior_samples.py [out.json]
Covers: empty dir, normal dir, permission denied, select beyond first screen,
rapid A->B->C, async changed, stale listing.
"""
import json, os, select, shutil, subprocess, sys, time, threading

FLEA = os.path.expanduser("~/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64/flea")
ROOT = "/tmp/m0-samples"

class Backend:
    def __init__(self):
        self.p = subprocess.Popen([FLEA, "--backend"], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0)
        self.buf = b""
    def send(self, obj):
        line = (json.dumps(obj, ensure_ascii=False) + "\n").encode()
        self.p.stdin.write(line); self.p.stdin.flush()
        return line.decode().strip()
    def read(self, timeout=2.0):
        fd = self.p.stdout.fileno()
        end = time.monotonic() + timeout
        while b"\n" not in self.buf:
            left = end - time.monotonic()
            if left <= 0: return None
            r,_,_ = select.select([fd],[],[],left)
            if not r: return None
            chunk = os.read(fd, 65536)
            if not chunk: return None
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return line.decode()
    def read_until_type(self, wanted, timeout=2.0):
        out=[]; end=time.monotonic()+timeout
        while time.monotonic() < end:
            l = self.read(max(0.05, end-time.monotonic()))
            if l is None: break
            out.append(l)
            try:
                if json.loads(l).get("t") == wanted: return out
            except Exception: pass
        return out
    def close(self):
        try:
            self.p.stdin.write(b'{"c":"quit"}\n'); self.p.stdin.flush()
        except Exception: pass
        try: self.p.wait(timeout=3)
        except Exception: self.p.kill()

def setup():
    if os.path.exists(ROOT): shutil.rmtree(ROOT, ignore_errors=True)
    os.makedirs(f"{ROOT}/empty")
    os.makedirs(f"{ROOT}/normal/sub")
    for n, s in [("a.txt","hello\n"),("b.md","# t\n"),("中文 名称.txt","x\n"),("a b.txt","sp\n")]:
        open(f"{ROOT}/normal/{n}","w").write(s)
    os.symlink("a.txt", f"{ROOT}/normal/link-to-a")
    os.makedirs(f"{ROOT}/denied"); open(f"{ROOT}/denied/x.txt","w").write("x")
    os.chmod(f"{ROOT}/denied", 0)
    os.makedirs(f"{ROOT}/big")
    for i in range(500): open(f"{ROOT}/big/f{i:03d}.txt","w").close()
    os.makedirs(f"{ROOT}/A"); open(f"{ROOT}/A/a1.txt","w").write("a")
    os.makedirs(f"{ROOT}/B"); open(f"{ROOT}/B/b1.txt","w").write("b")
    os.makedirs(f"{ROOT}/C"); open(f"{ROOT}/C/c1.txt","w").write("c")

def record(name, req, lines, note=None):
    e = {"case": name, "requests": req if isinstance(req, list) else [req], "responses": [json.loads(l) for l in lines if l], "raw": lines}
    if note: e["note"] = note
    return e

def main():
    outpath = sys.argv[1] if len(sys.argv)>1 else "/tmp/m0-samples-result.json"
    setup()
    ev=[]; b=Backend()
    # 1 empty
    r=b.send({"c":"list","path":f"{ROOT}/empty","first":50,"hidden":False}); l=[b.read(2) or "", b.read(2) or ""]
    ev.append(record("empty", r, l))
    # 2 normal
    r=b.send({"c":"list","path":f"{ROOT}/normal","first":50,"hidden":False}); l=[b.read(2) or "", b.read(2) or ""]
    ev.append(record("normal", r, l))
    # 3 permission denied
    r=b.send({"c":"list","path":f"{ROOT}/denied","first":50,"hidden":False}); l=[b.read(2) or ""]
    ev.append(record("permission-denied", r, l))
    # 4 select beyond the first screen (first=20, select a row at 400)
    r=b.send({"c":"list","path":f"{ROOT}/big","first":20,"select":"/tmp/m0-samples/big/f400.txt","hidden":False}); l=[]
    end=time.monotonic()+2
    while time.monotonic()<end:
        x=b.read(0.5)
        if x is None: break
        l.append(x)
        if json.loads(x).get("t")=="rows": break
    ev.append(record("select-beyond-first-screen", r, l, "listed + rows; rows.start should centre the window around f400.txt"))
    # 5 rapid A -> B -> C without reading between
    reqs=None
    for d in ("A","B","C"):
        rr=b.send({"c":"list","path":f"{ROOT}/{d}","first":50,"hidden":False})
        if reqs is None: reqs=[rr]
        else: reqs.append(rr)
    l=[]
    end=time.monotonic()+3
    while time.monotonic()<end:
        x=b.read(0.5)
        if x is None: break
        l.append(x)
    ev.append(record("rapid-a-b-c", reqs, l, "three lists sent back-to-back; final listed path and listing numbers recorded"))
    # 6 async changed: list normal, then create file from another thread, wait for changed
    b.send({"c":"list","path":f"{ROOT}/normal","first":50,"hidden":False}); b.read(2); b.read(2)
    def touch():
        time.sleep(0.2); open(f"{ROOT}/normal/new-after-watch.txt","w").write("c")
    th=threading.Thread(target=touch); th.start()
    l=[]; end=time.monotonic()+3
    while time.monotonic()<end:
        x=b.read(0.5)
        if x is None: break
        l.append(x); th.join()
        if json.loads(x).get("t")=="changed": break
    ev.append(record("async-changed", "(list + external file create)", l))
    # 7 stale listing: list A (listing=1?), list B (next), then paths with old listing
    b.send({"c":"list","path":f"{ROOT}/A","first":50,"hidden":False}); l1=[b.read(2), b.read(2)]
    a_listing=json.loads(l1[1] or "{}").get("listing")
    b.send({"c":"list","path":f"{ROOT}/B","first":50,"hidden":False}); l2=[b.read(2), b.read(2)]
    r=b.send({"c":"paths","rows":[0],"listing":a_listing}); sl=b.read(2) or ""
    ev.append(record("stale-listing", [l1[0] if isinstance(l1[0],str) else "", r], [sl], f"a_listing={a_listing}"))

    b.close()
    # restore permission so cleanup possible
    os.chmod(f"{ROOT}/denied", 0o755)
    open(outpath,"w").write(json.dumps(ev, ensure_ascii=False, indent=1))
    print("wrote", outpath, "cases", len(ev))
    for e in ev: print(e["case"], json.dumps(e["responses"])[:500])

if __name__=="__main__": main()
