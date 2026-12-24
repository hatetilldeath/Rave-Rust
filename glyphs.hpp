#pragma once
// Rave-Rust v0.12 visual polish proposal. Original 24x24 paths; no assets or dependencies.
// Optional standalone implementation; the caller retains control IDs, labels and hit boxes.
// On Windows, include this after <windows.h> and <gdiplus.h>. C++17.
#include <algorithm>
#include <windows.h>
#include <gdiplus.h>

namespace rave_glyph {
enum class Glyph {
    Menu, Back, Close, Plus, Search, Local, Folder, Drop, Globe, Link, Sidebar, Chat,
    Lock, Send, Play, Pause, Volume, Mute, SkipBack, SkipForward, Fullscreen,
    ChevronDown, ChevronUp, ChevronRight, Minimize, Maximize, Restore
};
struct Path24 {
    Gdiplus::GraphicsPath p;
    Gdiplus::PointF last{};
    void move(float x, float y) { p.StartFigure(); last=Gdiplus::PointF(x,y); }
    void l(float x,float y) { Gdiplus::PointF next(x,y); p.AddLine(last,next); last=next; }
    void c(float x1,float y1,float x2,float y2,float x,float y) {
        Gdiplus::PointF next(x,y);
        p.AddBezier(last,Gdiplus::PointF(x1,y1),Gdiplus::PointF(x2,y2),next); last=next;
    }
    void q(float x1,float y1,float x,float y) {
        float a=2.f/3.f;
        c(last.X+(x1-last.X)*a,last.Y+(y1-last.Y)*a,x+(x1-x)*a,y+(y1-y)*a,x,y);
    }
    void close() { p.CloseFigure(); }
    void rect(float x,float y,float w,float h,float r) {
        p.StartFigure();
        if(r<=0) { p.AddRectangle(Gdiplus::RectF(x,y,w,h)); return; }
        float d=2*r;
        p.AddArc(x,y,d,d,180.f,90.f); p.AddArc(x+w-d,y,d,d,270.f,90.f);
        p.AddArc(x+w-d,y+h-d,d,d,0.f,90.f); p.AddArc(x,y+h-d,d,d,90.f,90.f);
        p.CloseFigure();
    }
    void ellipse(float cx,float cy,float rx,float ry) {
        p.StartFigure();p.AddEllipse(cx-rx,cy-ry,2*rx,2*ry);
    }
};
inline void draw(Gdiplus::Graphics& g, Glyph id, float cx, float cy, float s, Gdiplus::Color color) {
    if(s<=0) return;
    Path24 a,f;
    switch(id) {
    case Glyph::Menu:
        for(float y:{6.f,12.f,18.f}) { a.move(4,y); a.l(20,y); } break;
    case Glyph::Back:
        a.move(14.5f,5.5f); a.l(8,12); a.l(14.5f,18.5f); break;
    case Glyph::Close:
        a.move(6.5f,6.5f); a.l(17.5f,17.5f);
        a.move(17.5f,6.5f); a.l(6.5f,17.5f); break;
    case Glyph::Plus:
        a.move(12,5); a.l(12,19); a.move(5,12); a.l(19,12); break;
    case Glyph::Search:
        a.ellipse(10,10,6.5f,6.5f); a.move(15,15); a.l(21,21); break;
    case Glyph::Local:
        a.rect(3,5.5f,18,13,3); f.move(10,8.5f); f.l(15.5f,12); f.l(10,15.5f); f.close(); break;
    case Glyph::Folder:
        a.move(3,7);a.l(10,7);a.l(12,9);a.l(21,9);a.l(21,19);a.l(3,19);a.close();break;
    case Glyph::Drop:
        a.rect(4.5f,7.5f,15,12.5f,2);a.move(12,3.5f);a.l(12,15);
        a.move(8.5f,11.5f);a.l(12,15);a.l(15.5f,11.5f);break;
    case Glyph::Globe:
        a.ellipse(12,12,8.5f,8.5f); a.ellipse(12,12,3.8f,8.5f); a.move(3.5f,12); a.l(20.5f,12); break;
    case Glyph::Link:
        a.move(10,8.6f); a.l(12.3f,6.3f);
        a.c(14,4.6f,16.7f,4.6f,18.4f,6.3f); a.c(20.1f,8,20.1f,10.7f,18.4f,12.4f);
        a.l(16.3f,14.5f); a.c(14.6f,16.2f,12,16.2f,10.3f,14.5f);
        a.move(14,15.4f); a.l(11.7f,17.7f);
        a.c(10,19.4f,7.3f,19.4f,5.6f,17.7f); a.c(3.9f,16,3.9f,13.3f,5.6f,11.6f);
        a.l(7.7f,9.5f); a.c(9.4f,7.8f,12,7.8f,13.7f,9.5f); break;
    case Glyph::Sidebar:
        a.rect(3.5f,5,17,14,2.5f); a.move(14.5f,5); a.l(14.5f,19); break;
    case Glyph::Chat:
        a.move(5,4.5f); a.l(19,4.5f); a.q(21,4.5f,21,6.5f); a.l(21,14.5f);
        a.q(21,16.5f,19,16.5f); a.l(11,16.5f); a.l(5,20.5f); a.l(5,16.5f);
        a.q(3,16.5f,3,14.5f); a.l(3,6.5f); a.q(3,4.5f,5,4.5f); a.close(); break;
    case Glyph::Lock:
        a.move(7.5f,10); a.l(7.5f,7.8f); a.c(7.5f,1.8f,16.5f,1.8f,16.5f,7.8f); a.l(16.5f,10);
        a.rect(5.5f,10,13,10,2); a.move(12,14); a.l(12,16.5f); break;
    case Glyph::Send:
        a.move(4,4.5f); a.l(20,12); a.l(4,19.5f); a.l(7.5f,12); a.close();
        a.move(7.5f,12); a.l(20,12); break;
    case Glyph::Play:
        f.move(8.5f,4.5f); f.l(20,12); f.l(8.5f,19.5f); f.close(); break;
    case Glyph::Pause:
        f.rect(6,5,4,14,0); f.rect(14,5,4,14,0); break;
    case Glyph::Volume:
    case Glyph::Mute:
        a.move(3,9); a.l(7,9); a.l(12,5); a.l(12,19); a.l(7,15); a.l(3,15); a.close();
        if(id==Glyph::Volume) { a.move(16,8); a.q(20,12,16,16); }
        else { a.move(16,9); a.l(21,15); a.move(21,9); a.l(16,15); } break;
    case Glyph::SkipBack:
    case Glyph::SkipForward:
        a.move(5,9); a.c(6.2f,5.6f,9.2f,3.8f,12.7f,4.1f);
        a.c(17.2f,4.4f,20.3f,8.5f,19.9f,12.8f);
        a.c(19.5f,17.1f,15.9f,20.1f,11.5f,19.9f);
        a.c(7.1f,19.7f,6.1f,17.8f,5.1f,15.2f);
        a.move(5,4.5f); a.l(5,9.5f); a.l(10,9.5f);
        if(id==Glyph::SkipForward) { Gdiplus::Matrix m(-1,0,0,1,24,0); a.p.Transform(&m); } break;
    case Glyph::Fullscreen:
        a.move(9,4); a.l(4,4); a.l(4,9);
        a.move(15,4); a.l(20,4); a.l(20,9);
        a.move(20,15); a.l(20,20); a.l(15,20);
        a.move(9,20); a.l(4,20); a.l(4,15); break;
    case Glyph::ChevronDown:
        a.move(6,9); a.l(12,15); a.l(18,9); break;
    case Glyph::ChevronUp:
        a.move(6,15); a.l(12,9); a.l(18,15); break;
    case Glyph::ChevronRight:
        a.move(9,6); a.l(15,12); a.l(9,18); break;
    case Glyph::Minimize:
        a.move(5,12); a.l(19,12); break;
    case Glyph::Maximize:
        a.rect(6,6,12,12,.6f); break;
    case Glyph::Restore:
        a.move(9,6); a.l(9,4.5f); a.l(19,4.5f); a.l(19,14.5f); a.l(17.5f,14.5f);
        a.rect(5,8,11,11,.5f); break;
    }
    float scale=s/24.f;
    Gdiplus::Matrix toDevice(scale,0.f,0.f,scale,cx-s/2.f,cy-s/2.f);
    a.p.Transform(&toDevice); f.p.Transform(&toDevice);
    float width=std::clamp(s/12.f,1.5f,2.f);
    if(id==Glyph::Minimize||id==Glyph::Maximize||id==Glyph::Restore) width=std::clamp(s/12.f,1.f,1.35f);
    Gdiplus::Pen p(color,width);
    p.SetStartCap(Gdiplus::LineCapRound); p.SetEndCap(Gdiplus::LineCapRound); p.SetLineJoin(Gdiplus::LineJoinRound);
    if(a.p.GetPointCount()) g.DrawPath(&p,&a.p);
    if(f.p.GetPointCount()) { Gdiplus::SolidBrush b(color);g.FillPath(&b,&f.p); }
}
} // namespace rave_glyph
