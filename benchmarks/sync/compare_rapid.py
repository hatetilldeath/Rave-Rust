"""Compare two complete rapid runs without filtering any samples."""
import argparse
import csv
import json
import math
import statistics
from pathlib import Path
from run_bench import ROOT,SCENARIOS

def q(xs,p):
    return sorted(xs)[math.ceil(len(xs)*p)-1] if xs else None

def details(label):
    d=ROOT/"runs"/label
    report=json.loads((d/"rapid-summary.json").read_text())
    out={"passed":report["passed"],"trials":len(report["trials"]),"scenarios":{}}
    for sc in SCENARIOS:
        out["scenarios"][sc]={}
        for role in ("host","guest"):
            metrics=report["aggregate"][sc][role]
            stale=actionable=0
            fresh=[]
            late=[]
            skipped=[]
            for t in report["trials"]:
                if t["scenario"]!=sc:continue
                path=d/f"{sc}-{t['trial']}"/"rapid-capture.csv"
                with path.open(newline="",encoding="utf-8") as f:
                    rows=[r for r in csv.DictReader(f) if r["role"]==role]
                stale+=sum(r["stale_pending"]=="1" and r["phase"]=="transition" for r in rows)
                actionable+=sum(r["stale_pending"]=="1" and r["phase"]=="transition" and
                                r["last_generation"]==r["generation"] and
                                r["last_revision"]==r["revision"] and r["seeking"]=="0" for r in rows)
                obs=t["roles"][role]["command_observations"]
                skipped += [o["cmd"] for o in obs if o["first_snapshot_ms"] is None]
                late += [o["cmd"] for o,c,n in zip(obs,t["commands"],t["commands"][1:])
                         if o["first_snapshot_ms"] is not None and c["t"]+o["first_snapshot_ms"]>=n["t"]]
                if role=="guest":
                    dt=t["drop_t_ms"]
                    a=next((r for r in rows if int(r["abs_t"])>=dt and r["generation"]=="2"
                            and r["revision"]=="12" and r["snapshot_current"]=="1"),None)
                    fresh.append(int(a["abs_t"])-dt if a else None)
            m=metrics["phases"]
            burst=metrics["burst_settle_ms"]; reconnect=metrics["reconnect_settle_ms"]
            out["scenarios"][sc][role]={"clock":m,
                "burst_settle_ms":burst,"burst_median_ms":statistics.median([x for x in burst if x is not None]),
                "burst_p95_ms":q([x for x in burst if x is not None],.95),
                "reconnect_settle_ms":reconnect,"fresh_after_drop_ms":fresh,
                "stale_pending_transition_samples":stale,
                "actionable_stale_pending_transition_samples":actionable,
                "skipped_intermediate_observations":len(skipped),
                "observed_after_superseded":len(late),
                "server_commit_p95_ms":metrics["commit_latency_p95_ms"]}
    return out

def main():
    p=argparse.ArgumentParser();p.add_argument("baseline");p.add_argument("candidate")
    p.add_argument("--out",type=Path,required=True)
    args=p.parse_args();a,b=details(args.baseline),details(args.candidate)
    failures=[]
    if not b["passed"] or b["trials"]!=9 or a["trials"]!=9:failures.append("incomplete or failed candidate")
    guest_burst_a=[];guest_burst_b=[];reconnect_a=[];reconnect_b=[]
    for sc in SCENARIOS:
        for role in ("host","guest"):
            x,y=a["scenarios"][sc][role],b["scenarios"][sc][role]
            print(sc,role,"steady",x["clock"]["steady"]["p95_ms"],"->",y["clock"]["steady"]["p95_ms"],
                  "transition",x["clock"]["transition"]["p95_ms"],"->",y["clock"]["transition"]["p95_ms"],
                  "burst median",x["burst_median_ms"],"->",y["burst_median_ms"],
                  "actionable stale",x["actionable_stale_pending_transition_samples"],"->",y["actionable_stale_pending_transition_samples"])
            if y["clock"]["transition"]["p95_ms"]>1.10*x["clock"]["transition"]["p95_ms"]:
                failures.append(f"{sc}/{role}: raw transition p95 worse >10%")
            if role=="guest":
                guest_burst_a.extend(x["burst_settle_ms"]);guest_burst_b.extend(y["burst_settle_ms"])
                reconnect_a.extend(x["reconnect_settle_ms"]);reconnect_b.extend(y["reconnect_settle_ms"])
                print(" reconnect raw p95",x["clock"]["reconnect"]["p95_ms"],"->",y["clock"]["reconnect"]["p95_ms"],
                      "fresh",x["fresh_after_drop_ms"],"->",y["fresh_after_drop_ms"],
                      "settle",x["reconnect_settle_ms"],"->",y["reconnect_settle_ms"])
    a_med=statistics.median(x for x in guest_burst_a if x is not None)
    b_med=statistics.median(x for x in guest_burst_b if x is not None)
    ra=statistics.median(x for x in reconnect_a if x is not None)
    rb=statistics.median(x for x in reconnect_b if x is not None)
    # Fixed comparative guard: improve reconnect median, no >100ms
    # degradation of guest latest-burst median, and all absolute gates pass.
    if b_med>a_med+100:failures.append("guest latest-burst settle median regressed >100 ms")
    if rb>=ra:failures.append("guest reconnect median did not improve")
    report={"passed":not failures,"failures":failures,"baseline":a,"candidate":b,
            "guest_burst_median_ms":[a_med,b_med],"guest_reconnect_median_ms":[ra,rb]}
    args.out.write_text(json.dumps(report,indent=2),encoding="utf-8")
    print("comparative gate",not failures,failures,"burst median",a_med,b_med,"reconnect median",ra,rb)
    return 0 if not failures else 2

if __name__=="__main__":
    raise SystemExit(main())

