#!/usr/bin/env python3
"""Decode original frame stripe from the test video or an EXACT cropped image."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


def decode(data, w, h):
    x0=w//20
    span=w-2*x0
    ytop=(h//20+h//6)//2
    ybottom=(5*h//6+19*h//20)//2
    def stripe(y):
        bits=[]
        for i in range(28):
            x1=x0+i*span//28;x2=x0+(i+1)*span//28
            if x2-x1<3:
                raise ValueError("crop too narrow")
            x=(x1+x2)//2
            # sample median of local 3x3 patch, resilient to encoding edges.
            samples=sorted(data[(y+dy)*w+x+dx] for dy in (-1,0,1) for dx in (-1,0,1))
            bits.append(int(samples[4]>=128))
        if bits[:4]!=[1,0,1,0]:
            raise ValueError("preamble invalid; crop must be exact fitted video rectangle")
        count=0
        for b in bits[4:]:
            count=(count<<1)|b
        return count
    a,b=stripe(ytop),stripe(ybottom)
    if a!=b:
        raise ValueError("top and bottom frame stripes disagree")
    return a


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("file",type=Path)
    ap.add_argument("--single",action="store_true",help="exact crop of one displayed test frame")
    args=ap.parse_args()
    try:
        src=args.file.resolve(strict=True)
        if not src.is_file():raise ValueError("expected local file")
        probe=json.loads(subprocess.check_output([
            "ffprobe","-v","error","-show_entries",
            "stream=codec_type,width,height,r_frame_rate,nb_frames","-of","json",str(src)]))
        streams=probe["streams"]
        video=[s for s in streams if s["codec_type"]=="video"]
        if len(video)!=1 or (not args.single and any(s["codec_type"]=="audio" for s in streams)):
            raise ValueError("test fixture must have exactly one video stream and no audio")
        w,h=video[0]["width"],video[0]["height"]
        if w<100 or h<70 or w*h>3840*2160:
            raise ValueError("unsupported crop dimensions")
        with subprocess.Popen(["ffmpeg","-hide_banner","-loglevel","error","-threads","2","-i",str(src),
           "-map","0:v:0","-threads","2","-f","rawvideo","-pix_fmt","gray","pipe:1"],stdout=subprocess.PIPE) as p:
            n=0
            last=None
            while True:
                frame=p.stdout.read(w*h)
                if not frame:break
                if len(frame)!=w*h:raise ValueError("partial decoded frame")
                got=decode(frame,w,h)
                if args.single:
                    if n:
                        raise ValueError("expected a single image frame")
                    last=got
                elif got!=n:
                    raise ValueError(f"frame {n}: decoded counter {got}")
                n+=1
            if p.wait()!=0:raise ValueError("decode failed")
        if n==0:raise ValueError("no frames decoded")
        if args.single:
            print(f"frame_id={last}")
        else:
            declared=video[0].get("nb_frames")
            if declared and declared!="N/A" and n!=int(declared):
                raise ValueError("decoded frame count differs from metadata")
            print(f"PASS: {n} sequential frame IDs, {w}x{h}, {video[0]['r_frame_rate']}, no audio stream")
        return 0
    except (OSError,ValueError,subprocess.CalledProcessError) as e:
        print("ERROR:",e,file=sys.stderr)
        return 1


if __name__=="__main__":
    sys.exit(main())
