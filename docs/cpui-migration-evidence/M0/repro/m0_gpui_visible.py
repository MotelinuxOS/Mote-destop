#!/usr/bin/env python3
import json,os,re,subprocess,time,signal
HOME=os.path.expanduser("~"); FD=HOME+"/.local/share/flea-test/probe/flea-0.5.1-linux-x86_64"; FLEA=FD+"/flea"
RT="/run/user/1000"; log="/tmp/m0-bench/visible-labwc.log"
env_l=dict(os.environ); env_l.update({"WLR_BACKENDS":"x11","WLR_RENDERER":"pixman","DISPLAY":":0","XAUTHORITY":HOME+"/.Xauthority","XDG_RUNTIME_DIR":RT})
lf=open(log,"wb"); lab=subprocess.Popen(["/usr/bin/labwc","-d"],stdout=lf,stderr=subprocess.STDOUT,env=env_l,start_new_session=True)
wl=None
for _ in range(100):
    time.sleep(0.05); m=re.search(r"WAYLAND_DISPLAY=(\S+)",open(log,'rb').read().decode('utf-8','replace'))
    if m: wl=m.group(1); break
env=dict(os.environ); env.update({"WAYLAND_DISPLAY":wl,"XDG_RUNTIME_DIR":RT,"XDG_SESSION_TYPE":"wayland"})
ch=subprocess.Popen([FLEA,"--gui","/tmp/m0-samples/normal"],cwd=FD,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
time.sleep(3.0)
# find socket and call IPC via the flea binary
socks=[]
try:
    p=RT+"/flea-ipc"; socks=os.listdir(p); print("sockets",socks)
except Exception as e: print(e)
outs={}
for fn in ["path","total","cursor","selectionCount","ready"]:
    r=subprocess.run([FLEA,"ipc","--any","call","flea",fn],env=env,capture_output=True,text=True,timeout=10)
    outs[fn]={"rc":r.returncode,"out":r.stdout.strip(),"err":r.stderr.strip()[:200]}
print(json.dumps(outs,ensure_ascii=False))
open("/tmp/m0-gpui-visible.json","w").write(json.dumps({"wayland_display":wl,"ipc":outs},ensure_ascii=False,indent=1))
# screenshot whole X root with xwd
try:
    subprocess.run(["xwd","-root","-display",":0","-out","/tmp/m0-gpui-visible.xwd"],timeout=15)
    print("xwd",os.path.getsize("/tmp/m0-gpui-visible.xwd"))
except Exception as e: print(e)
try: os.killpg(ch.pid,signal.SIGTERM); os.killpg(lab.pid,signal.SIGTERM)
except: pass
