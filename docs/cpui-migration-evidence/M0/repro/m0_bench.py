#!/usr/bin/env python3
"""M0.2 baseline probe: run a candidate under a nested labwc and record timings + memory.

Usage: python3 m0_bench.py <candidate> <run_index> <out.json>
candidate: gpui | cpui-hello | cpui-list
The script starts its own labwc (WLR_BACKENDS=x11, WLR_RENDERER=pixman), launches the
candidate, reads labwc's own log for new xdg_surface / map timestamps, samples the
candidate's process tree from /proc (smaps_rollup Pss) and kills both.
"""
import json, os, re, signal, subprocess, sys, time

HOME = os.path.expanduser("~")
FLEA_DIR = HOME + "/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64"
FLEA = FLEA_DIR + "/flea"
CPUI = HOME + "/cpui-probe/target/release/examples"
RUNTIME = "/run/user/1000"
OUTDIR = "/tmp/m0-bench"
LABWC = "/usr/bin/labwc"

TIMESTAMP = re.compile(r"^(\d\d):(\d\d):(\d\d)\.(\d\d\d)\s")

def mono():
    return time.monotonic_ns()

def hms_ns(line):
    m = TIMESTAMP.match(line)
    if not m: return None
    h,mi,s,ms = map(int, m.groups())
    return ((h*60+mi)*60+s)*1_000_000_000 + ms*1_000_000

def proc_tree(sid):
    """pid list in the session sid (start_new_session makes sid == child pid)."""
    out=[]
    for name in os.listdir("/proc"):
        if not name.isdigit(): continue
        try:
            st=open(f"/proc/{name}/stat","rb").read()
            i=st.rfind(b")"); rest=st[i+2:].split()
            ses=int(rest[3]); ut=int(rest[11]); stt=int(rest[12])
            out.append((int(name), ses, ut, stt))
        except Exception: pass
    return [(p,u,t) for p,s,u,t in out if s==sid]

def smaps_pss(pid):
    try:
        for l in open(f"/proc/{pid}/smaps_rollup"):
            if l.startswith("Pss:"):
                return int(l.split()[1])  # kB
    except Exception: pass
    return 0

def aggregate(sid):
    ps=proc_tree(sid)
    pss=sum(smaps_pss(p) for p,_,_ in ps)
    cpu=sum(u+t for _,u,t in ps)/os.sysconf("SC_CLK_TCK")
    return pss,cpu,len(ps)

def main():
    cand, idx, outpath = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    os.makedirs(OUTDIR, exist_ok=True)
    os.makedirs(f"{OUTDIR}/xdg", exist_ok=True)
    log = f"{OUTDIR}/labwc-{cand}-{idx}.log"
    env_l = dict(os.environ)
    env_l.update({"WLR_BACKENDS":"x11","WLR_RENDERER":"pixman","DISPLAY":":0",
                  "XAUTHORITY":HOME+"/.Xauthority","XDG_RUNTIME_DIR":RUNTIME})
    lf=open(log,"wb")
    t_labwc = mono()
    lab = subprocess.Popen([LABWC,"-d"], stdout=lf, stderr=subprocess.STDOUT, env=env_l,
                           start_new_session=True)
    # wait for WAYLAND_DISPLAY announcement in the log
    wl=None; t_ready=None
    for _ in range(100):
        time.sleep(0.05)
        txt=open(log,"rb").read().decode("utf-8","replace")
        m=re.search(r"WAYLAND_DISPLAY=(\S+)", txt)
        if m: wl=m.group(1); t_ready=mono(); break
    if not wl: raise SystemExit("no WAYLAND_DISPLAY in labwc log")
    env = dict(os.environ); env.update({"WAYLAND_DISPLAY":wl,"XDG_RUNTIME_DIR":RUNTIME,
        "XDG_CONFIG_HOME":f"{OUTDIR}/xdg/config","XDG_STATE_HOME":f"{OUTDIR}/xdg/state",
        "XDG_CACHE_HOME":f"{OUTDIR}/xdg/cache","XDG_SESSION_TYPE":"wayland"})
    if cand=="gpui":
        cmd=[FLEA,"--gui",os.environ.get("M0_FIXTURE","/tmp/m0-samples/normal")]; cwd=FLEA_DIR
    elif cand=="cpui-hello":
        cmd=[CPUI+"/hello"]; cwd=None
    elif cand=="cpui-list":
        cmd=[CPUI+"/list"]; cwd=None
    else: raise SystemExit("bad candidate")
    t_launch=mono()
    ch=subprocess.Popen(cmd,cwd=cwd,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,
                        start_new_session=True)
    sid=ch.pid
    # sample for 4 s
    series=[]; peak=0
    deadline=mono()+4_000_000_000
    while mono()<deadline:
        pss,cpu,n=aggregate(sid)
        series.append({"t_ms":round((mono()-t_launch)/1e6,1),"pss_kb":pss,"cpu_s":round(cpu,3),"n":n})
        peak=max(peak,pss)
        time.sleep(0.1)
    # read log: surface and map events
    lines=open(log,"rb").read().decode("utf-8","replace").splitlines()
    surf=[]; maps=[]
    for i,l in enumerate(lines):
        ns=hms_ns(l)
        if ns is None: continue
        if "new xdg_surface" in l: surf.append((i,ns,l))
        if "[map]" in l: maps.append((i,ns,l))
    def tms(ns): return round((t_labwc+ns-t_launch)/1e6,1)
    res={"candidate":cand,"run":idx,"labwc_log":log,"wayland_display":wl,
         "t_launch_minus_labwc_ms":round((t_launch-t_labwc)/1e6,1),
         "first_xdg_surface_ms": tms(surf[0][1]) if surf else None,
         "first_map_ms": tms(maps[0][1]) if maps else None,
         "first_xdg_surface_line": surf[0][2][:200] if surf else None,
         "first_map_line": maps[0][2][:200] if maps else None,
         "peak_pss_kb":peak,"last_pss_kb":series[-1]["pss_kb"],
         "last_cpu_s":series[-1]["cpu_s"],"series":series}
    # cleanup: candidate group then labwc group
    try: os.killpg(sid, signal.SIGTERM)
    except Exception: pass
    time.sleep(0.3)
    try: os.killpg(sid, signal.SIGKILL)
    except Exception: pass
    try: os.killpg(lab.pid, signal.SIGTERM); lab.wait(timeout=3)
    except Exception:
        try: os.killpg(lab.pid, signal.SIGKILL)
        except Exception: pass
    try: lf.close()
    except: pass
    open(outpath,"w").write(json.dumps(res,ensure_ascii=False,indent=1))
    print(json.dumps({k:res[k] for k in ("candidate","run","first_xdg_surface_ms","first_map_ms","peak_pss_kb","last_pss_kb","last_cpu_s")}))

if __name__=="__main__": main()
