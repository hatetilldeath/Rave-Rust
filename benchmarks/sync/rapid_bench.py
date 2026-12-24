"""Opt-in rapid-control benchmark of our own independent loopback client.
Same silent fixture, QPC and runner as run_bench.py. No protected content.
"""
import argparse
import bisect
import csv
import json
import math
import statistics
import sys
from pathlib import Path

from run_bench import ROOT, SCENARIOS, read_csv, run_trial

BURSTS = ((1, 8), (9, 12), (13, 19))
DURATION_MS = 28_000
STEADY_LIMIT = 150
FRESH_MS = 500
HOLD_MS = 400
SAMPLE_GAP_MAX = 150
BURST_WINDOW_MS = 2300
RECONNECT_WINDOW_MS = 3000
BURST_SETTLE_LIMIT = 1800
RECONNECT_SETTLE_LIMIT = 2400


def q(xs, p):
    return sorted(xs)[math.ceil(len(xs) * p) - 1] if xs else None


def i(row, key):
    return None if row.get(key) in ("", None) else int(row[key])


def settle(rows, begin, end, rev, generation):
    """First 400ms contiguous qualifying span, without hiding missing samples."""
    first = previous = None
    for r in rows:
        t = r["abs_t"]
        if t < begin:
            continue
        if t >= end:
            break
        good = (r["auth_rev"] == rev
                and r["clock_error"] <= STEADY_LIMIT
                and i(r, "revision") == rev
                and i(r, "generation") >= generation
                and r["connected"] == "1"
                and r["room_play"] == str(r["auth_play"])
                and r["player_play"] == str(r["auth_play"])
                and r["seeking"] == "0"
                and i(r, "snapshot_age_ms") is not None
                and i(r, "snapshot_age_ms") <= FRESH_MS)
        if not good:
            first = previous = None
            continue
        if first is None or t - previous > SAMPLE_GAP_MAX:
            first = t
        previous = t
        if t - first >= HOLD_MS:
            return first - begin
    return None


def phase_stats(rows):
    result = {}
    for phase in ("transition", "steady", "reconnect"):
        selected = [r for r in rows if r["phase"] == phase]
        errors = [r["clock_error"] for r in selected]
        stale = [r for r in selected if r["stale_pending"]]
        valid_targets = [abs(int(r["target_ms"]) - r["auth_target"]) for r in selected
                         if r["target_ms"] and i(r, "revision") == r["auth_rev"]]
        mismatches = [r for r in selected if r["rate_actual"] and
                      abs(float(r["rate_actual"]) - float(r["rate_tracked"])) > .015]
        result[phase] = {
            "n": len(errors), "p50_ms": q(errors, .5), "p95_ms": q(errors, .95),
            "p99_ms": q(errors, .99), "max_ms": max(errors, default=None),
            "player_play_mismatch": sum(r["player_play"] != str(r["auth_play"]) for r in selected),
            "snapshot_stale_or_other_rev": sum(not r["snapshot_current"] for r in selected),
            "seeking_samples": sum(r["seeking"] == "1" for r in selected),
            "stale_pending_samples": len(stale),
            "stale_pending_age_max_ms": max((i(r, "pending_age_ms") or 0 for r in stale), default=0),
            "matching_revision_ref_p95_ms": q(valid_targets, .95),
            "rate_cache_mismatch_samples": len(mismatches),
            "hard_seek_observed_resets": sum(r["seek_reset"] for r in selected),
        }
    return result


