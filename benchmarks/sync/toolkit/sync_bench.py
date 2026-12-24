#!/usr/bin/env python3
"""Rave-Rust local benchmark analyzer, synthetic fixtures, silent frame video.
No network access. No application startup. Python standard library only.
"""
import argparse
import csv
import json
import math
import random
import shutil
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

FIELDS = (
    "scenario trial t_ms phase event_id event_kind event_t_ms reference_ms player_ms "
    "generation revision seeking rtt_ms rate_requested rate_actual rate_ok "
    "host_frame guest_frame fps frame_capture_skew_ms"
).split()
EVENTS = ("play", "pause", "seek", "resume", "reconnect")


def quantile(xs, p):
    """Nearest-rank percentile; no interpolation or outlier removal."""
    return sorted(xs)[max(0, math.ceil(len(xs) * p) - 1)] if xs else None


def stats(xs):
    return {"n": len(xs), "p50_ms": quantile(xs, .50), "p95_ms": quantile(xs, .95),
            "p99_ms": quantile(xs, .99), "max_ms": max(xs, default=None)}


def num(row, key):
    value = row.get(key, "")
    if value == "" or value is None:
        return None
    value = float(value)
    if not math.isfinite(value):
        raise ValueError(f"non-finite {key}")
    return value


def integer(row, key):
    value = num(row, key)
    if value is not None and (value < 0 or not value.is_integer()):
        raise ValueError(f"{key} must be a nonnegative integer")
    return int(value) if value is not None else None


def bit(row, key):
    v = num(row, key)
    if v is not None and v not in (0, 1):
        raise ValueError(f"{key} must be 0 or 1")
    return v


def load(path, max_skew):
    groups = defaultdict(list)
    with path.open(encoding="utf-8-sig", newline="") as src:
        reader = csv.DictReader(src)
        required = set(FIELDS[:9])
        if not reader.fieldnames or len(set(reader.fieldnames)) != len(reader.fieldnames):
            raise ValueError("CSV missing header or has duplicate columns")
        if not required.issubset(reader.fieldnames):
            raise ValueError(f"missing columns: {sorted(required - set(reader.fieldnames))}")
        for i, r in enumerate(reader, 2):
            try:
                if None in r:
                    raise ValueError("too many CSV fields")
                scenario, trial, phase = r["scenario"], r["trial"], r["phase"]
                if not scenario or not trial or phase not in ("steady", "transition", "reconnect"):
                    raise ValueError("invalid scenario, trial or phase")
                t = num(r, "t_ms")
                ref, player = num(r, "reference_ms"), num(r, "player_ms")
                if t is None or t < 0 or any(x is not None and x < 0 for x in (ref, player)):
                    raise ValueError("invalid time")
                err = abs(ref-player) if ref is not None and player is not None else None
                if phase != "steady":
                    et = num(r, "event_t_ms")
                    if not r["event_id"] or not r["event_kind"] or et is None or et < 0 or et > t:
                        raise ValueError("transition needs event_id/kind/time not later than sample")
                else:
                    et = None
                    if r["event_id"] or r["event_kind"] or r["event_t_ms"]:
                        raise ValueError("steady rows cannot carry event identity")
                a, b = integer(r, "host_frame"), integer(r, "guest_frame")
                fps, skew = num(r, "fps"), num(r, "frame_capture_skew_ms")
                any_frame = a is not None or b is not None
                pair = a is not None and b is not None and fps is not None and skew is not None
                if (fps is not None and not 0 < fps <= 240) or (skew is not None and skew < 0):
                    raise ValueError("invalid fps or capture skew")
                frame_error = abs(a - b) * 1000/fps if pair and skew <= max_skew else None
                if groups[(scenario, trial)] and t <= groups[(scenario, trial)][-1]["t"]:
                    raise ValueError("sample times must strictly increase within each trial")
                groups[(scenario, trial)].append({
                    "t":t, "phase":phase, "event":r["event_id"], "kind":r["event_kind"],
                    "event_t":et, "err":err, "frame_error":frame_error,
                    "frame_supplied":any_frame, "frame_pair":pair, "skew":skew,
                    "seeking":bit(r,"seeking"), "generation":integer(r,"generation"),
                    "revision":integer(r,"revision"), "rtt":num(r,"rtt_ms"),
                    "rate_requested":num(r,"rate_requested"), "rate_actual":num(r,"rate_actual"),
                    "rate_ok":bit(r,"rate_ok")})
            except (ValueError, KeyError, TypeError) as e:
                raise ValueError(f"CSV row {i}: {e}") from e
    if not groups:
        raise ValueError("no samples")
    return groups


