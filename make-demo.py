# Original silent sample for the media player; no footage or music is sourced.
from PIL import Image, ImageDraw, ImageFilter
import math, random, subprocess
from pathlib import Path
ROOT = Path(__file__).resolve().parent
W,H=1280,720
rng=random.Random(13)
im=Image.new("RGB",(W,H))
p=im.load()
for y in range(H):
    t=y/H
    if y<435:
        base=(13+int(39*t),17+int(45*t),42+int(65*t))
    else:
        z=(y-435)/(H-435)
        base=(14-int(6*z),36-int(13*z),60-int(26*z))
    for x in range(W):
        glow=math.exp(-((x-850)/620)**2-((y-290)/360)**2)
        p[x,y]=(min(255,int(base[0]+32*glow)),min(255,int(base[1]+20*glow)),min(255,int(base[2]+17*glow)))
d=ImageDraw.Draw(im,"RGBA")
# sky stars and moon
for _ in range(100):
    x=rng.randrange(20,W-20);y=rng.randrange(15,330);r=rng.choice([1,1,1,2])
    d.ellipse((x-r,y-r,x+r,y+r),fill=(229,225,255,rng.randint(65,160)))
glow=Image.new("RGBA",(W,H));gd=ImageDraw.Draw(glow)
gd.ellipse((760,78,971,289),fill=(213,202,246,67))
glow=glow.filter(ImageFilter.GaussianBlur(35));im=Image.alpha_composite(im.convert("RGBA"),glow)
d=ImageDraw.Draw(im,"RGBA")
d.ellipse((792,103,939,250),fill=(236,228,223,255))
for cx,cy,r,a in [(834,146,14,20),(889,186,23,22),(873,125,8,25),(908,217,10,24)]:
    d.ellipse((cx-r,cy-r,cx+r,cy+r),fill=(112,108,155,a))
def peaks(coords,color):
    d.polygon(coords+[(W,466),(0,466)],fill=color)
peaks([(0,327),(104,270),(193,309),(326,190),(400,255),(496,228),(600,360),(710,260),(814,328),(937,247),(1050,300),(1154,198),(1280,280)],(50,54,88,255))
peaks([(0,370),(110,324),(235,400),(365,310),(475,351),(545,287),(659,387),(778,334),(899,414),(999,338),(1140,363),(1280,311)],(29,44,74,255))
peaks([(0,425),(130,393),(250,428),(363,402),(500,445),(617,402),(735,430),(878,398),(998,442),(1127,418),(1280,391)],(20,37,57,255))
# Long soft reflections in the lake.
for i in range(115):
    y=rng.randint(470,695)
    span=20+int((y-470)*.65)
    x=861+rng.randint(-span,span)
    length=rng.randint(7,span//2+8)
    alpha=rng.randint(12,85)
    d.line((x-length,y,x+length,y),fill=(186,174,213,alpha),width=rng.choice([1,1,2,3]))
for i in range(42):
    y=rng.randint(475,715);x=rng.randint(15,W-15);a=rng.randint(8,30)
    d.line((x,y,x+rng.randint(20,140),y),fill=(101,155,183,a),width=1)
# Foreground shoreline, small anchored silhouette.
d.polygon([(0,657),(91,648),(166,670),(244,662),(303,694),(360,720),(0,720)],fill=(8,18,29,255))
d.polygon([(1280,671),(1185,638),(1114,658),(1034,696),(1002,720),(1280,720)],fill=(8,18,29,255))
im=im.convert("RGB")
still=ROOT/"watch-demo.png";im.save(still)
# A very slow push-in on the original still, silent 24 FPS.
subprocess.run(["ffmpeg","-hide_banner","-loglevel","error","-y","-loop","1","-i",str(still),"-vf","scale=1600:900,zoompan=z='1+0.00019*on':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=288:s=1280x720:fps=24","-t","12","-an","-c:v","libx264","-preset","fast","-crf","24","-threads","2","-pix_fmt","yuv420p","-movflags","+faststart",str(ROOT/"watch-demo.mp4")],check=True)
