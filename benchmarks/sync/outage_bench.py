"""Sustained 3.6-second refusal of new local TLS connections.
Real own-server/clients, no decoded traffic, no external network.
The last seven rapid commands commit on the host while the viewer is offline.
"""
import argparse,bisect,csv,json,os,socket,subprocess,sys,threading,time
from pathlib import Path
from run_bench import ROOT,FIXTURE,CREATE_NO_WINDOW,port,read_csv,wait_for
from rapid_bench import settle

def now_ms():return time.perf_counter_ns()//1_000_000

def until(t):
    while now_ms()<t:time.sleep(min(.02,max(.001,(t-now_ms())/1000)))

class Gate:
    def __init__(self, target):
        assert target[0]=="127.0.0.1"
        self.target=target
        self.listener=socket.socket()
        self.listener.bind(("127.0.0.2",0));self.listener.listen(8);self.listener.settimeout(.2)
        self.listen_port=self.listener.getsockname()[1]
        self.lock=threading.Lock();self.pairs=set();self.blocked=False
        self.stop=threading.Event();self.refused=0
        self.thread=threading.Thread(target=self.accept,daemon=True);self.thread.start()
    @staticmethod
    def close_socket(s):
        try:s.shutdown(socket.SHUT_RDWR)
        except OSError:pass
        s.close()
    def close_pair(self,pair):
        with self.lock:self.pairs.discard(pair)
        for s in pair:self.close_socket(s)
    def flow(self,pair,index):
        try:
            src,dst=pair[index],pair[1-index]
            while not self.stop.is_set():
                b=src.recv(16384)
                if not b:break
                dst.sendall(b)
        except OSError:pass
        finally:self.close_pair(pair)
    def accept(self):
        while not self.stop.is_set():
            try:client,_=self.listener.accept()
            except (socket.timeout,OSError):continue
            with self.lock:blocked=self.blocked or self.stop.is_set()
            if blocked:
                with self.lock:self.refused+=1
                self.close_socket(client);continue
            try:server=socket.create_connection(self.target,timeout=1)
            except OSError:self.close_socket(client);continue
            server.settimeout(None)
            pair=(client,server)
            with self.lock:
                if self.blocked or self.stop.is_set():
                    self.refused+=1
                    accepted=False
                else:
                    self.pairs.add(pair);accepted=True
            if not accepted:
                for s in pair:self.close_socket(s)
                continue
            for j in range(2):
                threading.Thread(target=self.flow,args=(pair,j),daemon=True).start()
    def outage(self):
        with self.lock:
            self.blocked=True;pairs=list(self.pairs)
            stamp=now_ms()
        for pair in pairs:self.close_pair(pair)
        return stamp
    def restore(self):
        with self.lock:self.blocked=False;return now_ms()
    def close(self):
        self.stop.set()
        self.listener.close()
        with self.lock:pairs=list(self.pairs)
        for pair in pairs:self.close_pair(pair)
        self.thread.join(timeout=1)

def analyze(folder,drop,restore,refused):
    e=read_csv(folder/"host-events.csv")
    c=[]
    for x in (folder/"server.stdout").read_text().splitlines():
        if x.startswith("BENCH_COMMIT "):
            t,rev,pos,play,dur=map(int,x.split(" ",1)[1].split(","))
            c.append({"t":t,"rev":rev,"pos":pos,"play":play,"dur":dur})
    if len(e)!=19 or [r["rev"] for r in c]!=list(range(1,20)):
        raise RuntimeError("not all 19 commands were committed")
    for i,r in enumerate(c):
        if (r["pos"],r["play"])!=(int(e[i]["requested_ms"]),int(e[i]["play"])):
            raise RuntimeError("command/commit mismatch")
    if not all(drop<=r["t"]<restore for r in c[12:]):
        raise RuntimeError("final burst did not commit entirely during outage")
    times=[r["t"] for r in c]
    rows=[];last=None
    for raw in read_csv(folder/"guest-raw.csv"):
        t=int(raw["t_ms"])
        if t<drop:continue
        if last is not None and t<=last:raise RuntimeError("clock regression")
        last=t
        r=c[bisect.bisect_right(times,t)-1]
        target=min(r["dur"],r["pos"]+(t-r["t"] if r["play"] else 0))
        rows.append({**raw,"abs_t":t,"auth_rev":r["rev"],"auth_play":r["play"],
            "auth_target":target,"clock_error":abs(int(raw["player_ms"])-target)})
    recovery=[r for r in rows if r["abs_t"]>=restore and r["connected"]=="1"
              and int(r["generation"])>=2 and r["revision"]=="19"
              and r["snapshot_age_ms"] and int(r["snapshot_age_ms"])<=500]
    outage=[r for r in rows if drop+250<=r["abs_t"]<restore]
    latest=settle(rows,restore,restore+4000,19,2)
    failures=[]
    if not outage or any(r["player_play"]=="1" for r in outage):failures.append("viewer did not remain paused in sustained outage")
    if any(r["revision"]!="" and r["connected"]=="1" for r in outage):failures.append("fresh connected snapshot during refusal")
    if not recovery:failures.append("missing fresh latest revision after restore")
    if latest is None or latest>3500:failures.append("final revision did not settle within recovery limit")
    if refused<1:failures.append("no reconnect attempts refused")
    result={"passed":not failures,"failures":failures,"drop_qpc":drop,"restore_qpc":restore,
        "outage_ms":restore-drop,"refused_connections":refused,"outage_samples_after_grace":len(outage),
        "host_commits_during_outage":len(c[12:]),"first_fresh_latest_ms":None if not recovery else recovery[0]["abs_t"]-restore,
        "latest_settle_ms":latest,"final_revision":19}
    with (folder/"outage-capture.csv").open("w",newline="",encoding="utf-8") as f:
        w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
    (folder/"outage-report.json").write_text(json.dumps(result,indent=2),encoding="utf-8")
    return result