def converge(rows, field, limit, hold, max_gap):
    """First qualifying run maintained for hold ms with bounded sample gaps.
    Missing values and large gaps break the run. Return time from event start."""
    start = prev = None
    for r in rows:
        if r[field] is None or r[field] > limit:
            start = prev = None
            continue
        if start is None or prev is not None and r["t"] - prev > max_gap:
            start = r["t"]
        prev = r["t"]
        if r["t"] - start >= hold:
            return start - rows[0]["event_t"]
    return None


def analyze(path, args):
    groups = load(path, args.max_frame_skew)
    all_scenarios = defaultdict(list)
    acquisition = {}
    event_rows = defaultdict(list)
    errors = []
    for (scenario, trial), rows in groups.items():
        steady = [r for r in rows if r["phase"] == "steady"]
        all_scenarios[scenario].append((trial, steady))
        # Count actual contiguous steady capture time, not bursty sample count.
        steady_ms = 0.0
        steady_gaps = 0
        prev = None
        for row in rows:
            if row["phase"] != "steady":
                prev = None
                continue
            if prev is not None:
                dt = row["t"] - prev
                if dt > args.max_gap:
                    steady_gaps += 1
                else:
                    steady_ms += dt
            prev = row["t"]
        acquisition[(scenario, trial)] = (steady_ms, steady_gaps)
        last_rev = {}
        latest_generation = None
        completed_event_ids = set()
        prior_event = None
        for r in rows:
            # Rev must never regress inside one connection generation. New
            # generation may establish a new authoritative snapshot.
            g, rev = r["generation"], r["revision"]
            if g is not None:
                if latest_generation is not None and g < latest_generation:
                    errors.append(f"{scenario}/{trial}: generation regressed")
                latest_generation = max(g,latest_generation if latest_generation is not None else g)
            if g is not None and rev is not None:
                if g in last_rev and rev < last_rev[g]:
                    errors.append(f"{scenario}/{trial}: accepted revision regressed in generation {g}")
                last_rev[g] = rev
            key = r["event"] if r["phase"] != "steady" else None
            if key != prior_event:
                if prior_event is not None:
                    completed_event_ids.add(prior_event)
                if key is not None and key in completed_event_ids:
                    errors.append(f"{scenario}/{trial}: event is non-contiguous: {key}")
                prior_event = key
            if key is not None:
                event_rows[(scenario, trial, key)].append(r)
    report = {
        "schema":"rave-rust-sync-bench/1", "source":str(path),
        "note":"Clock error is not displayed-frame proof. Synthetic fixtures are not app measurements.",
        "thresholds":{k:v for k,v in vars(args).items() if k not in
                      ("cmd","input","json")}, "scenarios":{}, "events":[], "failures":errors}
    for scenario, trials in sorted(all_scenarios.items()):
        combined = [r for _, rows in trials for r in rows]
        if len(trials) < args.min_trials:
            errors.append(f"{scenario}: only {len(trials)} trials; need {args.min_trials}")
        trial_results = {}
        for trial, rows in trials:
            values = [r["err"] for r in rows if r["err"] is not None]
            result = stats(values)
            elapsed, gaps = acquisition[(scenario, trial)]
            result["observed_steady_ms"] = elapsed
            result["capture_gaps_over_limit"] = gaps
            frames = [r["frame_error"] for r in rows if r["frame_error"] is not None]
            result["presented_frames"] = stats(frames)
            result["frame_pair_coverage"] = len(frames)/max(1,len(rows))
            if args.require_frames and (not frames or result["frame_pair_coverage"] < args.min_frame_coverage
                     or result["presented_frames"]["p95_ms"] > args.frame_p95):
                errors.append(f"{scenario}/{trial}: insufficient valid frame pairs or frame p95 above gate")
            if elapsed < args.min_trial_steady_ms or gaps:
                errors.append(f"{scenario}/{trial}: insufficient contiguous steady capture or excessive sampling gap")
            trial_results[trial] = result
            if result["n"] < args.min_trial_steady or result["p95_ms"] > args.p95:
                errors.append(f"{scenario}/{trial}: inadequate samples or steady clock p95 above gate")
            kinds = {r["kind"] for (s,t,_), rs in event_rows.items() if s == scenario and t == trial for r in rs}
            missing = {x.strip() for x in args.required_events.split(",") if x.strip()} - kinds
            if missing:
                errors.append(f"{scenario}/{trial}: missing events: {', '.join(sorted(missing))}")
        clock_values = [r["err"] for r in combined if r["err"] is not None]
        frame_values = [r["frame_error"] for r in combined if r["frame_error"] is not None]
        clock_stats, frame_stats = stats(clock_values), stats(frame_values)
        coverage = len(frame_values)/max(1,len(combined))
        missing_clock = len(combined)-len(clock_values)
        if missing_clock:
            errors.append(f"{scenario}: {missing_clock} steady samples missing clock values")
        if not clock_values or len(clock_values) < args.min_steady or clock_stats["p95_ms"] > args.p95:
            errors.append(f"{scenario}: inadequate steady samples or steady clock p95 above gate")
        if args.require_frames and (coverage < args.min_frame_coverage or
                                    len(frame_values) < args.min_frames or frame_stats["p95_ms"] > args.frame_p95):
            errors.append(f"{scenario}: paired frame coverage, sample count or p95 failed")
        relevant = [r for (s,_), rows in groups.items() if s == scenario for r in rows]
        rate_results = [r["rate_ok"] for r in relevant if r["rate_ok"] is not None]
        report["scenarios"][scenario] = {
            "clock":clock_stats, "trials":len(trials), "steady_rows":len(combined),
            "trial_clock":trial_results, "presented_frame_pairs":frame_stats,
            "frame_pair_coverage":round(coverage,4), "missing_steady_clock":missing_clock,
            "steady_seeking_samples":sum(r["seeking"] == 1 for r in combined),
            "rate_results":len(rate_results), "rate_failures":sum(x == 0 for x in rate_results),
            "max_rtt_ms":max((r["rtt"] for r in relevant if r["rtt"] is not None),default=None)}
    for (scenario, trial, identifier), rows in sorted(event_rows.items()):
        first = rows[0]
        kind, phase, event_t = first["kind"], first["phase"], first["event_t"]
        label = f"{scenario}/{trial}/{identifier}"
        if any((r["kind"],r["phase"],r["event_t"]) != (kind,phase,event_t) for r in rows):
            errors.append(f"{label}: inconsistent event metadata")
        threshold = args.reconnect if phase == "reconnect" else args.transition
        if (kind == "reconnect") != (phase == "reconnect"):
            errors.append(f"{label}: reconnect event/phase mismatch")
        if rows[0]["t"]-event_t > args.max_gap:
            errors.append(f"{label}: event sampling began too late")
        cv = converge(rows, "err", args.p95, args.hold, args.max_gap)
        fv = converge(rows, "frame_error", args.frame_p95, args.hold, args.max_gap)
        if cv is None or cv > threshold:
            errors.append(f"{label}: clock convergence gate failed ({cv} ms)")
        if args.require_frames and (fv is None or fv > threshold):
            errors.append(f"{label}: presented-frame convergence gate failed ({fv} ms)")
        report["events"].append({
            "scenario":scenario,"trial":trial,"event_id":identifier,"kind":kind,
            "phase":phase,"samples":len(rows),"duration_ms":rows[-1]["t"]-event_t,
            "clock_convergence_ms":cv,"frame_convergence_ms":fv,
            "limit_ms":threshold,"missing_clock":sum(r["err"] is None for r in rows)})
    report["passed"] = not errors
    return report


