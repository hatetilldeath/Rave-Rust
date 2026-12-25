#pragma once
// Original source-adaptive spatial light field; no recognizable frame or
// audio data is retained. 48x27 linear RGB, blur then tone-map as light.
#include <array>
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace scene_field {
constexpr int W=48,H=27,N=W*H;
using Pixels=std::array<uint32_t,N>;
struct V{float r=0,g=0,b=0;};
using Frame=std::array<V,N>;
inline V add(V a,V b){return {a.r+b.r,a.g+b.g,a.b+b.b};}
inline V mul(V a,float q){return {a.r*q,a.g*q,a.b*q};}
inline V mix(V a,V b,float t){return add(mul(a,1-t),mul(b,t));}
inline float linear(float q){return q<=.04045f?q/12.92f:std::pow((q+.055f)/1.055f,2.4f);}
inline float gamma(float q){q=std::clamp(q,0.f,1.f);return q<=.0031308f?q*12.92f:1.055f*std::pow(q,1.f/2.4f)-.055f;}
inline V unpack(uint32_t c){return {linear(((c>>16)&255)/255.f),linear(((c>>8)&255)/255.f),linear((c&255)/255.f)};}
inline uint32_t pack(V c){return ((uint32_t)std::lround(gamma(c.r)*255)<<16)|((uint32_t)std::lround(gamma(c.g)*255)<<8)|(uint32_t)std::lround(gamma(c.b)*255);}
inline float luma(V c){return .2126f*c.r+.7152f*c.g+.0722f*c.b;}
inline void blur(Frame& a,int r){
 Frame tmp{};
 for(int y=0;y<H;y++)for(int x=0;x<W;x++){V s{};for(int k=-r;k<=r;k++)s=add(s,a[y*W+std::clamp(x+k,0,W-1)]);tmp[y*W+x]=mul(s,1.f/(2*r+1));}
 for(int y=0;y<H;y++)for(int x=0;x<W;x++){V s{};for(int k=-r;k<=r;k++)s=add(s,tmp[std::clamp(y+k,0,H-1)*W+x]);a[y*W+x]=mul(s,1.f/(2*r+1));}
}
struct Result{Pixels light{};uint32_t average=0,top=0,bottom=0;bool valid=false;};
inline Result make(const Pixels& source){
 Frame a{};float maxY=0;
 for(int i=0;i<N;i++){a[i]=unpack(source[i]);maxY=std::max(maxY,luma(a[i]));}
 if(maxY<.006f){Result o{};o.light.fill(0x1B1D23);o.average=o.top=o.bottom=0x1B1D23;o.valid=true;return o;}
 blur(a,2);blur(a,3);blur(a,3);
 Result o{};V avg{},upper{},lower{},base=unpack(0x1B1D23);
 for(int i=0;i<N;i++){
  V c=a[i];float y=luma(c),t=.026f+.128f*(1.f-std::exp(-3.6f*y));
  c=mix({y,y,y},c,.88f);c=y<.008f?base:mul(c,t/std::max(y,.012f));
  c=mix(c,base,.08f);
  float l=luma(c);if(l>.105f)c=mul(c,.105f/l);
  avg=add(avg,c);if(i/W<9)upper=add(upper,c);if(i/W>=18)lower=add(lower,c);o.light[i]=pack(c);
 }
 o.average=pack(mul(avg,1.f/N));o.top=pack(mul(upper,1.f/(W*9)));o.bottom=pack(mul(lower,1.f/(W*9)));o.valid=true;return o;
}
}
