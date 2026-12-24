// System player adapter; the window, network and room logic live elsewhere.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <mfapi.h>
#include <mfmediaengine.h>
#include <wrl/client.h>
#include <shlwapi.h>
#include <atomic>
#include <algorithm>
#include <cmath>
using Microsoft::WRL::ComPtr;
static ComPtr<IMFMediaEngine> engine; static ComPtr<IMFMediaEngineEx> display;
static HWND surface=nullptr; static bool mf=false; static std::atomic<LONG> failure{0}; static double localVolume=1.0;
class Notify final: public IMFMediaEngineNotify {
 volatile LONG refs=1;
public:
 HRESULT STDMETHODCALLTYPE QueryInterface(REFIID i,void** p) override {if(!p)return E_POINTER;*p=nullptr;if(i==__uuidof(IUnknown)||i==__uuidof(IMFMediaEngineNotify)){*p=static_cast<IMFMediaEngineNotify*>(this);AddRef();return S_OK;}return E_NOINTERFACE;}
 ULONG STDMETHODCALLTYPE AddRef() override {return InterlockedIncrement(&refs);}
 ULONG STDMETHODCALLTYPE Release() override {auto n=InterlockedDecrement(&refs);if(!n)delete this;return n;}
 HRESULT STDMETHODCALLTYPE EventNotify(DWORD evt,DWORD_PTR arg,DWORD arg2) override {
  if(evt==MF_MEDIA_ENGINE_EVENT_NOTIFYSTABLESTATE)SetEvent((HANDLE)arg);
  if(evt==MF_MEDIA_ENGINE_EVENT_ERROR)failure=(arg2 ? (LONG)arg2 : E_FAIL);
  return S_OK;
 }
};
#define TRYHR(x) {HRESULT r=(x);if(FAILED(r))return static_cast<long>(r);}
extern "C" void close_media(){if(engine)engine->Shutdown();display.Reset();engine.Reset();surface=nullptr;if(mf)MFShutdown();mf=false;failure=0;}
// GetNativeVideoSize is display-aspect-corrected (Microsoft Media Foundation).
extern "C" int media_native_size(DWORD* w,DWORD* h){
 if(!w||!h)return 0;*w=*h=0;
 return engine&&SUCCEEDED(engine->GetNativeVideoSize(w,h))&&*w>0&&*h>0&&*w<=32768&&*h<=32768;
}
extern "C" void fit_media(){
 if(!surface||!display||!engine)return;
 RECT client;GetClientRect(surface,&client);if(client.right<=0||client.bottom<=0)return;
 // The child HWND itself is aspect-fitted by native.cpp. Use the entire child.
 MFARGB black{};display->UpdateVideoStream(nullptr,&client,&black);
}
static long open_source(HWND hwnd,const wchar_t* file,int mute,bool direct){
 close_media();surface=hwnd;TRYHR(MFStartup(MF_VERSION));mf=true;
 ComPtr<IMFMediaEngineClassFactory> fac;TRYHR(CoCreateInstance(CLSID_MFMediaEngineClassFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(fac.GetAddressOf())));
 ComPtr<IMFAttributes> at;TRYHR(MFCreateAttributes(&at,2));ComPtr<IMFMediaEngineNotify> cb;cb.Attach(new Notify());
 TRYHR(at->SetUnknown(MF_MEDIA_ENGINE_CALLBACK,cb.Get()));TRYHR(at->SetUINT64(MF_MEDIA_ENGINE_PLAYBACK_HWND,(UINT64)(UINT_PTR)surface));
 TRYHR(fac->CreateInstance(0,at.Get(),&engine));TRYHR(engine.As(&display));
 wchar_t url[4096]={};DWORD n=4096;if(!direct){TRYHR(UrlCreateFromPathW(file,url,&n,0));}
 BSTR b=SysAllocString(direct?file:url);if(!b)return E_OUTOFMEMORY;HRESULT result=engine->SetSource(b);SysFreeString(b);TRYHR(result);
 engine->SetVolume(localVolume);if(mute)engine->SetMuted(TRUE);return S_OK;
}
extern "C" long open_media(HWND hwnd,const wchar_t* file,int mute){return open_source(hwnd,file,mute,false);} extern "C" long open_url(HWND hwnd,const wchar_t* url,int mute){return open_source(hwnd,url,mute,true);}
extern "C" int media_ready(){return engine && engine->GetReadyState()>=MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA;}
extern "C" long media_error(){return failure;}
extern "C" double media_pos(){return engine?engine->GetCurrentTime():0;}
extern "C" double media_dur(){return engine?engine->GetDuration():0;}
extern "C" int media_playing(){return engine&&!engine->IsPaused()&&!engine->IsEnded();}
extern "C" long media_play(int p){return engine?(p?engine->Play():engine->Pause()):E_FAIL;}
extern "C" long media_seek(double p){return engine?engine->SetCurrentTime(p):E_FAIL;}
extern "C" long long media_frames(){PROPVARIANT v{};if(!display||FAILED(display->GetStatistics(MF_MEDIA_ENGINE_STATISTIC_FRAMES_RENDERED,&v))) return -1;
 long long n=v.vt==VT_UI8?(long long)v.uhVal.QuadPart:v.vt==VT_UI4?v.ulVal:v.vt==VT_I4?v.lVal:-1;PropVariantClear(&v);return n;}

extern "C" long media_rate(double n){return engine?engine->SetPlaybackRate(n):E_FAIL;}
extern "C" double media_rate_value(){return engine?engine->GetPlaybackRate():0.0;}

extern "C" int media_seeking(){return engine&&engine->IsSeeking();}

extern "C" int media_toggle_mute(){if(!engine)return 0;BOOL m=!engine->GetMuted();engine->SetMuted(m);return m?1:0;}

extern "C" int media_set_volume(int percent){
 if(!engine)return 0;
 double value=std::clamp(percent,0,100)/100.0;
 if(FAILED(engine->SetVolume(value)))return 0;
 localVolume=value;return 1;
}
extern "C" int media_muted_value(){return engine&&engine->GetMuted()?1:0;}
extern "C" int media_volume_value(){
 return (int)std::lround((engine?engine->GetVolume():localVolume)*100.0);
}