def analyze_trial(d, scenario, trial):
    anchor = int((d / "anchor.txt").read_text())
    events = read_csv(d / "host-events.csv")
    if len(events) != 19 or [int(e["revision"]) for e in events] != list(range(1, 20)):
        raise ValueError("missing, duplicate or unordered host intents")
    commits = []
    for line in (d / "server.stdout").read_text(encoding="utf-8").splitlines():
        if not line.startswith("BENCH_COMMIT "):
            continue
        t, rev, pos, play, dur = map(int, line.split(" ", 1)[1].split(","))
        commits.append(dict(t=t, rev=rev, pos=pos, play=play, dur=dur))
    if len(commits) != 19 or [c["rev"] for c in commits] != list(range(1, 20)):
        raise ValueError("server did not commit all 19 ordered controls")
    for e, c in zip(events, commits):
        enq = int(e["t_ms"])
        if (c["pos"], c["play"]) != (int(e["requested_ms"]), int(e["play"])) or c["t"] < enq:
            raise ValueError("authoritative commit disagrees with corresponding intent")
        c["enq"] = enq
        c["kind"] = e["event"]
        c["commit_latency_ms"] = c["t"] - enq
    if scenario == "delay-drop":
        drops = [int(x.split()[1]) for x in (d / "proxy.stdout").read_text().splitlines()
                 if x.startswith("BENCH_DROP ")]
    else:
        drops = [int(x["t_ms"]) for x in read_csv(d / "guest-events.csv")
                 if x["event"] == "reconnect"]
    if len(drops) != 1:
        raise ValueError("missing or duplicate forced reconnect")
    drop = drops[0]
    if not commits[11]["t"] < drop < commits[12]["enq"]:
        raise ValueError("reconnect not between bursts")
    windows = []
    for n, (first, last) in enumerate(BURSTS, 1):
        windows.append((commits[first-1]["enq"], commits[last-1]["t"] + BURST_WINDOW_MS,
                        "transition", f"burst-{n}"))
    windows.append((drop, drop + RECONNECT_WINDOW_MS, "reconnect", "forced-drop"))
    windows.sort()
    if any(a[1] > b[0] for a, b in zip(windows, windows[1:])):
        raise ValueError("overlapping fixed burst/reconnect windows")
    # Initial room state was known paused at 0 before the first command.
    initial = dict(t=commits[0]["enq"], rev=0, pos=0, play=0, dur=commits[0]["dur"],
                   enq=commits[0]["enq"], kind="initial")
    states = [initial] + commits
    times = [c["t"] for c in states]
    if times != sorted(times):
        raise ValueError("server commit time regression")
    all_rows = []
    result = {"scenario": scenario, "trial": trial, "commands": commits,
              "drop_t_ms": drop, "roles": {}, "failures": []}
    for role in ("host", "guest"):
        raw = read_csv(d / f"{role}-raw.csv")
        rows = []
        last_t = None
        last_epoch = (0, 0)
        prev_seek_age = None
        for x in raw:
            t = int(x["t_ms"])
            if last_t is not None and t <= last_t:
                raise ValueError("raw clock regression")
            last_t = t
            if t < times[0] or t >= anchor + DURATION_MS:
                continue
            if x["revision"]:
                epoch = (int(x["generation"]), int(x["revision"]))
                if epoch < last_epoch:
                    raise ValueError("sampled accepted epoch regression")
                last_epoch = epoch
            c = states[bisect.bisect_right(times, t)-1]
            target = min(c["dur"], c["pos"]+(t-c["t"] if c["play"] else 0))
            phase, window_name = next(((w[2], w[3]) for w in windows if w[0] <= t < w[1]),
                                       ("steady", ""))
            snapshot_current = int(x["connected"] == "1" and i(x, "revision") == c["rev"]
                                   and i(x, "snapshot_age_ms") is not None
                                   and i(x, "snapshot_age_ms") <= FRESH_MS)
            stale_pending = int(i(x, "pending_revision") is not None and
                                (i(x, "pending_revision") != i(x, "revision") or
                                 i(x, "pending_generation") != i(x, "generation")))
            seek_age = int(x["seek_age_ms"])
            seek_reset = int(prev_seek_age is not None and seek_age+20 < prev_seek_age)
            prev_seek_age = seek_age
            rows.append({**x, "role": role, "scenario": scenario, "trial": trial,
                         "abs_t": t, "relative_t": t-times[0], "auth_rev": c["rev"],
                         "auth_play": c["play"], "auth_target": target,
                         "clock_error": abs(int(x["player_ms"])-target),
                         "phase": phase, "window": window_name, "active_cmd": c["rev"],
                         "active_kind": c["kind"], "snapshot_current": snapshot_current,
                         "stale_pending": stale_pending, "seek_reset": seek_reset})
        if not rows or rows[0]["abs_t"]-times[0] > SAMPLE_GAP_MAX or anchor+DURATION_MS-rows[-1]["abs_t"] > SAMPLE_GAP_MAX:
            raise ValueError(f"{role}: incomplete raw time coverage")
        gaps = [b["abs_t"]-a["abs_t"] for a,b in zip(rows,rows[1:])]
        if max(gaps, default=0) > 250:
            result["failures"].append(f"{role}: sample gap >250ms")
        m = phase_stats(rows)
        if (m["steady"]["n"] < 60 or m["steady"]["p95_ms"] is None or
                m["steady"]["p95_ms"] > STEADY_LIMIT):
            result["failures"].append(f"{role}: steady clock gate")
        observations = []
        for c in commits:
            hit = next((r for r in rows if r["abs_t"] >= c["t"]
                        and i(r,"revision") == c["rev"]), None)
            observations.append({"cmd": c["rev"], "first_snapshot_ms": None if hit is None
                                 else hit["abs_t"]-c["t"],
                                 "superseded_before_observation": hit is None})
        convergence = []
        for n, (_, last) in enumerate(BURSTS, 1):
            c = commits[last-1]
            value = settle(rows, c["t"], c["t"]+BURST_WINDOW_MS, last,
                           2 if n == 3 and role == "guest" else 1)
            convergence.append({"burst": n, "revision": last, "settle_ms": value,
                                "limit_ms": BURST_SETTLE_LIMIT})
            if value is None or value > BURST_SETTLE_LIMIT:
                result["failures"].append(f"{role}: burst {n} latest state not settled by limit")
        reconnect = None
        if role == "guest":
            reconnect = settle(rows, drop, drop+RECONNECT_WINDOW_MS, 12, 2)
            if reconnect is None or reconnect > RECONNECT_SETTLE_LIMIT:
                result["failures"].append(f"{role}: reconnect not settled by limit")
        result["roles"][role] = {"phase": m, "convergence": convergence,
                                 "reconnect_settle_ms": reconnect, "max_sample_gap_ms": max(gaps,default=0),
                                 "command_observations": observations}
        all_rows.extend(rows)
    result["passed"] = not result["failures"]
    with (d/"rapid-capture.csv").open("w", encoding="utf-8",newline="") as f:
        w=csv.DictWriter(f,fieldnames=list(all_rows[0]))
        w.writeheader(); w.writerows(all_rows)
    (d/"rapid-report.json").write_text(json.dumps(result,indent=2),encoding="utf-8")
    return result, all_rows