def main():
    p=argparse.ArgumentParser();p.add_argument("exe",type=Path);p.add_argument("label")
    args=p.parse_args();assert args.label.isalnum()
    folder=ROOT/"runs"/args.label;folder.mkdir(parents=True)
    exe=args.exe.resolve(strict=True);ps=[];files=[];gate=None
    inv=folder/"ephemeral-invites.txt";ginv=folder/"ephemeral-guest.txt"
    def launch(name,argv):
        out=(folder/f"{name}.stdout").open("wb");err=(folder/f"{name}.stderr").open("wb");files.extend([out,err])
        env=os.environ.copy();env["RAVE_SYNC_BENCH_RAPID"]="1"
        env.pop("RAVE_SYNC_BENCH_FRAMES",None);env.pop("RAVE_SYNC_BENCH_FAST_FRAMES",None)
        proc=subprocess.Popen([str(exe),*map(str,argv)],cwd=ROOT,stdout=out,stderr=err,env=env,creationflags=CREATE_NO_WINDOW)
        ps.append(proc);return proc
    try:
        sp=port();sv=launch("server",["--test-server",f"127.0.0.1:{sp}",inv])
        wait_for(lambda:inv.is_file() and len(inv.read_text().splitlines())==2,sv,8,"server readiness")
        gate=Gate(("127.0.0.1",sp))
        lines=inv.read_text().splitlines();old=f"rave-rust://join/127.0.0.1:{sp}/"
        assert old in lines[1]
        lines[1]=lines[1].replace(old,f"rave-rust://join/127.0.0.2:{gate.listen_port}/",1)
        ginv.write_text("\n".join(lines)+"\n",encoding="utf-8")
        h=launch("host",["--bench-session","host",inv,FIXTURE,folder,"delay-drop"])
        time.sleep(.7)
        g=launch("guest",["--bench-session","guest",ginv,FIXTURE,folder,"delay-drop"])
        anchorfile=folder/"anchor.txt"
        wait_for(lambda:anchorfile.is_file() and anchorfile.read_text().strip().isdigit(),g,15,"anchor readiness")
        anchor=int(anchorfile.read_text())
        if not 0 < anchor-now_ms() < 2000:raise RuntimeError("Python/Rust QPC anchor not comparable")
        until(anchor+16_600);drop=gate.outage()
        until(anchor+20_200);restore=gate.restore()
        deadline=time.monotonic()+20
        while time.monotonic()<deadline and (h.poll() is None or g.poll() is None):
            if h.poll() not in (None,0) or g.poll() not in (None,0):break
            time.sleep(.1)
        if h.poll()!=0 or g.poll()!=0:raise RuntimeError(f"host={h.poll()} guest={g.poll()}")
        result=analyze(folder,drop,restore,gate.refused)
        print(args.label,json.dumps(result),flush=True)
        return 0 if result["passed"] else 2
    finally:
        if gate:gate.close()
        for p in ps:
            if p.poll() is None:p.terminate()
        for p in ps:
            try:p.wait(timeout=3)
            except subprocess.TimeoutExpired:p.kill();p.wait(timeout=3)
        for f in files:f.close()
        for secret in (inv,ginv):
            if secret.exists():secret.unlink()
if __name__=="__main__":
    raise SystemExit(main())