def synthetic(path, bad=False):
    """Fully artificial data for checking the analyzer, not a client test."""
    rng = random.Random(20261224)
    with path.open("x", encoding="utf-8", newline="") as f:
        out = csv.DictWriter(f, fieldnames=FIELDS)
        out.writeheader()
        for scenario in ("synthetic-direct","synthetic-delay"):
            for trial in range(1,4):
                t, generation, rev = 0, 1, 0
                def emit(phase, e, kind, event_t, error):
                    ref = 3300.0 if kind == "pause" else 6000+t
                    player = ref + error if error is not None else None
                    out.writerow(dict(scenario=scenario, trial=f"trial-{trial}",
                      t_ms=t,phase=phase,event_id=e,event_kind=kind,event_t_ms=event_t,
                      reference_ms=ref if player is not None else "",player_ms=player if player is not None else "",
                      generation=generation,revision=rev,seeking=int(phase!="steady" and abs(error or 0)>150),
                      rtt_ms=0 if scenario.endswith("direct") else 97,
                      rate_requested=1,rate_actual=1,rate_ok=1,
                      host_frame=int(ref*30/1000) if player is not None else "",
                      guest_frame=int(player*30/1000) if player is not None else "",
                      fps=30,frame_capture_skew_ms=3))
                # Every event has a fixed capture window; not truncated when it converges.
                for kind in EVENTS:
                    rev += 1
                    event_t=t
                    if kind == "reconnect":
                        generation += 1
                    phase="reconnect" if kind=="reconnect" else "transition"
                    for i in range(44):
                        e=0 if i>=14 else 300-18*i
                        e += rng.uniform(-55,55)
                        if bad and kind == "seek":
                            e = 280
                        emit(phase,f"e{rev}",kind,event_t,None if kind=="reconnect" and i<3 else e)
                        t += 50
                    for _ in range(48):
                        emit("steady","","","",330 if bad else rng.uniform(-100,100))
                        t+=50
    return path


