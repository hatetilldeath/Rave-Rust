
import argparse,bisect,csv,json,os,socket,subprocess,time,sys,statistics
from pathlib import Path
ROOT=Path(__file__).resolve().parent
TOOL=ROOT/'toolkit'
FIXTURE=TOOL/'sync-frame-fixture-30fps.mp4'
SCENARIOS=['direct','delay-drop','http-range']
FIELDS=(TOOL/'capture-header.csv').read_text(encoding='utf-8').strip().split(',')+['guest_snapshot_target_ms','raw_host_reference_ms','host_reference_age_ms','player_play','room_play','snapshot_age_ms','seek_age_ms','rate_tracked','connected']
CREATE_NO_WINDOW=getattr(subprocess,'CREATE_NO_WINDOW',0)
def port(host='127.0.0.1'):
 with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as s:s.bind((host,0));return s.getsockname()[1]
def wait_for(cond,proc,timeout,reason):
 until=time.monotonic()+timeout
 while time.monotonic()<until:
  if cond():return
  if proc.poll() is not None:raise RuntimeError(f'{reason}: process exited ({proc.returncode})')
  time.sleep(.05)
 raise RuntimeError(reason)
def run_trial(exe,base,scenario,i,frames=False,fast_frames=False,rapid=False):
 d=base/f'{scenario}-{i:02d}';d.mkdir();procs=[];files=[];inv=d/'ephemeral-invites.txt';ginv=d/'ephemeral-guest.txt'
 def launch(name,args):
  out=(d/f'{name}.stdout').open('wb');err=(d/f'{name}.stderr').open('wb');files.extend([out,err]);env=os.environ.copy();env.pop("RAVE_SYNC_BENCH_FRAMES",None);env.pop("RAVE_SYNC_BENCH_FAST_FRAMES",None);env.pop("RAVE_SYNC_BENCH_RAPID",None)
  if rapid:env["RAVE_SYNC_BENCH_RAPID"]="1"
  if frames and name in ("host","guest"):env["RAVE_SYNC_BENCH_FRAMES"]="1"
  if fast_frames and name in ("host","guest"):env["RAVE_SYNC_BENCH_FAST_FRAMES"]="1"
  p=subprocess.Popen([str(exe),*map(str,args)],cwd=ROOT,stdout=out,stderr=err,creationflags=CREATE_NO_WINDOW,env=env);procs.append(p);return p
 try:
  server_port=port();sv=launch('server',['--test-server',f'127.0.0.1:{server_port}',inv]);wait_for(lambda:inv.is_file() and len(inv.read_text(encoding='utf-8').splitlines())==2,sv,8,'server invitation readiness')
  media=FIXTURE
  if scenario=='http-range':
   mp=port();ms=launch('media',['--test-media',f'127.0.0.1:{mp}',FIXTURE]);wait_for(lambda:'media test ready' in (d/'media.stdout').read_text(encoding='utf-8',errors='replace'),ms,5,'media ready');media=f'http://127.0.0.1:{mp}/sample.mp4'
  guest_inv=inv
  if scenario=='delay-drop':
   pp=port('127.0.0.2');proxy=launch('proxy',['--test-proxy',f'127.0.0.2:{pp}',f'127.0.0.1:{server_port}',40,20,14000]);wait_for(lambda:'netlab ready' in (d/'proxy.stdout').read_text(encoding='utf-8',errors='replace'),proxy,5,'proxy ready');lines=inv.read_text(encoding='utf-8').splitlines();old=f'rave-rust://join/127.0.0.1:{server_port}/';assert old in lines[1];lines[1]=lines[1].replace(old,f'rave-rust://join/127.0.0.2:{pp}/',1);ginv.write_text('\n'.join(lines)+'\n',encoding='utf-8');guest_inv=ginv
  h=launch('host',['--bench-session','host',inv,media,d,scenario]);time.sleep(.7);g=launch('guest',['--bench-session','guest',guest_inv,media,d,scenario]);deadline=time.monotonic()+51
  while time.monotonic()<deadline and (h.poll() is None or g.poll() is None):
   if (h.poll() not in (None,0)) or (g.poll() not in (None,0)):break
   time.sleep(.1)
  if h.poll()!=0 or g.poll()!=0:raise RuntimeError(f'host exit={h.poll()} guest exit={g.poll()}')
  if rapid:
   from rapid_bench import analyze_trial
   return analyze_trial(d,scenario,f'{i:02d}')
  rows,events=merge_trial(d,scenario,f'{i:02d}')
  print(f'{base.name} {scenario} trial={i} PASS states/ACK/identity; samples={len(rows)}; events={len(events)}',flush=True)
  return rows
 finally:
  for proc in procs:
   if proc.poll() is None:proc.terminate()
  for proc in procs:
   try:proc.wait(timeout=3)
   except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=3)
  for f in files:f.close()
  for secretfile in [inv,ginv]:
   if secretfile.exists():secretfile.unlink()
def read_csv(file):
 with file.open(encoding='utf-8',newline='') as fp:return list(csv.DictReader(fp))
