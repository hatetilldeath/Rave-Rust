
"""Secondary aligned host-player versus guest-player clock comparison, not frame evidence."""
import argparse,bisect,csv,json,math
from pathlib import Path

def q(xs,p):return sorted(xs)[math.ceil(len(xs)*p)-1] if xs else None

def compare(base):
 result={}
 for scenario in ('direct','delay-drop','http-range'):
  errors=[];count=0;age=[];missing=0
  for d in sorted(base.glob(f'{scenario}-*')):
   if not (d/'capture.csv').exists():continue
   host=list(csv.DictReader((d/'host-raw.csv').open(encoding='utf-8',newline='')));selected=list(csv.DictReader((d/'capture.csv').open(encoding='utf-8',newline='')))
   first=int(next(csv.DictReader((d/'host-events.csv').open(encoding='utf-8',newline='')))['t_ms']);ht=[int(r['t_ms']) for r in host]
   for s in selected:
    if s['phase']!='steady':continue
    count+=1;t=first+int(s['t_ms']);i=bisect.bisect_right(ht,t)-1
    if i<0:missing+=1;continue
    h=host[i];dt=t-int(h['t_ms'])
    if dt>150 or h['seeking']=='1' or not h['revision'] or not s['revision'] or h['revision']!=s['revision'] or not h['rate_actual']:
     missing+=1;continue
    player=int(h['player_ms'])+(dt*float(h['rate_actual']) if h['player_play']=='1' else 0)
    errors.append(abs(int(s['player_ms'])-player));age.append(dt)
  result[scenario]={'steady_rows':count,'paired_interpolated_clocks':len(errors),'missing':missing,'p50_ms':q(errors,.5),'p95_ms':q(errors,.95),'max_ms':max(errors,default=None),'host_sample_age_p95_ms':q(age,.95)}
 return result

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('folders',nargs='+',type=Path);p.add_argument('--out',type=Path);a=p.parse_args();out={f.name:compare(f) for f in a.folders};text=json.dumps(out,indent=2);print(text)
 if a.out:
  with a.out.open('x',encoding='utf-8') as fp:fp.write(text+'\n')
 return 0
if __name__=='__main__':raise SystemExit(main())