DIGITS = ["ab cdef".replace(" ",""), "bc", "abdeg", "abcdg", "bcfg",
          "acdfg", "acdefg", "abc", "abcdefg", "abcdfg"]


def draw_frame(width, height, frame_id):
    """Large decimal counter + 24-bit binary stripe, no copyrighted media."""
    rgb=bytearray(b"\x12\x15\x1c"*(width*height))
    def rect(x1,y1,x2,y2,color):
        x1=max(0,x1);y1=max(0,y1);x2=min(width,x2);y2=min(height,y2)
        if x2<=x1 or y2<=y1:return
        row=bytes(color)*(x2-x1)
        for y in range(y1,y2):
            at=(y*width+x1)*3;rgb[at:at+len(row)]=row
    white=(245,245,245);dark=(8,8,8);cyan=(58,200,220)
    # 4 sentinel cells (1010), then 24 big-endian binary bits.
    strip = [1,0,1,0]+[(frame_id>>i)&1 for i in range(23,-1,-1)]
    x0=width//20; span=width-2*x0
    for i,v in enumerate(strip):
        x1=x0+i*span//len(strip);x2=x0+(i+1)*span//len(strip)
        for y1,y2 in ((height//20,height//6),(5*height//6,19*height//20)):
            rect(x1,y1,x2,y2,white if v else dark)
    digits=f"{frame_id:06d}"
    unit=min((width*88//100)//(len(digits)*6),height//19)
    dw=5*unit;dh=9*unit; thickness=max(2,unit//2)
    left=(width-len(digits)*6*unit+unit)//2;top=(height-dh)//2
    for i,ch in enumerate(digits):
        x=left+i*6*unit;y=top;hw=dh//2
        boxes={
            "a":(x+thickness,y,x+dw-thickness,y+thickness),
            "b":(x+dw-thickness,y+thickness,x+dw,y+hw),
            "c":(x+dw-thickness,y+hw,x+dw,y+dh-thickness),
            "d":(x+thickness,y+dh-thickness,x+dw-thickness,y+dh),
            "e":(x,y+hw,x+thickness,y+dh-thickness),
            "f":(x,y+thickness,x+thickness,y+hw),
            "g":(x+thickness,y+hw-thickness//2,x+dw-thickness,y+hw+(thickness+1)//2)}
        for name, box in boxes.items():
            rect(*box,white if name in DIGITS[int(ch)] else (35,40,50))
    # Small moving tick for easy visual diagnosis.
    tw=max(4,width//100)
    x=x0+(frame_id*tw)%(span-tw)
    rect(x, height*77//100, x+tw, height*81//100, cyan)
    return rgb


def video(args):
    if not shutil.which("ffmpeg"):
        raise ValueError("ffmpeg executable is required to encode the fixture")
    if not (1<=args.fps<=120 and 1<=args.seconds<=300 and 320<=args.width<=1920
            and 180<=args.height<=1080 and args.width%2==args.height%2==0):
        raise ValueError("fps 1..120, seconds 1..300, even dimensions 320..1920 x 180..1080")
    frame_count=args.fps*args.seconds
    cmd=["ffmpeg","-hide_banner","-loglevel","error","-n","-f","rawvideo","-pix_fmt","rgb24",
         "-s",f"{args.width}x{args.height}","-r",str(args.fps),"-i","pipe:0","-an","-c:v","libx264",
         "-preset","fast","-crf","18","-pix_fmt","yuv420p","-movflags","+faststart","-threads","2",str(args.out)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as p:
        try:
            for frame_id in range(frame_count):
                p.stdin.write(draw_frame(args.width,args.height,frame_id))
            p.stdin.close()
        except BrokenPipeError as e:
            raise ValueError("ffmpeg stopped while encoding") from e
        if p.wait()!=0:
            raise ValueError("ffmpeg failed")
    print(f"Silent fixture created: {args.out} ({frame_count} uniquely numbered frames at {args.fps} FPS)")


def cli():
    parser=argparse.ArgumentParser(description=__doc__)
    sub=parser.add_subparsers(dest="cmd",required=True)
    a=sub.add_parser("analyze")
    a.add_argument("input",type=Path)
    a.add_argument("--json",type=Path,required=True)
    for name,typ,default in (
        ("p95",float,150),("frame-p95",float,150),("transition",float,1500),("reconnect",float,2500),
        ("hold",float,400),("max-gap",float,150),("max-frame-skew",float,16.7),
        ("min-trials",int,3),("min-trial-steady",int,40),("min-trial-steady-ms",float,10000),("min-steady",int,200),
        ("min-frames",int,150),("min-frame-coverage",float,.8)):
        a.add_argument("--"+name,type=typ,default=default)
    a.add_argument("--required-events",default=",".join(EVENTS))
    a.add_argument("--require-frames",action="store_true")
    d=sub.add_parser("demo")
    d.add_argument("--out",type=Path,required=True);d.add_argument("--bad",action="store_true")
    v=sub.add_parser("video")
    v.add_argument("--out",type=Path,required=True)
    for name,default in (("seconds",30),("fps",30),("width",640),("height",360)):
        v.add_argument("--"+name,type=int,default=default)
    args=parser.parse_args()
    try:
        if args.cmd=="demo":
            synthetic(args.out,args.bad)
            print("SYNTHETIC fixture only:",args.out)
            return 0
        if args.cmd=="video":
            video(args)
            return 0
        if any(getattr(args,k)<=0 for k in ("p95","frame_p95","transition","reconnect","hold","max_gap",
              "max_frame_skew","min_trials","min_trial_steady","min_trial_steady_ms","min_steady","min_frames")) or not 0<args.min_frame_coverage<=1:
            raise ValueError("invalid gate thresholds")
        report=analyze(args.input,args)
        with args.json.open("x",encoding="utf-8") as f:
            json.dump(report,f,ensure_ascii=False,indent=2,allow_nan=False)
            f.write("\n")
        for scenario,data in report["scenarios"].items():
            print(f"{scenario}: clock p95={data['clock']['p95_ms']} ms n={data['clock']['n']}, "
                  f"frame p95={data['presented_frame_pairs']['p95_ms']} ms "
                  f"n={data['presented_frame_pairs']['n']}, coverage={data['frame_pair_coverage']}")
        for issue in report["failures"]:
            print("FAIL:",issue)
        print(("PASS" if report["passed"] else "FAIL"),"->",args.json)
        return 0 if report["passed"] else 2
    except (OSError,ValueError) as e:
        print("ERROR:",e,file=sys.stderr)
        return 1


if __name__=="__main__":
    sys.exit(cli())
