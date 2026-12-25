// System player adapter; the window, network and room logic live elsewhere.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <mfapi.h>
#include <mfmediaengine.h>
#include <mfreadwrite.h>
#include <cstdint>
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


// One bounded, video-only source sample, called on an MTA worker for an
// explicitly chosen, already prepared, ordinary local file. Never a URL,
// desktop capture, audio stream, permanent second decoder, or DRM bypass.
extern "C" int media_sample_local_scene(const wchar_t* file,uint64_t ms,uint32_t* rgb,int ow,int oh,uint64_t* sampledMs){
 if(!file||wcslen(file)<4||!rgb||!sampledMs||ow!=48||oh!=27)return 0;
 DWORD attrs=GetFileAttributesW(file);
 if(attrs==INVALID_FILE_ATTRIBUTES||(attrs&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_OFFLINE|0x00040000|0x00400000)))return 0;
 wchar_t drive[4]={file[0],L':',L'\\',0};if(file[1]!=L':'||GetDriveTypeW(drive)!=DRIVE_FIXED)return 0;
 HRESULT co=CoInitializeEx(nullptr,COINIT_MULTITHREADED);if(FAILED(co))return 0;
 HRESULT start=MFStartup(MF_VERSION);if(FAILED(start)){CoUninitialize();return 0;}
 bool success=[&]()->bool{
  wchar_t url[4096]{};DWORD n=4096;if(FAILED(UrlCreateFromPathW(file,url,&n,0)))return false;
  ComPtr<IMFAttributes> a;if(FAILED(MFCreateAttributes(&a,2)))return false;
  // Use video-only CPU RGB32 conversion. Request small output first.
  if(FAILED(a->SetUINT32(MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,TRUE)))return false;
  ComPtr<IMFSourceReader> reader;
  if(FAILED(MFCreateSourceReaderFromURL(url,a.Get(),&reader)))return false;
  if(FAILED(reader->SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS,FALSE))||
     FAILED(reader->SetStreamSelection(MF_SOURCE_READER_FIRST_VIDEO_STREAM,TRUE)))return false;
  ComPtr<IMFMediaType> req;if(FAILED(MFCreateMediaType(&req)))return false;
  if(FAILED(req->SetGUID(MF_MT_MAJOR_TYPE,MFMediaType_Video))||FAILED(req->SetGUID(MF_MT_SUBTYPE,MFVideoFormat_RGB32)))return false;
  MFSetAttributeSize(req.Get(),MF_MT_FRAME_SIZE,96,54);
  if(FAILED(reader->SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM,nullptr,req.Get()))){
   req->DeleteItem(MF_MT_FRAME_SIZE);
   if(FAILED(reader->SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM,nullptr,req.Get())))return false;
  }
  ComPtr<IMFMediaType> mt;if(FAILED(reader->GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM,&mt)))return false;
  UINT32 w=0,h=0;if(FAILED(MFGetAttributeSize(mt.Get(),MF_MT_FRAME_SIZE,&w,&h))||!w||!h||w>1920||h>1080)return false;
  GUID subtype{};if(FAILED(mt->GetGUID(MF_MT_SUBTYPE,&subtype))||subtype!=MFVideoFormat_RGB32)return false;
  if(ms){
   PROPVARIANT pos{};pos.vt=VT_I8;pos.hVal.QuadPart=(LONGLONG)std::min<uint64_t>(ms,86400000)*10000;
   if(FAILED(reader->SetCurrentPosition(GUID_NULL,pos)))return false;
  }
  const ULONGLONG begun=GetTickCount64();ComPtr<IMFSample> sample;LONGLONG timestamp=0;
  for(int attempt=0;attempt<8&&GetTickCount64()-begun<1000;attempt++){
   DWORD flags=0;if(FAILED(reader->ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM,0,nullptr,&flags,&timestamp,sample.ReleaseAndGetAddressOf())))return false;
   if(flags&(MF_SOURCE_READERF_ERROR|MF_SOURCE_READERF_ENDOFSTREAM))return false;
   if(sample&&ms>0&&timestamp>=0&&((uint64_t)timestamp/10000+2000<ms)){sample.Reset();continue;}
   if(sample)break;
  }
  if(!sample)return false;
  // A decoder may signal a type change; validate size/format again.
  mt.Reset();if(FAILED(reader->GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM,&mt))||
   FAILED(MFGetAttributeSize(mt.Get(),MF_MT_FRAME_SIZE,&w,&h))||!w||!h||w>1920||h>1080||
   FAILED(mt->GetGUID(MF_MT_SUBTYPE,&subtype))||subtype!=MFVideoFormat_RGB32)return false;
  ComPtr<IMFMediaBuffer> buffer;if(FAILED(sample->ConvertToContiguousBuffer(&buffer)))return false;
  auto samplePixels=[&](const BYTE* top,LONG stride){
   if(!top||std::abs((int64_t)stride)<((int64_t)w*4))return false;
   for(int y=0;y<oh;y++)for(int x=0;x<ow;x++){
    UINT32 y0=(UINT32)((uint64_t)y*h/oh),y1=std::min(h,std::max(y0+1,(UINT32)((uint64_t)(y+1)*h/oh)));
    UINT32 x0=(UINT32)((uint64_t)x*w/ow),x1=std::min(w,std::max(x0+1,(UINT32)((uint64_t)(x+1)*w/ow)));
    uint64_t rr=0,gg=0,bb=0,count=0;
    for(UINT32 yy=y0;yy<y1;yy++){
     const BYTE* row=top+(int64_t)yy*stride;
     for(UINT32 xx=x0;xx<x1;xx++){const BYTE* v=row+xx*4;bb+=v[0];gg+=v[1];rr+=v[2];++count;}
    }
    rgb[y*ow+x]=count?(uint32_t)((rr/count)<<16|(gg/count)<<8|(bb/count)):0;
   }return true;
  };
  bool valid=false;
  ComPtr<IMF2DBuffer> two;
  if(SUCCEEDED(buffer.As(&two))){
   BYTE* top=nullptr;LONG pitch=0;
   if(SUCCEEDED(two->Lock2D(&top,&pitch))){
    // Lock2D explicitly returns the first visual scanline (including bottom-up layouts).
    valid=samplePixels(top,pitch);two->Unlock2D();
   }
  }
  if(!valid){
   BYTE* bits=nullptr;DWORD maxLen=0,len=0;
   if(FAILED(buffer->Lock(&bits,&maxLen,&len))||!bits)return false;
   UINT32 rawStride=0;LONG stride=-(LONG)w*4;
   if(SUCCEEDED(mt->GetUINT32(MF_MT_DEFAULT_STRIDE,&rawStride)))stride=(LONG)rawStride;
   const int64_t pitch=std::abs((int64_t)stride);
   if(pitch>=((int64_t)w*4)&&pitch<=((int64_t)w*4+4096)&&pitch*(h-1)+(int64_t)w*4<=len){
    const BYTE* top=stride<0?bits+pitch*(h-1):bits;
    valid=samplePixels(top,stride);
   }
   buffer->Unlock();
  }
  *sampledMs=timestamp<0?0:(uint64_t)timestamp/10000;
  return valid;
 }();
 MFShutdown();CoUninitialize();return success?1:0;
}
