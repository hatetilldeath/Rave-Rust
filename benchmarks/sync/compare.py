
import csv,json,math,statistics,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parent
def q(xs,p):return sorted(xs)[math.ceil(len(xs)*p)-1] if xs else None
def metrics(rows):
 result={}
 for sc in sorted(set(x['scenario'] for x in rows)):
  group=[x for x in rows if x['scenario']==sc];out={}
  for phase in ('steady','transition','reconnect'):
   a=[r for r in group if r['phase']==phase];errors=[abs(int(r['player_ms'])-int(r['raw_host_reference_ms'])) for r in a if r['raw_host_reference_ms']];signed=[int(r['player_ms'])-int(r['raw_host_reference_ms']) for r in a if r['raw_host_reference_ms']];targets=[abs(int(r['guest_snapshot_target_ms'])-int(r['raw_host_reference_ms'])) for r in a if r['guest_snapshot_target_ms'] and r['raw_host_reference_ms']];mismatch=[r for r in a if r['rate_actual'] and abs(float(r['rate_actual'])-float(r['rate_tracked']))>.015];nonunit=[r for r in a if r['rate_actual'] and abs(float(r['rate_actual'])-1)>.015];seeks=0
   for t in sorted(set(r['trial'] for r in group)):
    prev=None
    for r in (r for r in group if r['trial']==t):
     age=int(r['seek_age_ms']);
     if prev is not None and age+20<prev and r['phase']==phase:seeks+=1
     prev=age
   out[phase]={'rows':len(a),'raw_pairs':len(errors),'p50_ms':q(errors,.5),'p95_ms':q(errors,.95),'p99_ms':q(errors,.99),'max_ms':max(errors,default=None),'signed_median_ms':statistics.median(signed) if signed else None,'guest_ref_vs_host_p95_ms':q(targets,.95),'seeking_samples':sum(r['seeking']=='1' for r in a),'hard_seek_resets':seeks,'rate_actual_nonunit_samples':len(nonunit),'rate_actual_cache_divergence_samples':len(mismatch)}
  result[sc]=out
 return result
out={}
for label in sys.argv[1:] or ('baseline','candidate'):
 d=ROOT/"runs"/label;report=json.loads((d/'report.json').read_text(encoding='utf-8'));rows=list(csv.DictReader((d/'capture.csv').open(encoding='utf-8',newline='')));data=metrics(rows);result={'rows':len(rows),'gate_passed':report['passed'],'gate_failures':report['failures'],'scenarios':data,'trial_clock':{k:v['trial_clock'] for k,v in report['scenarios'].items()},'event_convergence':{k:{'samples':len(a),'converged_count':sum(x['clock_convergence_ms'] is not None for x in a),'p95_ms_of_converged':q([x['clock_convergence_ms'] for x in a if x['clock_convergence_ms'] is not None],.95),'passed_count':sum(x['clock_convergence_ms'] is not None and x['clock_convergence_ms']<=x['limit_ms'] for x in a)} for k in ('play','seek','pause','resume','reconnect') for a in [[x for x in report['events'] if x['kind']==k]]}};out[label]=result
 print(label,'rows',len(rows),'gate',report['passed']);
 for scenario,m in data.items():print(scenario,'steady',m['steady'],'transition',m['transition']['p95_ms'],'reconnect',m['reconnect']['p95_ms']);
 print('events',result['event_convergence'])
(ROOT/'runs'/'comparison.json').write_text(json.dumps(out,indent=2),encoding='utf-8')