def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("exe",type=Path)
    ap.add_argument("label")
    ap.add_argument("--trials",type=int,default=3)
    ap.add_argument("--scenario",choices=SCENARIOS,action="append")
    args=ap.parse_args()
    if not args.label.isalnum() or not 1<=args.trials<=10:
        raise ValueError("label/trial count")
    base=ROOT/"runs"/args.label
    base.parent.mkdir(exist_ok=True)
    base.mkdir()
    reports=[]; rows=[]; failures=[]
    for scenario in args.scenario or SCENARIOS:
        for t in range(1,args.trials+1):
            try:
                report, raw=run_trial(args.exe.resolve(strict=True),base,scenario,t,rapid=True)
                reports.append(report); rows.extend(raw)
                g=report["roles"]["guest"]
                print(args.label,scenario,t,"functional PASS","gate",report["passed"],
                      "steady/transition/reconnect p95",
                      [g["phase"][p]["p95_ms"] for p in ("steady","transition","reconnect")],
                      "settle", [x["settle_ms"] for x in g["convergence"]],g["reconnect_settle_ms"],
                      "failures",report["failures"],flush=True)
            except Exception as e:
                print(args.label,scenario,t,"HARNESS FAIL",str(e),flush=True)
                failures.append([scenario,t,str(e)])
    aggregate={}
    for scenario in args.scenario or SCENARIOS:
        trial_reports=[x for x in reports if x["scenario"]==scenario]
        aggregate[scenario]={}
        for role in ("host","guest"):
            selected=[r for r in rows if r["scenario"]==scenario and r["role"]==role]
            bursts=[x["settle_ms"] for t in trial_reports
                    for x in t["roles"][role]["convergence"]]
            reconnects=[t["roles"][role]["reconnect_settle_ms"] for t in trial_reports] if role=="guest" else []
            aggregate[scenario][role]={"phases":phase_stats(selected),
                "burst_settle_ms":bursts,
                "burst_settled":sum(x is not None for x in bursts),
                "reconnect_settle_ms":reconnects,
                "commit_latency_p95_ms":q([c["commit_latency_ms"] for t in trial_reports for c in t["commands"]],.95)}
    out={"passed":not failures and bool(reports) and all(x["passed"] for x in reports),
         "harness_failures":failures,"trials":reports,"aggregate":aggregate,
         "thresholds":{"steady":STEADY_LIMIT,"fresh":FRESH_MS,"hold":HOLD_MS,
                       "burst_limit":BURST_SETTLE_LIMIT,"reconnect_limit":RECONNECT_SETTLE_LIMIT}}
    (base/"rapid-summary.json").write_text(json.dumps(out,indent=2),encoding="utf-8")
    print("Rapid gate",out["passed"],"trials",len(reports),"harness_failures",len(failures),flush=True)
    return 1 if failures or not reports else 0 if out["passed"] else 2

if __name__=="__main__":
    sys.exit(main())

