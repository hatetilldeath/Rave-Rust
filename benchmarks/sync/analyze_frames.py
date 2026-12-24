
import csv,json,statistics,math,sys
from pathlib import Path
from PIL import Image
ROOT=Path(__file__).resolve().parent
sys.path.insert(0,str(ROOT/'toolkit'))
from verify_fixture import decode

def percentile(a,p): return sorted(a)[math.ceil(len(a)*p)-1] if a else None

def captures(folder,role):
 valid=[];invalid=[]
 fast=folder/f'{role}-fast-frames.csv'
 if fast.is_file():
  with fast.open(encoding='utf-8') as f:
   for i,r in enumerate(csv.DictReader(f)):
    start=int(r['start_ms']);end=int(r['end_ms']);frame=int(r['frame_id']);method=int(r['method'])
    if 0<=frame<900 and 0<start<=end:
     valid.append(dict(file=f'{role}-{i:03}',start_ms=start,end_ms=end,mid_ms=(start+end)/2,duration_ms=end-start,frame_id=frame,method=method))
    else:invalid.append(dict(file=f'{role}-{i:03}',reason='invalid fitted video stripe or capture'))
  return valid,invalid
 with (folder/f'{role}-frames.csv').open(encoding='utf-8') as f:
  for r in csv.DictReader(f):
   try:
    w,h,fw,fh=map(int,[r['view_w'],r['view_h'],r['fit_w'],r['fit_h']]);left=(w-fw)//2;top=80+(h-fh)//2;im=Image.open(folder/r['file']).convert('L');assert left>=0 and top>=0 and left+fw<=im.width and top+fh<=im.height
    frame=decode(im.crop((left,top,left+fw,top+fh)).tobytes(),fw,fh)
    if not 0<=frame<900:raise ValueError('frame id outside original fixture')
    start=int(r['start_ms']);end=int(r['end_ms']);assert end>=start
    valid.append({'file':r['file'],'start_ms':start,'end_ms':end,'mid_ms':(start+end)/2,'duration_ms':end-start,'frame_id':frame})
   except Exception as e:invalid.append({'file':r['file'],'reason':str(e)})
 return valid,invalid

def main():
 folder=Path(sys.argv[1]).resolve();h,hi=captures(folder,'host');g,gi=captures(folder,'guest');pairs=[];used=set()
 for a in h:
  candidates=[b for b in g if b['file'] not in used]
  if not candidates:break
  b=min(candidates,key=lambda x:abs(x['mid_ms']-a['mid_ms']));mid=abs(a['mid_ms']-b['mid_ms']);worst=mid+(a['duration_ms']+b['duration_ms'])/2+2.0  # conservative 1ms timestamp quantization each
  if mid>150:continue
  used.add(b['file']);pairs.append({'host':a,'guest':b,'midpoint_skew_ms':mid,'worstcase_capture_skew_ms':worst,'frame_error_ms':abs(a['frame_id']-b['frame_id'])*1000/30,'strict_pair':worst<=16.7})
 strict=[p['frame_error_ms'] for p in pairs if p['strict_pair']];relaxed=[p['frame_error_ms'] for p in pairs if p['midpoint_skew_ms']<=16.7]
 out={'method':'PrintWindow own test window, exact crop, two 28-bit stripes; physical monitor scanout not measured. Clock test run separate.', 'valid_host_captures':len(h),'valid_guest_captures':len(g),'invalid_host':hi,'invalid_guest':gi,'host_duration_median_ms':statistics.median([x['duration_ms'] for x in h]) if h else None,'guest_duration_median_ms':statistics.median([x['duration_ms'] for x in g]) if g else None,'strict_pairs':len(strict),'strict_pair_coverage':len(strict)/max(1,max(len(h)+len(hi),len(g)+len(gi))),'strict_p95_ms':percentile(strict,.95),'midpoint_only_pairs':len(relaxed),'midpoint_only_p95_ms':percentile(relaxed,.95),'pairs':pairs}
 (folder/'frame-report.json').write_text(json.dumps(out,indent=2),encoding='utf-8');print(json.dumps({k:v for k,v in out.items() if k!='pairs'},indent=2));return 0
if __name__=='__main__':sys.exit(main())
