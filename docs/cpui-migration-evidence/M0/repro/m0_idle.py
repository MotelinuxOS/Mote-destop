#!/usr/bin/env python3
"""M0.2 idle probe: after start, wait 5s to settle, then measure 60s CPU + context switches."""
import json, os, re, signal, subprocess, sys, time

HOME=os.path.expanduser("~"); FLEA_DIR=HOME+"/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64"; FLEA=FLEA_DIR+"/flea"
CPUI=HOME+"/cpui-probe/target/release/examples"; RUNTIME="/run/user/1000"; LABWC="/usr/bin/labwc"
def mono(): return time.monotonic_ns()
def tree(sid):
    out=[]
    for n in os.listdir('/proc'):
        if not n.isdigit(): continue
        try:
            st=open(f'/proc/{n}/stat','rb').read(); i=st.rfind(b')'); rest=st[i+2:].split()
            if int(rest[3])==sid: out.append((int(n),int(rest[11])+int(rest[12])))
        except: pass
    return out
def ctxt(pid):
    try:
        t=open(f'/proc/{pid}/status').read(); a=b=0
        for l in t.splitlines():
            if l.startswith('voluntary_ctxt_switches:'): a=int(l.split()[1])
            if l.startswith('nonvoluntary_ctxt_switches:'): b=int(l.split()[1])
        return a,b
    except: return 0,0
def main():
    cand=sys.argv[1]; out=sys.argv[2]
    import tempfile
    log='/tmp/m0-bench/idle-labwc-'+cand+'.log'; os.makedirs('/tmp/m0-bench',exist_ok=True)
    env_l=dict(os.environ); env_l.update({'WLR_BACKENDS':'x11','WLR_RENDERER':'pixman','DISPLAY':':0','XAUTHORITY':HOME+'/.Xauthority','XDG_RUNTIME_DIR':RUNTIME})
    lf=open(log,'wb'); lab=subprocess.Popen([LABWC,'-d'],stdout=lf,stderr=subprocess.STDOUT,env=env_l,start_new_session=True)
    wl=None
    for _ in range(100):
        time.sleep(0.05); m=re.search(r'WAYLAND_DISPLAY=(\S+)', open(log,'rb').read().decode('utf-8','replace'))
        if m: wl=m.group(1); break
    env=dict(os.environ); env.update({'WAYLAND_DISPLAY':wl,'XDG_RUNTIME_DIR':RUNTIME,'XDG_SESSION_TYPE':'wayland'})
    cmd=[FLEA,'--gui','/tmp/m0-samples/normal'] if cand=='gpui' else [CPUI+('/hello' if cand=='cpui-hello' else '/list')]
    ch=subprocess.Popen(cmd,cwd=(FLEA_DIR if cand=='gpui' else None),env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
    sid=ch.pid
    time.sleep(5.0)
    t0=time.monotonic(); a=tree(sid); cpu0=sum(x[1] for x in a)/os.sysconf('SC_CLK_TCK'); c0=sum(sum(ctxt(p)) for p,_ in a); n0=len(a)
    time.sleep(60.0)
    b=tree(sid); cpu1=sum(x[1] for x in b)/os.sysconf('SC_CLK_TCK'); c1=sum(sum(ctxt(p)) for p,_ in b); n1=len(b)
    res={'candidate':cand,'idle_seconds':60.0,'procs_start':n0,'procs_end':n1,'cpu_s_delta':round(cpu1-cpu0,3),'ctxt_delta':c1-c0}
    open(out,'w').write(json.dumps(res));
    print(json.dumps(res))
    try: os.killpg(sid,signal.SIGTERM); os.killpg(lab.pid,signal.SIGTERM)
    except Exception: pass
if __name__=='__main__': main()
