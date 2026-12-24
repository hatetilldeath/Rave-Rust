"""Additional actual-mode/freshness gate for original long SyncBench capture."""
import argparse
import csv
import json
import math
from collections import defaultdict
from pathlib import Path

LIMIT=150
HOLD=400
MAX_GAP=150

def percentile(xs,p):
    return sorted(xs)[math.ceil(len(xs)*p)-1] if xs else None

def qualifies(r):
    return (r["reference_ms"] and abs(int(r["reference_ms"])-int(r["player_ms"]))<=LIMIT
            and r["connected"]=="1" and r["seeking"]=="0"
            and r["player_play"]==r["room_play"]==("0" if r["event_kind"]=="pause" else "1")
            and r["snapshot_age_ms"] and int(r["snapshot_age_ms"])<=500)

def analyze(path):
    grouped=defaultdict(list)
    with path.open(newline="",encoding="utf-8") as f:
        for r in csv.DictReader(f):
            grouped[(r["scenario"],r["trial"])].append(r)
    reports=[]; failures=[]
    for (scenario,trial), rows in grouped.items():
        events=defaultdict(list)
        steady=[abs(int(r["player_ms"])-int(r["raw_host_reference_ms"])) for r in rows
                if r["phase"]=="steady" and r["raw_host_reference_ms"]]
        steady_rows=[r for r in rows if r["phase"]=="steady"]
        if len(steady)<60 or len(steady)!=len(steady_rows) or percentile(steady,.95)>LIMIT:
            failures.append(f"{scenario}/{trial}: full steady clock gate")
        for r in rows:
            if r["phase"]!="steady":
                events[r["event_id"]].append(r)
        if set(events)!={"play","pause","seek","resume","reconnect"}:
            failures.append(f"{scenario}/{trial}: missing event")
        for kind, ev in events.items():
            first=prev=None; convergence=None
            event_t=int(ev[0]["event_t_ms"])
            for r in ev:
                t=int(r["t_ms"])
                if not qualifies(r):
                    first=prev=None
                    continue
                if first is None or t-prev>MAX_GAP:
                    first=t
                prev=t
                if t-first>=HOLD:
                    convergence=first-event_t; break
            cap=2500 if kind=="reconnect" else 1500
            report={"scenario":scenario,"trial":trial,"kind":kind,"settle_ms":convergence,
                    "limit_ms":cap,"steady_p95_ms":percentile(steady,.95)}
            reports.append(report)
            if convergence is None or convergence>cap:
                failures.append(f"{scenario}/{trial}/{kind}: strict settle gate")
    if not grouped:failures.append("no trials")
    return {"passed":not failures,"failures":failures,"events":reports,"trials":len(grouped)}

def main():
    p=argparse.ArgumentParser();p.add_argument("capture",type=Path);p.add_argument("--json",type=Path)
    a=p.parse_args();out=analyze(a.capture)
    if a.json: a.json.write_text(json.dumps(out,indent=2),encoding="utf-8")
    print("Strict long gate",out["passed"],"trials",out["trials"],"events",
          len(out["events"]),"failures",out["failures"])
    for kind in ("play","seek","pause","resume","reconnect"):
        vals=[x["settle_ms"] for x in out["events"] if x["kind"]==kind and x["settle_ms"] is not None]
        print(kind,"p95",percentile(vals,.95),"n",len(vals))
    return 0 if out["passed"] else 2
if __name__=="__main__":
    raise SystemExit(main())