def merge_trial(d,scenario,trial):
 h=read_csv(d/'host-raw.csv');g=read_csv(d/'guest-raw.csv');events=read_csv(d/'host-events.csv');anchor=int((d/'anchor.txt').read_text());assert len(events)==4
 if scenario=='delay-drop':
  times=[int(x.split()[1]) for x in (d/'proxy.stdout').read_text(encoding='utf-8').splitlines() if x.startswith('BENCH_DROP ')];assert len(times)==1
  events.append(dict(event='reconnect',t_ms=str(times[0]),revision='2',requested_ms='',play=''))
 else:
  reconnect=read_csv(d/'guest-events.csv');assert len(reconnect)==1;events.extend(reconnect)
 events.sort(key=lambda e:int(e['t_ms']));assert set(e['event'] for e in events)==set(['play','pause','seek','resume','reconnect']);start=int(events[0]['t_ms']);assert events[0]['event']=='play'
 for e in events:e['t']=int(e['t_ms']);e['window']=3000 if e['event']=='reconnect' else 2300
 for e,n in zip(events,events[1:]):
  if e['t']+e['window']>n['t']:raise RuntimeError(f'overlapping scheduled event windows {e["event"]} and {n["event"]}; retain raw sample, no silent exclusion')
 htimes=[int(x['t_ms']) for x in h]
 out=[]
 for x in g:
  t=int(x['t_ms']);elapsed=t-start
  if t<start or t>=anchor+28000:continue
  ev=next((e for e in events if e['t']<=t<e['t']+e['window']),None);phase='steady' if ev is None else 'reconnect' if ev['event']=='reconnect' else 'transition'
  index=bisect.bisect_right(htimes,t)-1;hs=h[index] if index>=0 else None;reference='';age=''
  if hs and hs['target_ms'] and 0<=t-int(hs['t_ms'])<=150:
   age=t-int(hs['t_ms']);reference=min(30000,int(hs['target_ms'])+(age if hs['room_play']=='1' else 0));
  raw_reference=reference
  # Convergence needs the committed revision, and reconnect needs a fresh epoch.
  # Keep raw reference alongside gated reference for unfiltered transition clock stats.
  if ev and (not hs or not hs['revision'] or int(hs['revision'])<int(ev['revision']) or not x['revision'] or int(x['revision'])<int(ev['revision']) or (ev['event']=='reconnect' and int(x['generation'])<2)):
   reference=''
  out.append(dict(scenario=scenario,trial=trial,t_ms=elapsed,phase=phase,event_id=ev['event'] if ev else '',event_kind=ev['event'] if ev else '',event_t_ms=ev['t']-start if ev else '',reference_ms=reference,player_ms=x['player_ms'],generation=x['generation'],revision=x['revision'],seeking=x['seeking'],rtt_ms=x['rtt_ms'],rate_requested='',rate_actual=x['rate_actual'],rate_ok='',host_frame='',guest_frame='',fps='',frame_capture_skew_ms='',guest_snapshot_target_ms=x['target_ms'],raw_host_reference_ms=raw_reference,host_reference_age_ms=age,player_play=x['player_play'],room_play=x['room_play'],snapshot_age_ms=x['snapshot_age_ms'],seek_age_ms=x['seek_age_ms'],rate_tracked=x['rate_tracked'],connected=x['connected']))
 if not out:raise RuntimeError('no synchronized rows')
 with (d/'capture.csv').open('w',encoding='utf-8',newline='') as f:w=csv.DictWriter(f,fieldnames=FIELDS);w.writeheader();w.writerows(out)
 return out,events
def main():
 ap=argparse.ArgumentParser();ap.add_argument('exe',type=Path);ap.add_argument('label');ap.add_argument('--trials',type=int,default=3);ap.add_argument('--scenario',choices=SCENARIOS,action='append');ap.add_argument('--frames',action='store_true');ap.add_argument('--fast-frames',action='store_true');args=ap.parse_args();assert 1<=args.trials<=10 and args.label.isalnum()
 exe=args.exe.resolve(strict=True);base=ROOT/"runs"/args.label;base.parent.mkdir(exist_ok=True);base.mkdir();summary=[];failures=[]
 for scenario in args.scenario or SCENARIOS:
  for i in range(1,args.trials+1):
   try:summary.extend(run_trial(exe,base,scenario,i,args.frames,args.fast_frames))
   except Exception as e:
    print(f'{args.label} {scenario} trial={i} FAILED: {e}',flush=True);failures.append([scenario,i,str(e)])
  print(f'{args.label} completed {scenario}',flush=True)
 if summary:
  f=base/'capture.csv';
  with f.open('w',encoding='utf-8',newline='') as fp:w=csv.DictWriter(fp,fieldnames=FIELDS);w.writeheader();w.writerows(summary)
  ret=subprocess.run([sys.executable,str(TOOL/'sync_bench.py'),'analyze',str(f),'--json',str(base/'report.json')]);print(f'Analyzer exit={ret.returncode}; 0=gate passed, 2=gate failed',flush=True)
 (base/'harness-failures.json').write_text(json.dumps(failures,ensure_ascii=False,indent=2),encoding='utf-8')
 return 1 if failures or not summary else ret.returncode
if __name__=='__main__':sys.exit(main())
