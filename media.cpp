// System player adapter; the window, network and room logic live elsewhere.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <mfapi.h>
#include <mfmediaengine.h>
#include <wrl/client.h>
#include <shlwapi.h>
#include <atomic>
using Microsoft::WRL::ComPtr;
static ComPtr<IMFMediaEngine> engine; static ComPtr<IMFMediaEngineEx> display;
static HWND surface=nullptr; static bool mf=false; static std::atomic<LONG> failure{0};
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
extern "C" void fit_media(){if(!surface||!display||!engine)return;RECT r;GetClientRect(surface,&r);DWORD w=0,h=0;LONG cw=r.right,ch=r.bottom;
 if(cw<=0||ch<=0)return;if(SUCCEEDED(engine->GetNativeVideoSize(&w,&h))&&w&&h){
  if(double(cw)/ch>double(w)/h){LONG a=LONG(double(ch)*w/h);r.left=(cw-a)/2;r.right=r.left+a;}
  else {LONG a=LONG(double(cw)*h/w);r.top=(ch-a)/2;r.bottom=r.top+a;}}
 MFARGB black{};display->UpdateVideoStream(nullptr,&r,&black);
}
static long open_source(HWND hwnd,const wchar_t* file,int mute,bool direct){
 close_media();surface=hwnd;TRYHR(MFStartup(MF_VERSION));mf=true;
 ComPtr<IMFMediaEngineClassFactory> fac;TRYHR(CoCreateInstance(CLSID_MFMediaEngineClassFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(fac.GetAddressOf())));
 ComPtr<IMFAttributes> at;TRYHR(MFCreateAttributes(&at,2));ComPtr<IMFMediaEngineNotify> cb;cb.Attach(new Notify());
 TRYHR(at->SetUnknown(MF_MEDIA_ENGINE_CALLBACK,cb.Get()));TRYHR(at->SetUINT64(MF_MEDIA_ENGINE_PLAYBACK_HWND,(UINT64)(UINT_PTR)surface));
 TRYHR(fac->CreateInstance(0,at.Get(),&engine));TRYHR(engine.As(&display));
 wchar_t url[4096]={};DWORD n=4096;if(!direct){TRYHR(UrlCreateFromPathW(file,url,&n,0));}
 BSTR b=SysAllocString(direct?file:url);if(!b)return E_OUTOFMEMORY;HRESULT result=engine->SetSource(b);SysFreeString(b);TRYHR(result);
 if(mute)engine->SetMuted(TRUE);return S_OK;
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

extern "C" int media_seeking(){return engine&&engine->IsSeeking();}

extern "C" int media_toggle_mute(){if(!engine)return 0;BOOL m=!engine->GetMuted();engine->SetMuted(m);return m?1:0;}
