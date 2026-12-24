#pragma once
// Rave-Rust content ambience. Tiny color sampling only; no cached image
// survives this function, no frame readback, and no recurring repaint source.
#include <array>
#include <algorithm>
#include <cmath>
#include <cstdint>

namespace ambient {
using Gdiplus::Color;
inline Color rgb(unsigned v){return Color(255,(BYTE)(v>>16),(BYTE)(v>>8),(BYTE)v);}
inline Color mix(Color a,Color b,float q){
 auto m=[q](BYTE x,BYTE y){return (BYTE)std::clamp(std::lround(x+(y-x)*q),0L,255L);};
 return Color(255,m(a.GetR(),b.GetR()),m(a.GetG(),b.GetG()),m(a.GetB(),b.GetB()));
}
struct Palette {
 Color headerTop,headerBottom,base,top,bottom,sideTop,sideMid,sideBottom,edge,
       trayTop,trayBottom,controlTop,controlBottom,controlEdge,composer,composerEdge,
       accent,secondary;
};
inline Palette neutral(){
 return {rgb(0x1D2027),rgb(0x12161C),rgb(0x0C0D12),rgb(0x22252C),rgb(0x21252C),
  rgb(0x32373F),rgb(0x1D2127),rgb(0x30373F),rgb(0x505864),rgb(0x2E343F),rgb(0x1A1E24),
  rgb(0x373C45),rgb(0x242A33),rgb(0x4E545F),rgb(0x3B424E),rgb(0x5D6670),rgb(0xC5CEDB),rgb(0xB8C3D0)};
}
inline Color bright(Color c){
 auto m=[](BYTE x){return (BYTE)std::min(255L,std::lround(x*(.96/.84)));};
 return Color(255,m(c.GetR()),m(c.GetG()),m(c.GetB()));
}
inline Palette fromAccents(Color a,Color b){
 auto a96=bright(a),b96=bright(b);
 return {mix(rgb(0x0E1015),a,.11f),mix(rgb(0x090B10),b,.065f),
  mix(rgb(0x08090D),b,.025f),mix(rgb(0x08090D),a,.185f),mix(rgb(0x08090D),b,.17f),
  mix(rgb(0x121419),a,.245f),mix(rgb(0x111419),b,.085f),mix(rgb(0x111419),b,.225f),
  mix(rgb(0x30333C),b,.30f),mix(rgb(0x161922),b,.18f),mix(rgb(0x0D0F14),b,.095f),
  mix(rgb(0x20232A),a,.195f),mix(rgb(0x161A22),b,.105f),mix(rgb(0x383B44),a,.24f),
  mix(rgb(0x252933),b,.19f),mix(rgb(0x454950),b,.28f),
  mix(rgb(0xEEF2F9),a96,.49f),mix(rgb(0xBCC7D3),b96,.13f)};
}
struct Hsv {float hue,sat,value;};
inline Hsv toHsv(Color c){
 float r=c.GetR()/255.f,g=c.GetG()/255.f,b=c.GetB()/255.f;
 float hi=std::max({r,g,b}),lo=std::min({r,g,b}),d=hi-lo;
 float h=0.f;
 if(d>.00001f){if(hi==r)h=60.f*std::fmod((g-b)/d,6.f);else if(hi==g)h=60.f*((b-r)/d+2.f);else h=60.f*((r-g)/d+4.f);}
 if(h<0)h+=360.f;return {h,hi>0?d/hi:0.f,hi};
}
inline Color hsv(float h,float s,float v){
 float q=v*s,x=q*(1.f-std::abs(std::fmod(h/60.f,2.f)-1.f)),m=v-q,r=0,g=0,b=0;
 int sector=(int)h/60%6;
 switch(sector){case 0:r=q;g=x;break;case 1:r=x;g=q;break;case 2:g=q;b=x;break;case 3:g=x;b=q;break;case 4:r=x;b=q;break;default:r=q;b=x;}
 auto u=[m](float x){return (BYTE)std::clamp(std::lround((x+m)*255.f),0L,255L);};
 return Color(255,u(r),u(g),u(b));
}
struct Hue{float h=0,s=0;bool ok=false;};
using Pixels=std::array<Color,32*18>;
inline float weight(Hsv p){return p.sat>=.14f&&p.value>=.07f&&p.value<=.94f?std::pow(p.sat,.8f)*(.25f+std::min(p.value,.68f)):0.f;}
inline Hue sampleBand(const Pixels& pixels,int first,int last){
 std::array<float,24> bins{};
 for(int i=first*32;i<(last+1)*32;i++){
  auto p=toHsv(pixels[i]);float w=weight(p);if(w==0)continue;
  int n=std::clamp((int)(p.hue/15.f),0,23);bins[n]+=w;bins[(n+23)%24]+=w*.5f;bins[(n+1)%24]+=w*.5f;
 }
 int n=(int)(std::max_element(bins.begin(),bins.end())-bins.begin());if(bins[n]<=0)return {};
 float center=(n+.5f)*15.f,sx=0,sy=0,sw=0,ss=0;constexpr float rad=3.14159265f/180.f;
 for(int i=first*32;i<(last+1)*32;i++){
  auto p=toHsv(pixels[i]);float w=weight(p);float d=std::abs(std::remainder(p.hue-center,360.f));if(w==0||d>30.f)continue;
  sx+=std::cos(p.hue*rad)*w;sy+=std::sin(p.hue*rad)*w;ss+=p.sat*w;sw+=w;
 }
 if(sw<=0)return {};float h=std::atan2(sy,sx)/rad;if(h<0)h+=360.f;
 return {h,std::clamp(ss/sw,.39f,.65f),true};
}
struct Accents{Color top,bottom;bool valid=false;};
inline Accents sample(const Pixels& pixels){
 auto a=sampleBand(pixels,0,6),b=sampleBand(pixels,11,17);
 if(!a.ok||!b.ok){auto all=sampleBand(pixels,0,17);if(!a.ok)a=all.ok?all:b;if(!b.ok)b=all.ok?all:a;}
 if(!a.ok||!b.ok)return {rgb(0x94A2B5),rgb(0x9BAFC1),false};
 return {hsv(a.h,a.s,.84f),hsv(b.h,b.s,.84f),true};
}
inline uint32_t packed(Color c){return ((uint32_t)c.GetR()<<16)|((uint32_t)c.GetG()<<8)|c.GetB();}
}
