// Rave-Rust desktop. The code draws its own UI; media.cpp owns the native video engine.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <objbase.h>
#include <commctrl.h>
#include <commdlg.h>
#include <shellapi.h>
#include <shobjidl.h>
#include <dwmapi.h>
#include <gdiplus.h>
#include <deque>
#include <vector>
#include <string>
#include <algorithm>
#include <cmath>
#include <cwctype>
#include <cstdint>
#include <atomic>
#include <thread>
#include <new>
#include <memory>
#include "ambient.hpp"
#include "ambient_field.hpp"
#include "glyphs.hpp"
using namespace Gdiplus;
extern "C" void fit_media();
extern "C" int media_native_size(DWORD*,DWORD*);
extern "C" int media_set_volume(int);
extern "C" int media_volume_value();
extern "C" int media_muted_value();
extern "C" int media_sample_local_scene(const wchar_t*,uint64_t,uint32_t*,int,int,uint64_t*);
extern "C" int media_seeking();
extern "C" int media_playing();
static HWND wnd=nullptr,video=nullptr;static HINSTANCE instance=nullptr;static HFONT font=nullptr,messageFont=nullptr;
static HBRUSH fieldBrush=nullptr,blackBrush=nullptr,searchBrush=nullptr;static bool closed=false,com=false,advanced=false,membersOpen=false;
static ULONG_PTR gdiToken=0;static std::wstring demoFile,appFolder;
static bool privateType=false;static int editLineHeight=21,messageLineHeight=20;
static std::unique_ptr<PrivateFontCollection> typeCollection;
static std::vector<std::wstring> registeredType;
static std::unique_ptr<FontFamily> typeFamilies[3];
struct CachedTypeface{int size2,weight;std::unique_ptr<Font> value;};
static std::vector<CachedTypeface> typeFonts;
static const wchar_t* privateFaces[]={L"Golos Text",L"Golos Text Medium",L"Golos Text SemiBold"};
static const wchar_t* fallbackFaces[]={L"Segoe UI",L"Segoe UI Semibold",L"Segoe UI Semibold"};
static const wchar_t* typeFiles[]={L"GolosText-Regular.ttf",L"GolosText-Medium.ttf",L"GolosText-SemiBold.ttf"};
static void clearType(){
 typeFonts.clear();for(auto& f:typeFamilies)f.reset();typeCollection.reset();
 for(const auto& p:registeredType)RemoveFontResourceExW(p.c_str(),FR_PRIVATE,nullptr);
 registeredType.clear();privateType=false;
}
static bool resolveType(bool local){
 if(local){
  if(appFolder.empty())return false;
  typeCollection=std::make_unique<PrivateFontCollection>();
  for(auto name:typeFiles){
   auto path=appFolder+L"fonts\\"+name;
   DWORD flags=GetFileAttributesW(path.c_str());
   if(flags==INVALID_FILE_ATTRIBUTES||(flags&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_OFFLINE)))return false;
   if(typeCollection->AddFontFile(path.c_str())!=Ok||!AddFontResourceExW(path.c_str(),FR_PRIVATE,nullptr))return false;
   registeredType.push_back(std::move(path));
  }
 }
 for(int i=0;i<3;++i){
  typeFamilies[i]=std::make_unique<FontFamily>(local?privateFaces[i]:fallbackFaces[i],local?typeCollection.get():nullptr);
  if(typeFamilies[i]->GetLastStatus()!=Ok||!typeFamilies[i]->IsStyleAvailable(FontStyleRegular))return false;
 }
 privateType=local;return true;
}
static HFONT makeEditFont(int px=16){
 return CreateFontW(-px,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,ANTIALIASED_QUALITY,DEFAULT_PITCH,privateType?privateFaces[0]:fallbackFaces[0]);
}
static bool inspectEditFont(HFONT handle,int* line=nullptr){
 HDC dc=CreateCompatibleDC(nullptr);if(!dc||!handle){if(dc)DeleteDC(dc);return false;}
 HGDIOBJ old=SelectObject(dc,handle);wchar_t actual[LF_FACESIZE]{};TEXTMETRICW metric{};
 bool ok=old&&old!=HGDI_ERROR&&GetTextFaceW(dc,LF_FACESIZE,actual)>0&&GetTextMetricsW(dc,&metric);
 if(ok){if(line)*line=metric.tmHeight;ok=_wcsicmp(actual,privateType?privateFaces[0]:fallbackFaces[0])==0;}
 if(old&&old!=HGDI_ERROR)SelectObject(dc,old);DeleteDC(dc);return ok;
}
static bool initType(){
 clearType();
 if(!resolveType(true)){clearType();if(!resolveType(false)){clearType();return false;}}
 font=makeEditFont();
 if(!inspectEditFont(font,&editLineHeight)){
  if(font)DeleteObject(font);font=nullptr;clearType();
  if(!resolveType(false)){clearType();return false;}
  font=makeEditFont();if(!inspectEditFont(font,&editLineHeight)){if(font)DeleteObject(font);font=nullptr;clearType();return false;}
 }
 messageFont=makeEditFont(15);
 if(!inspectEditFont(messageFont,&messageLineHeight)){if(messageFont)DeleteObject(messageFont);messageFont=nullptr;messageLineHeight=editLineHeight;}
 return true;
}
static Font* fontFor(float px,int weight){
 const int size2=std::max(2,(int)std::lround(px*2.f));weight=std::clamp(weight,0,2);
 for(auto& e:typeFonts)if(e.size2==size2&&e.weight==weight)return e.value.get();
 auto value=std::make_unique<Font>(typeFamilies[weight].get(),size2*.5f,FontStyleRegular,UnitPixel);
 if(value->GetLastStatus()!=Ok)return nullptr;
 // The app only renders a small fixed role scale; cap defensive caching.
 if(typeFonts.size()>=64)typeFonts.erase(typeFonts.begin());
 auto result=value.get();typeFonts.push_back({size2,weight,std::move(value)});return result;
}
static Bitmap* sceneTexture=nullptr;static Bitmap* scenePrevious=nullptr;static std::wstring sceneSource;static float sceneBlend=1.f;static uint64_t sceneFadeStart=0;
static std::atomic<unsigned> sceneGeneration{0};static std::atomic<bool> sceneBusy{false};
static const UINT SCENE_READY=WM_APP+79;
static uint32_t sceneAverage=0x5B4842,sceneTop=0,sceneBottom=0;static uint64_t lastSceneRequest=0,lastSceneTarget=0,sceneCount=0,sceneMs=0,sceneTimestamp=0;
static int sceneFailures=0;static bool sceneLocal=false;
struct SceneMessage{scene_field::Result field;uint64_t elapsed=0,timestamp=0;};
static int chromeHeight(int w){return w<900?58:64;}
struct SendDraft {std::wstring text;uint64_t revision=0;};
static std::deque<SendDraft> sendDrafts;
static SendDraft dispatchedDraft;static bool hasDispatchedDraft=false;static uint64_t draftRevision=0;
static std::deque<int> events,seekEvents;static int dispatchedSeek=0,seekIntent=-1,actualSlider=0;static bool setupLoading=false;
enum ID{PATH=10,NAME=11,ADDRESS=12,INVITE=13,MESSAGE=14,STATUS=15,MEMBERS=16,CHAT=17,TIME=18,
 BROWSE=101,CREATE=102,JOIN=103,LEAVE=104,COPY=105,PLAY=106,BACK=107,FWD=108,SEND=109,SEEK=110,CHAT_RECOVER=111,
 HOME_NEW=120,HOME_JOIN=121,HOME_SAMPLE=122,LOCAL=123,ADVANCED=124,CANCEL=125,MEMBER_TOGGLE=126,MUTE=127,FULL=128,MENU=129,WIN_MIN=130,WIN_MAX=131,WIN_CLOSE=132,HOME_RECENT=133,MODE_PC=134,MODE_LAN=135,DIRECT_URL=136,OPEN_OFFICIAL=137,HOME_INVITE_CTA=138,CHAT_BOTTOM=139,CHAT_TAB=140,INVITE_CHANGED=141,CHAT_VIS=142,VOLUME=143,SEARCH_CLEAR=144,HOME_DROP=145,SEARCH=19,RECENT=20};
static HWND ctrl[150]={};static int homeReturnFocus=LOCAL;static bool testHidden=false;static bool foreground=true;
static std::wstring str(int id);
static int screen=0,hovered=0,slider=0,joinMode=0,roomStatusKind=0;static bool dragging=false,fullScreen=false;static WINDOWPLACEMENT restorePlace{sizeof(WINDOWPLACEMENT)};static LONG_PTR restoreStyle=0;static std::wstring trim(std::wstring);
static RECT roomChat{},playerViewport{},videoFit{},timeRect{},fieldHit[150]{};
static bool chatVisible=true,volumeDragging=false,seekHover=false;
static uint64_t seekDuration=0,seekPreview=0,lastSizeCheck=0;
static DWORD mediaW=0,mediaH=0;
static HWND seekTip=nullptr,controlTip=nullptr;
static std::wstring controlTipText;
static void hideSeekTip();
static void hideControlTip();
static void ensureControlTip();
static std::wstring seekTipText;
static bool wanted[150]={};
static std::wstring chatFeedback;static bool chatRecover=false;
static bool roomCanSend=false,followBottom=true,chatDirty=true,anchorPending=false;
static int chatOffset=0,memberOffset=0,chatTotal=0,chatWidth=0,unread=0,anchorInside=0;
static std::wstring anchorId;
struct ChatRow{std::wstring id,name,msg;int y=0,height=0;};
static std::vector<ChatRow> chatRows;
static std::vector<std::wstring> split(const std::wstring&,const std::wstring&);
static int sideWidth(int w){return fullScreen||!chatVisible?0:std::clamp((w*285+500)/1000,270,400);}
static int trayHeight(int){return 72;}
static int viewHeight(){return std::max(0,(int)(roomChat.bottom-roomChat.top));}
static bool viewingChat(){return screen==3&&chatVisible&&!membersOpen&&!fullScreen&&wnd&&!IsIconic(wnd)&&(testHidden||(foreground&&IsWindowVisible(wnd)));}
static int maxChatOffset(){return std::max(0,chatTotal-viewHeight());}
static void rememberAnchor(){
 if(followBottom||anchorPending)return;
 anchorPending=true;anchorId.clear();anchorInside=0;
 for(auto& r:chatRows)if(r.y+r.height>chatOffset){anchorId=r.id;anchorInside=std::max(0,chatOffset-r.y);break;}
}
static void layout();
static void fitVideoWindow(){
 if(!wnd||!video||screen!=3)return;
 DWORD w=0,h=0;if(media_native_size(&w,&h)){mediaW=w;mediaH=h;}else{mediaW=16;mediaH=9;}
 int pw=std::max(1,(int)(playerViewport.right-playerViewport.left)),ph=std::max(1,(int)(playerViewport.bottom-playerViewport.top));
 int vw=pw,vh=ph;
 if((int64_t)pw*mediaH>(int64_t)ph*mediaW)vw=std::max(1,(int)((int64_t)ph*mediaW/mediaH));
 else vh=std::max(1,(int)((int64_t)pw*mediaH/mediaW));
 RECT target{playerViewport.left+(pw-vw)/2,playerViewport.top+(ph-vh)/2,playerViewport.left+(pw-vw)/2+vw,playerViewport.top+(ph-vh)/2+vh};
 if(!EqualRect(&target,&videoFit)){
  RECT old=videoFit;videoFit=target;
  SetWindowPos(video,nullptr,target.left,target.top,vw,vh,SWP_NOZORDER|SWP_NOACTIVATE);
  if(fullScreen)SetWindowRgn(video,nullptr,TRUE);
  else{HRGN shape=CreateRoundRectRgn(0,0,vw+1,vh+1,18,18);if(shape&&!SetWindowRgn(video,shape,TRUE))DeleteObject(shape);}
  if(old.right>old.left)InvalidateRect(wnd,&old,FALSE);
  InvalidateRect(wnd,&playerViewport,FALSE);
 }
 fit_media();
}
static std::wstring timeLabel(uint64_t ms){
 uint64_t sec=ms/1000;wchar_t b[40]={};
 if(sec>=3600)swprintf_s(b,L"%llu:%02llu:%02llu",(unsigned long long)(sec/3600),(unsigned long long)(sec/60%60),(unsigned long long)(sec%60));
 else swprintf_s(b,L"%02llu:%02llu",(unsigned long long)(sec/60),(unsigned long long)(sec%60));
 return b;
}
static const COLORREF normalEdit=RGB(37,40,44),normalSearch=RGB(37,40,44),normalMessage=RGB(37,40,44);
static COLORREF editColor=normalEdit,searchColor=normalSearch,messageColor=normalMessage;
static HBRUSH messageBrush=nullptr;
static Color white(255,246,244,248),muted(255,183,178,193),soft(255,151,149,164),ink(255,23,21,30),
 lavender(255,201,198,250),panel(255,42,43,53),border(255,64,64,78),night(255,8,9,12),green(255,119,210,177);
static Color sysColor(int id){COLORREF c=GetSysColor(id);return Color(255,GetRValue(c),GetGValue(c),GetBValue(c));}
static Color fromRef(COLORREF c){return Color(255,GetRValue(c),GetGValue(c),GetBValue(c));}
static bool windowActive(){return wnd&&IsWindowVisible(wnd)&&!IsIconic(wnd);}

struct Anim{float value=0,from=0,target=0;uint64_t start=0;unsigned duration=0;bool active=false;};
struct Motion{Anim hover,press;};
static Motion motion[150];static bool systemMotion=true,highContrast=false,motionTimer=false;
static int motionOverride=-1,contrastOverride=-1;
static const UINT_PTR MOTION_TIMER=404;
static bool motionEnabled(){return !highContrast&&(motionOverride>=0?motionOverride==1:systemMotion);}
static Color focusAccent(bool bright=false){return highContrast?sysColor(COLOR_HIGHLIGHT):bright?ambient::rgb(0x655044):lavender;}
static Color sceneBase(){return ambient::rgb(sceneTexture?sceneAverage:0x51413D);}
static Color warmField(){return ambient::mix(sceneBase(),ambient::rgb(0x211B1C),.56f);}
static Color warmSurface(){return ambient::mix(sceneBase(),ambient::rgb(0x282022),.32f);}
static Color warmEdge(){return ambient::mix(warmSurface(),ambient::rgb(0xD5BFB0),.33f);}
static Color surfaceColor(Color normal,int role=COLOR_WINDOW){return highContrast?sysColor(role):normal;}
static void updatePalette(){
 white=surfaceColor(ambient::rgb(0xFFF5EC),COLOR_WINDOWTEXT);
 muted=surfaceColor(ambient::rgb(0xF0E3D8),COLOR_WINDOWTEXT);
 soft=surfaceColor(ambient::rgb(0xB6A59C),COLOR_GRAYTEXT);ink=surfaceColor(ambient::rgb(0x352821),COLOR_HIGHLIGHTTEXT);
 lavender=surfaceColor(ambient::rgb(0xF0D0B7),COLOR_HIGHLIGHT);panel=surfaceColor(warmField(),COLOR_WINDOW);border=surfaceColor(warmEdge(),COLOR_WINDOWTEXT);
 night=surfaceColor(ambient::rgb(0x211B1C),COLOR_WINDOW);green=surfaceColor(ambient::rgb(0xAFE0CD),COLOR_WINDOWTEXT);
 auto swapBrush=[](HBRUSH& brush,COLORREF color){HBRUSH next=CreateSolidBrush(color);if(next){HBRUSH old=brush;brush=next;if(old)DeleteObject(old);}};
 auto color=warmField();COLORREF ref=RGB(color.GetR(),color.GetG(),color.GetB());
 editColor=searchColor=messageColor=highContrast?GetSysColor(COLOR_WINDOW):ref;
 swapBrush(fieldBrush,editColor);swapBrush(searchBrush,searchColor);swapBrush(messageBrush,messageColor);
 if(seekTip){SendMessageW(seekTip,TTM_SETTIPBKCOLOR,highContrast?GetSysColor(COLOR_INFOBK):ref,0);SendMessageW(seekTip,TTM_SETTIPTEXTCOLOR,highContrast?GetSysColor(COLOR_INFOTEXT):RGB(255,245,236),0);}
}
static void clearScene(){
 sceneGeneration.fetch_add(1);if(sceneTexture){delete sceneTexture;sceneTexture=nullptr;}if(scenePrevious){delete scenePrevious;scenePrevious=nullptr;}sceneBlend=1.f;
 sceneSource.clear();sceneLocal=false;sceneAverage=0x5B4842;sceneTop=sceneBottom=0;lastSceneRequest=lastSceneTarget=sceneCount=sceneMs=sceneTimestamp=0;sceneFailures=0;
}
extern "C" void gui_ambient_source(const wchar_t* path,int local){
 clearScene();sceneLocal=local!=0;if(sceneLocal&&path)sceneSource=path;updatePalette();
}
extern "C" uint64_t gui_scene_metric(int k){return k==0?sceneCount:k==1?sceneAverage:k==2?sceneMs:k==3?sceneTimestamp:k==4?sceneTop:k==5?sceneBottom:k==6?(uint64_t)sceneFailures:k==7?lastSceneTarget:0;}
static void requestScene(uint64_t at){
 if(screen!=3||!sceneLocal||sceneSource.empty()||testHidden||!windowActive()||highContrast||fullScreen||sceneFailures>=2)return;
 uint64_t now=GetTickCount64();
 // Continuous playback sampling must not compete with background work.
 // A settled paused seek is a distinct event; allow one bounded refresh.
 if(sceneCount&&media_playing()&&(GetForegroundWindow()!=wnd||sceneMs>=650))return;
 if(lastSceneRequest&&(now-lastSceneRequest<std::max<uint64_t>(5000,sceneMs*16)||((at>lastSceneTarget?at-lastSceneTarget:lastSceneTarget-at)<2200&&sceneCount>0)))return;
 if(media_seeking()||sceneBusy.exchange(true))return;
 lastSceneRequest=now;lastSceneTarget=at;auto path=sceneSource;unsigned generation=sceneGeneration.load();HWND target=wnd;
 try{std::thread([path=std::move(path),generation,target,at](){
  uint64_t start=GetTickCount64();auto result=new(std::nothrow) SceneMessage{};
  if(result){
   scene_field::Pixels pixels{};uint64_t ts=0;
   if(media_sample_local_scene(path.c_str(),at,pixels.data(),scene_field::W,scene_field::H,&ts)){
    result->field=scene_field::make(pixels);result->timestamp=ts;
   }
   result->elapsed=GetTickCount64()-start;
   if(generation!=sceneGeneration.load()||!PostMessageW(target,SCENE_READY,generation,(LPARAM)result))delete result;
  }
  sceneBusy.store(false);
 }).detach();}catch(...){sceneBusy.store(false);}
}
static Color blend(Color a,Color b,float q){
 q=std::clamp(q,0.f,1.f);auto mix=[&](BYTE x,BYTE y){return (BYTE)std::lround(x+(float(y)-x)*q);};
 return Color(mix(a.GetA(),b.GetA()),mix(a.GetR(),b.GetR()),mix(a.GetG(),b.GetG()),mix(a.GetB(),b.GetB()));
}
static bool stepAnim(Anim& a,uint64_t now){
 if(!a.active)return false;
 float t=a.duration?std::clamp(float(now-a.start)/a.duration,0.f,1.f):1.f;
 float eased=1.f-(1.f-t)*(1.f-t)*(1.f-t);a.value=a.from+(a.target-a.from)*eased;
 if(t>=1.f){a.value=a.target;a.active=false;}return true;
}
static void startMotionTimer(){
 if(!motionTimer&&windowActive()){motionTimer=SetTimer(wnd,MOTION_TIMER,33,nullptr)!=0;}
}
static void resetMotion(){
 if(motionTimer&&wnd)KillTimer(wnd,MOTION_TIMER);motionTimer=false;hovered=0;if(scenePrevious){delete scenePrevious;scenePrevious=nullptr;sceneBlend=1.f;if(wnd)InvalidateRect(wnd,nullptr,FALSE);}
 for(int i=0;i<150;i++){bool old=motion[i].hover.value>0||motion[i].press.value>0||motion[i].hover.active||motion[i].press.active;motion[i]={};if(old&&ctrl[i])InvalidateRect(ctrl[i],nullptr,FALSE);}
}
static void updateMotionPolicy(){
 BOOL enabled=TRUE;SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION,0,&enabled,0);
 HIGHCONTRASTW hc{sizeof(hc)};SystemParametersInfoW(SPI_GETHIGHCONTRAST,sizeof(hc),&hc,0);
 systemMotion=enabled!=FALSE;highContrast=contrastOverride>=0?contrastOverride==1:(hc.dwFlags&HCF_HIGHCONTRASTON)!=0;
 updatePalette();if(!motionEnabled())resetMotion();
}
static void setAnimation(int id,Anim& a,float target,unsigned duration){
 if(id<0||id>=150||!ctrl[id])return;
 uint64_t now=GetTickCount64();stepAnim(a,now);
 if(a.target==target&&a.active)return;
 a.from=a.value;a.target=target;a.start=now;a.duration=duration;
 if(motionEnabled()&&windowActive()&&std::abs(a.value-target)>0.005f){a.active=true;startMotionTimer();if(!motionTimer){a.value=target;a.active=false;}}
 else{a.value=target;a.active=false;}
 InvalidateRect(ctrl[id],nullptr,FALSE);
}
static void setHovered(int id){
 if(hovered==id)return;int old=hovered;hovered=id;
 if(old>0&&old<150)setAnimation(old,motion[old].hover,0.f,90);
 if(id>0&&id<150)setAnimation(id,motion[id].hover,1.f,110);
}
static void updateMotion(){
 if(!motionEnabled()||!windowActive()){resetMotion();return;}
 uint64_t now=GetTickCount64();bool active=false;
 for(int i=0;i<150;i++){
  bool changed=stepAnim(motion[i].hover,now);changed=stepAnim(motion[i].press,now)||changed;
  if(changed&&ctrl[i])InvalidateRect(ctrl[i],nullptr,FALSE);
  active|=motion[i].hover.active||motion[i].press.active;
 }
 if(scenePrevious){
  float t=std::clamp(float(now-sceneFadeStart)/260.f,0.f,1.f);sceneBlend=1.f-(1.f-t)*(1.f-t)*(1.f-t);
  if(t>=1.f){delete scenePrevious;scenePrevious=nullptr;sceneBlend=1.f;}else active=true;
  InvalidateRect(wnd,nullptr,FALSE);
  for(int id=0;id<150;id++)if(ctrl[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE))InvalidateRect(ctrl[id],nullptr,FALSE);
 }
 if(!active&&motionTimer){KillTimer(wnd,MOTION_TIMER);motionTimer=false;}
}

static void queue(int id){
 if(id==SEND&&((hasDispatchedDraft&&dispatchedDraft.revision==draftRevision)||std::any_of(sendDrafts.begin(),sendDrafts.end(),[](const SendDraft& d){return d.revision==draftRevision;})))return;
 if(id==INVITE_CHANGED&&std::find(events.begin(),events.end(),id)!=events.end())return;if(events.size()<32){events.push_back(id);if(id==SEEK)seekEvents.push_back(slider);if(id==SEND)sendDrafts.push_back({str(MESSAGE),draftRevision});}}
static std::wstring str(int id){if(id<0||id>=150||!ctrl[id])return L"";int n=GetWindowTextLengthW(ctrl[id]);std::wstring s(n+1,L'\0');GetWindowTextW(ctrl[id],s.data(),n+1);s.resize(n);return s;}
static void refresh(){if(wnd)InvalidateRect(wnd,nullptr,FALSE);}
static std::wstring lower(std::wstring v){std::transform(v.begin(),v.end(),v.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});return v;}
static std::wstring mediaTitle(std::wstring v){
 auto q=v.find_first_of(L"?#");if(q!=std::wstring::npos)v.resize(q);
 auto cut=v.find_last_of(L"\\/");if(cut!=std::wstring::npos)v=v.substr(cut+1);
 return v.empty()?L"Видео":v;
}
static std::wstring mediaHeading(std::wstring v){
 auto t=mediaTitle(v);auto dot=t.find_last_of(L'.');
 if(dot!=std::wstring::npos){auto ext=lower(t.substr(dot));if(ext==L".mp4"||ext==L".m4v"||ext==L".wmv")t.resize(dot);}
 return t.empty()?L"Видео":t;
}
struct HomeLayout{int x,y,w,h,leftX,leftW,rightX,rightW,sourceY,inviteY,recentY,demoY;bool compact;};
static HomeLayout homeLayout(int W,int H){
 bool compact=W<900,recent=!str(RECENT).empty();int w=compact?W-32:std::min(920,W-56),x=(W-w)/2;
 int h=std::min(H-chromeHeight(W)-32,compact?(recent?430:380):recent?430:365);
 int y=chromeHeight(W)+16+std::max(0,(H-chromeHeight(W)-32-h)/3);
 int margin=24,leftX=x+margin,leftW=compact?w-2*margin:((w-2*margin-36)*58/100);
 int rightX=compact?leftX:leftX+leftW+36,rightW=x+w-margin-rightX;
 int sourceY=y+(compact?84:98),inviteY=compact?y+194:sourceY;
 int recentY=compact?y+310:y+298;
 int demoY=compact?y+(recent?361:301):y+(recent?355:288);
 return {x,y,w,h,leftX,leftW,rightX,rightW,sourceY,inviteY,recentY,demoY,compact};
}
static bool localFileAvailable(const std::wstring& path,bool fixedOnly=false){
 if(path.size()<4||path.size()>3500||path[1]!=L':'||(path[2]!=L'\\'&&path[2]!=L'/'))return false;
 wchar_t drive[4]={path[0],L':',L'\\',0};UINT type=GetDriveTypeW(drive);if(type!=DRIVE_FIXED&&(fixedOnly||(type!=DRIVE_REMOVABLE&&type!=DRIVE_CDROM)))return false;
 DWORD attr=GetFileAttributesW(path.c_str());return attr!=INVALID_FILE_ATTRIBUTES&&!(attr&FILE_ATTRIBUTE_DIRECTORY);
}
static void roundpath(GraphicsPath& p,RectF a,float r){
 r=std::min(r,std::min(a.Width,a.Height)/2);float d=r*2;
 if(r<0.5f){p.AddRectangle(a);return;}p.AddArc(a.X,a.Y,d,d,180,90);p.AddArc(a.GetRight()-d,a.Y,d,d,270,90);
 p.AddArc(a.GetRight()-d,a.GetBottom()-d,d,d,0,90);p.AddArc(a.X,a.GetBottom()-d,d,d,90,90);p.CloseFigure();
}
static void rounded(Graphics& g,RectF a,float r,Color c){GraphicsPath p;roundpath(p,a,r);SolidBrush b(c);g.FillPath(&b,&p);}
static void outline(Graphics& g,RectF a,float r,Color c,float n=1){GraphicsPath p;roundpath(p,a,r);Pen b(c,n);g.DrawPath(&b,&p);}
// B: all interaction surfaces are flat semantic graphite; tint only the video letterbox.
static void material(Graphics& g,RectF a,float radius,Color top,Color /*bottom*/,Color edge=Color(0,0,0,0),bool selected=false){
 if(a.Width<=0||a.Height<=0)return;
 if(highContrast){rounded(g,a,radius,sysColor(selected?COLOR_HIGHLIGHT:COLOR_BTNFACE));outline(g,RectF(a.X+.5f,a.Y+.5f,std::max(1.f,a.Width-1),std::max(1.f,a.Height-1)),radius,sysColor(selected?COLOR_HIGHLIGHTTEXT:COLOR_BTNTEXT));return;}
 rounded(g,a,radius,top);if(edge.GetA())outline(g,RectF(a.X+.5f,a.Y+.5f,a.Width-1,a.Height-1),radius,edge);
}
static void tinted(Graphics& g,RectF a,float radius,float hover,float press,bool selected=false){
 Color fill=blend(blend(warmField(),ambient::mix(warmSurface(),ambient::rgb(0xD7BAA5),.18f),hover),ambient::mix(warmSurface(),ambient::rgb(0xFFF0E1),.24f),press);
 material(g,a,radius,fill,fill,warmEdge(),selected);
}
static void box(Graphics& g,float x,float y,float w,float h,Color c){SolidBrush b(c);g.FillRectangle(&b,x,y,w,h);}
static void line(Graphics& g,float x,float y,float x2,float y2,Color c,float n=1){Pen p(c,n);p.SetStartCap(LineCapRound);p.SetEndCap(LineCapRound);g.DrawLine(&p,x,y,x2,y2);}
static void circle(Graphics& g,float x,float y,float r,Color c){SolidBrush b(c);g.FillEllipse(&b,x-r,y-r,2*r,2*r);}
static void ring(Graphics& g,float x,float y,float r,Color c,float n=1.8f){Pen p(c,n);g.DrawEllipse(&p,x-r,y-r,2*r,2*r);}
static void textStyled(Graphics& g,const std::wstring& s,RectF r,float size,Color c,int weight,int align=0,bool wrap=false){
 if(s.empty()||r.Width<=0||r.Height<=0)return;
 Font* face=fontFor(size,weight);if(!face)return;
 SolidBrush brush(c);StringFormat fmt(StringFormat::GenericTypographic());
 fmt.SetAlignment(align==1?StringAlignmentCenter:align==2?StringAlignmentFar:StringAlignmentNear);
 fmt.SetLineAlignment(wrap?StringAlignmentNear:StringAlignmentCenter);
 fmt.SetFormatFlags(wrap?StringFormatFlagsLineLimit:StringFormatFlagsNoWrap|StringFormatFlagsLineLimit);
 fmt.SetTrimming(StringTrimmingEllipsisCharacter);g.DrawString(s.c_str(),(INT)s.size(),face,r,&fmt,&brush);
}
static void text(Graphics& g,const std::wstring& s,RectF r,float size,Color c,bool bold=false,int align=0,bool wrap=false){textStyled(g,s,r,size,c,bold?(size>=18.f?2:1):0,align,wrap);}
static void chatFormat(StringFormat& fmt){
 // The exact same flags, font and width must be used to measure and paint.
 fmt.SetFormatFlags(0);fmt.SetTrimming(StringTrimmingNone);
}
// One original 24x24 path family; native HWND hit targets stay unchanged.
using rave_glyph::Glyph;
static void icon(Graphics& g,int id,float x,float y,float size,Color c){
 Glyph v=Glyph::Local;
 if(id==CREATE||id==HOME_NEW)v=Glyph::Plus;
 else if(id==LOCAL)v=Glyph::Folder;
 else if(id==DIRECT_URL)v=Glyph::Globe;
 else if(id==HOME_JOIN||id==JOIN||id==COPY||id==HOME_INVITE_CTA)v=Glyph::Link;
 else if(id==BACK)v=Glyph::SkipBack;
 else if(id==FWD)v=Glyph::SkipForward;
 else if(id==PLAY)v=(str(PLAY).find(L"Пауза")!=std::wstring::npos||str(PLAY).find(L"Pause")!=std::wstring::npos)?Glyph::Pause:Glyph::Play;
 else if(id==CANCEL||id==LEAVE)v=Glyph::Back;
 else if(id==SEARCH_CLEAR)v=Glyph::Close;
 else if(id==SEND)v=Glyph::Send;
 else if(id==MENU)v=Glyph::Menu;
 else if(id==MUTE)v=(media_muted_value()||media_volume_value()==0)?Glyph::Mute:Glyph::Volume;
 else if(id==FULL)v=Glyph::Fullscreen;
 else if(id==CHAT_VIS)v=Glyph::Sidebar;
 else if(id==ADVANCED)v=advanced?Glyph::ChevronUp:Glyph::ChevronDown;
 else if(id==MEMBER_TOGGLE||id==CHAT_TAB)v=Glyph::Chat;
 rave_glyph::draw(g,v,x,y,size,c);
}
static void captionIcon(Graphics& g,int id,float x,float y,Color c){
 Glyph glyph=id==WIN_MIN?Glyph::Minimize:id==WIN_MAX?(IsZoomed(wnd)?Glyph::Restore:Glyph::Maximize):Glyph::Close;
 rave_glyph::draw(g,glyph,x,y,16,c);
}
static void setupGraphics(Graphics& g){g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetPixelOffsetMode(PixelOffsetModeHighQuality);g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);}
static LRESULT CALLBACK button_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 int id=GetDlgCtrlID(h);
 if(m==WM_MOUSEMOVE&&IsWindowEnabled(h)){
  if(hovered!=id){setHovered(id);ensureControlTip();TRACKMOUSEEVENT t{sizeof(t),TME_LEAVE,h,0};TrackMouseEvent(&t);}
 }
 if(m==WM_MOUSELEAVE&&hovered==id)setHovered(0);
 if(m==WM_SETCURSOR&&IsWindowEnabled(h)&&id!=WIN_MIN&&id!=WIN_MAX&&id!=WIN_CLOSE){SetCursor(LoadCursor(nullptr,IDC_HAND));return TRUE;}
 if(m==WM_LBUTTONDOWN&&IsWindowEnabled(h))setAnimation(id,motion[id].press,1.f,70);
 if(m==WM_LBUTTONUP||m==WM_CANCELMODE||m==WM_CAPTURECHANGED||m==WM_KILLFOCUS)setAnimation(id,motion[id].press,0.f,100);
 if(m==WM_ENABLE&&!a){if(hovered==id)setHovered(0);motion[id]={};InvalidateRect(h,nullptr,FALSE);}
 return DefSubclassProc(h,m,a,b);
}
static LRESULT CALLBACK edit_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 if(m==WM_PAINT){
  LRESULT v=DefSubclassProc(h,m,a,b);int id=GetDlgCtrlID(h);
  const wchar_t* cue=id==MESSAGE?L"Сообщение…":id==PATH?L"Файл или HTTPS-ссылка":id==INVITE?L"Вставьте ссылку-приглашение":id==SEARCH?L"Найти видео":nullptr;
  if(id==PATH&&GetFocus()!=h){
   std::wstring path=str(PATH);
   if(path.size()>3&&path[1]==L':'&&(path[2]==L'\\'||path[2]==L'/')){
    auto title=path.substr(path.find_last_of(L"\\/")+1);HDC dc=GetDC(h);RECT r;GetClientRect(h,&r);FillRect(dc,&r,fieldBrush);r.left+=12;r.right-=12;
    SetTextColor(dc,highContrast?GetSysColor(COLOR_WINDOWTEXT):RGB(255,245,236));SetBkMode(dc,TRANSPARENT);
    HGDIOBJ prev=SelectObject(dc,font);DrawTextW(dc,title.c_str(),-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);SelectObject(dc,prev);ReleaseDC(h,dc);return v;
   }
  }
  if(cue&&GetWindowTextLengthW(h)==0){
   HDC dc=GetDC(h);RECT r;GetClientRect(h,&r);
   if(cue&&GetWindowTextLengthW(h)==0&&GetFocus()!=h){r.left+=id==MESSAGE?8:12;SetTextColor(dc,highContrast?GetSysColor(COLOR_WINDOWTEXT):RGB(220,203,190));SetBkMode(dc,TRANSPARENT);HFONT actual=(HFONT)SendMessageW(h,WM_GETFONT,0,0);HGDIOBJ prev=SelectObject(dc,actual?actual:font);DrawTextW(dc,cue,-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);SelectObject(dc,prev);}
   ReleaseDC(h,dc);
  }return v;
 }
 if(m==WM_SETFOCUS||m==WM_KILLFOCUS){InvalidateRect(h,nullptr,TRUE);RECT r;GetWindowRect(h,&r);MapWindowPoints(nullptr,wnd,(POINT*)&r,2);InflateRect(&r,40,12);InvalidateRect(wnd,&r,FALSE);}
 return DefSubclassProc(h,m,a,b);
}
static HWND child(const wchar_t* cls,const wchar_t* t,int id,DWORD style,DWORD ex=0){
 auto h=CreateWindowExW(ex,cls,t,WS_CHILD|style,0,0,1,1,wnd,(HMENU)(INT_PTR)id,instance,nullptr);if(id>=0&&id<150)ctrl[id]=h;SendMessageW(h,WM_SETFONT,(WPARAM)font,TRUE);return h;
}
static HWND edit(int id,DWORD flags,int lim,const wchar_t* hint=nullptr){
 HWND h=child(L"EDIT",L"",id,WS_TABSTOP|flags);SendMessageW(h,EM_LIMITTEXT,lim,0);if(id==MESSAGE&&messageFont)SendMessageW(h,WM_SETFONT,(WPARAM)messageFont,TRUE);const int margin=id==MESSAGE?8:12;SendMessageW(h,EM_SETMARGINS,EC_LEFTMARGIN|EC_RIGHTMARGIN,MAKELPARAM(margin,margin));if(hint||id==NAME||id==ADDRESS)SetWindowSubclass(h,edit_sub,1,0);return h;
}
static HWND btn(int id,const wchar_t* t){auto h=child(L"BUTTON",t,id,WS_TABSTOP|BS_OWNERDRAW);SetWindowSubclass(h,button_sub,1,0);return h;}
static void place(int id,int x,int y,int w,int h,bool visible=true){
 if(!ctrl[id])return;wanted[id]=visible;MoveWindow(ctrl[id],x,y,std::max(1,w),std::max(1,h),FALSE);
 bool shown=(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)!=0;
 if(shown!=visible)ShowWindow(ctrl[id],visible?SW_SHOWNA:SW_HIDE);
}
static constexpr float chatPx=16.f;
static int wrapHeight(Graphics& g,const std::wstring& value,int width){
 Font* f=fontFor(chatPx,0);if(!f)return 22;
 StringFormat fmt(StringFormat::GenericTypographic());chatFormat(fmt);RectF measured{};
 g.MeasureString(value.c_str(),(INT)value.size(),f,RectF(0,0,(float)std::max(20,width),4000),&fmt,&measured);
 return std::max(20,(int)std::ceil(measured.Height)+2);
}
static void wrappedText(Graphics& g,const std::wstring& value,RectF rect){
 Font* f=fontFor(chatPx,0);if(!f)return;StringFormat fmt(StringFormat::GenericTypographic());chatFormat(fmt);
 SolidBrush brush(white);g.DrawString(value.c_str(),(INT)value.size(),f,rect,&fmt,&brush);
}
static void measureChat(int width){
 width=std::max(32,width);
 if(chatDirty||width!=chatWidth){
  rememberAnchor();HDC dc=GetDC(wnd);int y=0;
  {
   Graphics g(dc);setupGraphics(g);
   for(auto& r:chatRows){r.y=y;r.height=std::max(44,22+wrapHeight(g,r.msg,width)+11);y+=r.height;}
  }
  ReleaseDC(wnd,dc);chatTotal=y;chatWidth=width;chatDirty=false;
 }
 if(followBottom){chatOffset=maxChatOffset();if(viewingChat())unread=0;}
 else{
  if(anchorPending){
   auto it=std::find_if(chatRows.begin(),chatRows.end(),[](const ChatRow& r){return r.id==anchorId;});
   chatOffset=it==chatRows.end()?0:it->y+std::min(anchorInside,std::max(0,it->height-1));
  }
  chatOffset=std::clamp(chatOffset,0,maxChatOffset());if(!unread&&chatOffset==maxChatOffset())followBottom=true;
 }
 anchorPending=false;anchorId.clear();
}
static bool validDrop(const std::wstring& path){
 if(path.size()<4||path.size()>3500||path[1]!=L':'||(path[2]!=L'\\'&&path[2]!=L'/'))return false;
 wchar_t drive[4]={path[0],L':',L'\\',0};UINT type=GetDriveTypeW(drive);
 if(type!=DRIVE_FIXED&&type!=DRIVE_REMOVABLE&&type!=DRIVE_CDROM)return false;
 auto pos=path.find_last_of(L'.');if(pos==std::wstring::npos)return false;
 auto ext=lower(path.substr(pos));if(ext!=L".mp4"&&ext!=L".m4v"&&ext!=L".wmv")return false;
 DWORD attr=GetFileAttributesW(path.c_str());return attr!=INVALID_FILE_ATTRIBUTES&&!(attr&FILE_ATTRIBUTE_DIRECTORY);
}
static bool acceptDrop(const std::wstring& path,unsigned count){
 if(screen!=0||count!=1||!validDrop(path))return false;
 SetWindowTextW(ctrl[PATH],path.c_str());queue(HOME_DROP);return true;
}
struct SetupGeometry{int width,x,y;};
static SetupGeometry setupGeometry(int W,int H){int fw=std::min(540,W-70);return {fw,(W-fw)/2,74+std::min(24,std::max(0,H-520)/6)};}
static void fieldEdit(int id,int x,int top,int w,int h=44){int eh=std::clamp((id==MESSAGE?messageLineHeight:editLineHeight)+5,22,h-8);fieldHit[id]={x-3,top,x+w+3,top+h};place(id,x,top+(h-eh)/2+(id==MESSAGE?0:3),w,eh);}
static void layout(){
 if(!wnd||!ctrl[PATH])return;RECT r;GetClientRect(wnd,&r);int W=r.right,H=r.bottom;
 std::fill(wanted,wanted+150,false);std::fill(fieldHit,fieldHit+150,RECT{});
 if(screen==0){
  auto h=homeLayout(W,H);bool recent=!str(RECENT).empty()&&localFileAvailable(str(RECENT));int sw=h.leftW;
  if(h.compact){
   int first=(sw-12)*45/100;
   place(LOCAL,h.leftX,h.sourceY,first,58);place(DIRECT_URL,h.leftX+first+12,h.sourceY,sw-first-12,58);
   place(HOME_JOIN,h.leftX+sw-224,h.inviteY+4,224,48);place(HOME_RECENT,h.leftX,h.recentY,sw,42,recent);
  }else{
   place(LOCAL,h.leftX,h.sourceY,sw,60);place(DIRECT_URL,h.leftX,h.sourceY+72,sw,60);
   place(HOME_JOIN,h.rightX,h.inviteY,h.rightW,60);place(HOME_RECENT,h.leftX,h.recentY,sw,44,recent);
  }
  place(HOME_SAMPLE,h.leftX,h.demoY,240,36,localFileAvailable(demoFile));
 }else if(screen==1||screen==2){
  auto form=setupGeometry(W,H);int fw=form.width,x=form.x,y=form.y;
  place(CANCEL,12,(chromeHeight(W)-42)/2,42,42);
  if(screen==2){
   fieldEdit(INVITE,x+8,y+56,fw-16);
   if(joinMode==1){
    fieldEdit(NAME,x+8,y+130,fw-16);
    fieldEdit(PATH,x+8,y+204,fw-129);place(BROWSE,x+fw-110,y+204,105,44);
    place(JOIN,x+5,y+268,fw-10,44);
   }else if(joinMode==2){
    place(OPEN_OFFICIAL,x+5,y+150,fw-10,44);
   }
  }else{
   fieldEdit(PATH,x+8,y+56,fw-129);place(BROWSE,x+fw-110,y+56,105,44);
   fieldEdit(NAME,x+8,y+130,fw-16);
   int half=(fw-16)/2;place(MODE_PC,x+5,y+208,half,36);place(MODE_LAN,x+5+half+6,y+208,half,36);
   place(ADVANCED,x+5,y+248,fw-10,28);if(advanced)fieldEdit(ADDRESS,x+8,y+298,fw-16);
   place(CREATE,x+5,y+(advanced?354:292),fw-10,44);
  }
 }else{
   int side=sideWidth(W),rx=W-side,left=rx,th=trayHeight(left),ch=chromeHeight(W),pad=fullScreen?0:12;
   if(!fullScreen){
    place(LEAVE,12,(ch-42)/2,42,42);
    std::wstring toggle=chatVisible?L"Скрыть чат":(unread>0?L"Чат ("+std::to_wstring(unread)+L")":L"Показать чат");
    if(str(CHAT_VIS)!=toggle)SetWindowTextW(ctrl[CHAT_VIS],toggle.c_str());
    place(CHAT_VIS,W-260,(ch-40)/2,148,40);
    if(side>0){
     place(COPY,W-144,ch+10,128,40);EnableWindow(ctrl[COPY],roomStatusKind==1&&!str(INVITE).empty());
     place(MEMBER_TOGGLE,rx+16,ch+10,side-168,40,!membersOpen);
     place(CHAT_TAB,rx+16,ch+10,side-168,40,membersOpen);
     const int noticeH=!membersOpen&&!chatFeedback.empty()?26:0;
     int top=ch+115;bool jump=!membersOpen&&!followBottom&&(chatTotal>std::max(0,H-66-noticeH-top)||unread>0);
     if(!membersOpen){
      fieldEdit(MESSAGE,rx+20,H-58,side-86,44);place(SEND,W-59,H-56,40,40);
      place(CHAT_BOTTOM,rx+30,H-100-noticeH,side-60,30,jump);
      place(CHAT_RECOVER,W-126,H-93,104,25,noticeH&&chatRecover);
     }
     roomChat={rx+12,top,W-10,std::max(top+1,H-(membersOpen?16:(jump?106:68)+noticeH))};
     measureChat(side-76);
     int maxMembers=std::max(0,(int)split(str(MEMBERS),L"\r\n").size()*44-viewHeight());memberOffset=std::clamp(memberOffset,0,maxMembers);
    }else roomChat={0,0,0,0};
   }else roomChat={0,0,0,0};
   int top=fullScreen?0:ch+48+(roomStatusKind==2?48:0);
   int inset=fullScreen?0:24;playerViewport={inset,top,std::max(inset+1,left-inset),std::max(top+1,H-th-pad)};
   fitVideoWindow();ShowWindow(video,SW_SHOWNA);
   int vol=left<560?50:88,cy=H-(fullScreen?44:52);
   int rail=fullScreen?8:24;place(PLAY,rail,cy,38,40);place(BACK,rail+42,cy,39,40);place(FWD,rail+85,cy,39,40);
   place(FULL,left-rail-38,cy,38,40);place(VOLUME,left-rail-42-vol,cy,vol,40);place(MUTE,left-rail-82-vol,cy,38,40);
   int seekPad=fullScreen?rail:rail-6;place(SEEK,seekPad,H-(fullScreen?69:79),left-2*seekPad,23);
   timeRect={rail+130,cy,std::max(rail+198,left-rail-82-vol-4),cy+40};

 }
 if(screen!=3&&video)ShowWindow(video,SW_HIDE);
 if(!fullScreen){const int y=(chromeHeight(W)-32)/2;place(WIN_MIN,W-102,y,31,32);place(WIN_MAX,W-68,y,31,32);place(WIN_CLOSE,W-34,y,31,32);}
 for(int id=0;id<150;id++)if(ctrl[id]&&!wanted[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE))ShowWindow(ctrl[id],SW_HIDE);
 refresh();
}
static void background(Graphics& g,int W,int H){
 if(highContrast){box(g,0,0,W,H,night);return;}
 if(fullScreen){box(g,0,0,W,H,ambient::rgb(0x08080A));return;}
 if(screen==3&&sceneTexture){
  g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
  ImageAttributes edge;edge.SetWrapMode(WrapModeTileFlipXY);
  if(scenePrevious&&sceneBlend<1.f){
   g.DrawImage(scenePrevious,Rect(0,0,W,H),0,0,scene_field::W,scene_field::H,UnitPixel,&edge);
   ColorMatrix cm={{{1,0,0,0,0},{0,1,0,0,0},{0,0,1,0,0},{0,0,0,sceneBlend,0},{0,0,0,0,1}}};
   edge.SetColorMatrix(&cm);
  }
  g.DrawImage(sceneTexture,Rect(0,0,W,H),0,0,scene_field::W,scene_field::H,UnitPixel,&edge);
  LinearGradientBrush scrim(PointF(0,0),PointF(0,(float)std::max(1,H)),Color(8,20,14,17),Color(66,16,12,16));
  g.FillRectangle(&scrim,0,0,W,H);
 }else{
  LinearGradientBrush wash(PointF(0,0),PointF(0,(float)std::max(1,H)),ambient::rgb(0x745E54),ambient::rgb(0x21191C));
  Color colors[]={ambient::rgb(0x745E54),ambient::rgb(0x4F3B3A),ambient::rgb(0x32272C),ambient::rgb(0x21191C)};REAL stops[]={0.f,.38f,.74f,1.f};
  wash.SetInterpolationColors(colors,stops,4);wash.SetWrapMode(WrapModeTileFlipXY);g.FillRectangle(&wash,0,0,W,H);
 }
}
static void header(Graphics& g,int W,bool caption=false){
 if(fullScreen)return;int ch=chromeHeight(W);
 if(highContrast)box(g,0,0,W,ch,night);
 bool compact=screen==3&&W<900;int markX=compact?62:(W/2-126),markW=compact?190:252;
 textStyled(g,L"Rave-Rust",RectF(markX,0,markW,ch),screen==3?22.f:25.f,white,1,compact?0:1);
 if(caption){captionIcon(g,WIN_MIN,W-86.5f,ch/2.f,white);captionIcon(g,WIN_MAX,W-52.5f,ch/2.f,white);captionIcon(g,WIN_CLOSE,W-18.5f,ch/2.f,white);}
 if(screen!=3)line(g,20,ch-1,W-20,ch-1,highContrast?border:Color(50,255,237,220));
}
static void homeSurfaces(Graphics& g,int W,int H){
 auto h=homeLayout(W,H);rounded(g,RectF(h.x,h.y,h.w,h.h),16,highContrast?night:Color(115,20,15,20));
 if(!highContrast)outline(g,RectF(h.x+.5f,h.y+.5f,h.w-1,h.h-1),16,Color(58,255,237,221));
 if(!h.compact)line(g,h.rightX-18,h.y+24,h.rightX-18,h.y+h.h-24,highContrast?border:Color(44,255,237,220));
}
static Color trayTop(){return surfaceColor(warmField(),COLOR_WINDOW);}
static Color trayBottom(){return trayTop();}
static void roomSurfaces(Graphics& g,int W,int H){
 int side=sideWidth(W),rx=W-side,ch=chromeHeight(W);
 if(fullScreen){box(g,0,H-72,W,72,surfaceColor(ambient::rgb(0x181318),COLOR_WINDOW));return;}
 rounded(g,RectF(12,ch+5,std::max(1,rx-24),std::max(1,H-ch-15)),14,highContrast?night:Color(70,17,12,14));
 if(side>0){
  if(!highContrast)rounded(g,RectF(rx+6.f,ch+5.f,side-15.f,117),13,Color(22,13,10,13));
  if(!membersOpen){rounded(g,RectF(rx+16.f,H-58.f,side-32.f,44),18,fromRef(messageColor));
   if(highContrast)outline(g,RectF(rx+16.5f,H-57.5f,side-33.f,43),18,border);}
 }
}
static Color trayColor(int /*y*/,int /*H*/){return trayTop();}
static void drawHome(Graphics& g,int W,int H){
 auto h=homeLayout(W,H);homeSurfaces(g,W,H);
 text(g,L"Смотреть вместе",RectF(h.leftX,h.y+(h.compact?12:24),h.leftW,34),22,white,true);
 text(g,L"Выберите видео, чтобы создать приватную комнату.",RectF(h.leftX,h.y+(h.compact?46:61),h.leftW,25),15,muted);
 if(h.compact){
  rave_glyph::draw(g,Glyph::Drop,h.leftX+11,h.y+165,19,muted);
  text(g,L"Можно перетащить видео прямо в окно.",RectF(h.leftX+29,h.y+152,h.leftW-29,26),14,muted);
  line(g,h.leftX,h.y+184,h.leftX+h.leftW,h.y+184,highContrast?border:Color(65,255,237,220));
  text(g,L"Уже есть приглашение?",RectF(h.leftX,h.inviteY,h.leftW-240,28),18,white,true);
  text(g,L"Вставьте ссылку-приглашение.",RectF(h.leftX,h.inviteY+29,h.leftW-240,25),14,muted);
  text(g,L"Ссылки Rave открываются отдельно.",RectF(h.leftX,h.y+252,h.leftW,24),13,muted);
 }else{
  rave_glyph::draw(g,Glyph::Drop,h.leftX+11,h.y+248,20,muted);
  text(g,L"Можно перетащить видео прямо в окно.",RectF(h.leftX+29,h.y+235,h.leftW-29,26),14,muted);
  text(g,L"Уже есть приглашение?",RectF(h.rightX,h.y+24,h.rightW,34),22,white,true);
  text(g,L"Вставьте ссылку-приглашение.",RectF(h.rightX,h.y+61,h.rightW,25),15,muted);
  text(g,L"Ссылки Rave откроются отдельно\nв Rave или браузере.",RectF(h.rightX,h.y+173,h.rightW,48),14,muted,false,0,true);
  line(g,h.rightX,h.y+232,h.rightX+h.rightW,h.y+232,highContrast?border:Color(63,255,237,220));
  rave_glyph::draw(g,Glyph::Lock,h.rightX+10,h.y+258,18,white);
  text(g,L"Только по приглашению",RectF(h.rightX+27,h.y+244,h.rightW-27,28),15,white,true);
  text(g,L"Синхронизация просмотра, а не передача файла.",RectF(h.rightX,h.y+282,h.rightW,49),14,muted,false,0,true);
 }
 if(wanted[HOME_RECENT])text(g,L"Недавнее видео",RectF(h.leftX,h.recentY-24,h.leftW,22),13,muted);
 auto status=str(STATUS);if(!status.empty())text(g,status,RectF(h.leftX,H-22,h.leftW,22),12,white);
}
static void setupSurfaces(Graphics& g,int W,int H){
 auto form=setupGeometry(W,H);int bottom=std::min(H-9,form.y+(screen==1?(advanced?446:(str(STATUS).empty()?368:384)):joinMode==1?365:joinMode==2?255:183));
 rounded(g,RectF(form.x-20,chromeHeight(W)+8,form.width+40,std::max(80,bottom-chromeHeight(W)-8)),16,highContrast?night:Color(115,20,15,20));
}
static void drawSetup(Graphics& g,int W,int H){
 auto form=setupGeometry(W,H);int fw=form.width,x=form.x,y=form.y,bottom=0;setupSurfaces(g,W,H);
 text(g,screen==1?L"Создать комнату":L"Войти по приглашению",RectF(x+5,y-(W>=900?6:0),fw-10,32),22,white,true);
 auto label=[&](const wchar_t* t,int yy){text(g,t,RectF(x+5,yy,fw-10,20),14,muted);};
 auto field=[&](int id,int yy,int wi){RectF a(x+5.f,(float)yy,(float)wi,44);rounded(g,a,10,fromRef(editColor));outline(g,RectF(a.X+.5f,a.Y+.5f,a.Width-1,a.Height-1),10,GetFocus()==ctrl[id]?focusAccent():border,GetFocus()==ctrl[id]?2.f:1.f);};
 if(screen==2){
  label(L"Ссылка-приглашение",y+34);field(INVITE,y+56,fw-10);
  if(joinMode==1){
   label(L"Имя",y+108);field(NAME,y+130,fw-10);
   label(L"То же видео, что в комнате",y+182);field(PATH,y+204,fw-123);
   bottom=y+312;
  }else if(joinMode==2){
   text(g,L"Ссылка Rave: rave.link / rave.watch",RectF(x+5,y+105,fw-10,21),15,white,true);
   text(g,L"Windows передаст ссылку в Rave или браузер.",RectF(x+5,y+126,fw-10,22),13,muted);
   bottom=y+198;
  }else{
   if(joinMode==0)text(g,L"Вставьте ссылку Rave-Rust, rave.link или rave.watch. Мы покажем подходящий способ входа.",RectF(x+5,y+110,fw-10,55),14,muted,false,0,true);
   bottom=y+104;
  }
 }else{
  label(L"Видео или HTTPS-ссылка",y+34);field(PATH,y+56,fw-123);
  label(L"Ваше имя",y+108);field(NAME,y+130,fw-10);
  label(L"Доступ к комнате (для другого ПК — локальная сеть)",y+184);
  if(advanced){label(L"IP и порт комнаты",y+279);field(ADDRESS,y+298,fw-10);}
  bottom=y+(advanced?398:336);
 }
 auto status=str(STATUS);if(!status.empty())text(g,status,RectF(x+5,bottom+6,fw-10,std::max(0,H-bottom-12)),14,screen==2&&joinMode==3?surfaceColor(Color(255,250,193,145),COLOR_WINDOWTEXT):muted,false,0,true);
}

static std::vector<std::wstring> split(const std::wstring& s,const std::wstring& delim){
 std::vector<std::wstring> v;size_t p=0;while(p<s.size()){auto n=s.find(delim,p);if(n==std::wstring::npos)n=s.size();if(n>p)v.push_back(s.substr(p,n-p));p=n+delim.size();}return v;
}
static std::wstring trim(std::wstring n){auto a=n.find_first_not_of(L" \t");if(a==std::wstring::npos)return L"";return n.substr(a,n.find_last_not_of(L" \t")-a+1);}
static Color avatarColor(const std::wstring& n){unsigned h=2166136261;for(auto c:n)h=(h^c)*16777619;Color palette[]={Color(255,111,103,184),Color(255,66,135,155),Color(255,161,91,135),Color(255,82,141,123),Color(255,175,126,99)};return highContrast?sysColor(COLOR_HIGHLIGHT):palette[h%5];}
static void avatar(Graphics& g,const std::wstring& name,float x,float y,float r){
 circle(g,x,y,r,avatarColor(name));size_t n=!name.empty()&&name[0]>=0xD800&&name[0]<=0xDBFF&&name.size()>1&&name[1]>=0xDC00&&name[1]<=0xDFFF?2:1;std::wstring ch=name.empty()?L"?":name.substr(0,n);text(g,ch,RectF(x-r,y-r,2*r,2*r),r*1.13f,highContrast?sysColor(COLOR_HIGHLIGHTTEXT):white,true,1);
}
static void drawRoom(Graphics& g,int W,int H){
 int side=sideWidth(W),rx=W-side,ch=chromeHeight(W);roomSurfaces(g,W,H);
 if(!fullScreen){
  auto members=split(str(MEMBERS),L"\r\n");
  bool problem=roomStatusKind!=1&&roomStatusKind!=2;int statusW=std::min(176,std::max(144,rx/3));
  text(g,mediaHeading(str(PATH)),RectF(24,ch+10,std::max(1,rx-48-(problem?statusW:0)),32),18,white,true);
  if(roomStatusKind!=1){
   auto st=str(STATUS);
   if(roomStatusKind==2)text(g,st,RectF(24,ch+48,std::max(1,rx-48),47),14,surfaceColor(ambient::rgb(0xFFE1A8),COLOR_WINDOWTEXT),false,0,true);
   else{text(g,st,RectF(rx-24-statusW,ch+10,statusW,32),13,roomStatusKind==3?surfaceColor(ambient::rgb(0xFFE1A8),COLOR_WINDOWTEXT):muted,false,2);}
  }
  if(side>0){
   auto who=[](const std::wstring& raw){size_t p=raw.find(L"] ");return p==std::wstring::npos?raw:trim(raw.substr(p+2));};
   if(members.empty())text(g,L"Ожидаем участников…",RectF(rx+16,ch+55,side-32,25),14,muted);
   else{
    int shown=std::min((int)members.size(),2),xx=rx+16,end=W-15-(members.size()>2?30:0);
    for(int i=0;i<shown;i++){
     auto n=who(members[i]);int remain=end-xx,cell=(i+1==shown?remain:std::min(std::clamp(46+(int)n.size()*8,92,146),remain/(shown-i)));
     avatar(g,n,xx+14,ch+69.f,14);
     text(g,n,RectF(xx+34,ch+55,std::max(20,cell-40),28),14,roomStatusKind==1?white:muted,false);
     xx+=cell;
    }
    if(members.size()>2)text(g,L"+"+std::to_wstring(members.size()-2),RectF(W-43,ch+59,30,24),13,muted,false,2);
   }
   auto inv=str(INVITE);bool here=inv.rfind(L"rave-rust://join/127.",0)==0||inv.rfind(L"rave-rust://join/[::1]",0)==0;
   rave_glyph::draw(g,Glyph::Lock,rx+24.f,ch+99.f,15,muted);
   text(g,here?(side<290?L"По приглашению · Этот ПК":L"По приглашению · Только этот ПК"):L"По приглашению",RectF(rx+38,ch+89,side-53,25),13,muted);
   line(g,rx+14,ch+114,W-14,ch+114,highContrast?border:Color(53,255,237,220));
  GraphicsState stateClip=g.Save();
  g.SetClip(RectF((float)roomChat.left,(float)roomChat.top,(float)(roomChat.right-roomChat.left),(float)viewHeight()));
  if(membersOpen){
   int yy=roomChat.top+8-memberOffset;
   if(members.empty())text(g,L"Ожидаем участников…",RectF(rx+14,(float)yy,side-28,28),14,muted);
   for(auto raw:members){
    if(yy+44>roomChat.top&&yy<roomChat.bottom){
     size_t p=raw.find(L"] ");auto n=p==std::wstring::npos?raw:trim(raw.substr(p+2));
     avatar(g,n,rx+28.f,yy+15,12);text(g,n,RectF(rx+48,(float)yy,side-64,21),14,white,true);
     text(g,raw.find(L"[Host]")==0?L"Ведущий":L"Зритель",RectF(rx+48,yy+19.f,side-64,18),12,muted);
    }yy+=44;
   }
  }else if(chatRows.empty()){
   if(members.size()==1&&roomStatusKind==1){text(g,L"Позови кого-нибудь",RectF(rx+16,roomChat.top+25.f,side-32,30),19,white,true);text(g,L"Отправь приглашение тому, с кем хочешь смотреть.",RectF(rx+16,roomChat.top+58.f,side-32,64),15,muted,false,0,true);}
   else text(g,L"Сообщений пока нет",RectF(rx+16,roomChat.top+20.f,side-32,26),15,muted);
  }else{
   for(auto& row:chatRows){
    int yy=roomChat.top+row.y-chatOffset+(followBottom?std::max(0,viewHeight()-chatTotal-6):0);
    if(yy+row.height<=roomChat.top||yy>=roomChat.bottom)continue;
    avatar(g,row.name,rx+30.f,yy+15,14);
    text(g,row.name,RectF(rx+51,(float)yy,side-67,20),14,muted,true);
    wrappedText(g,row.msg,RectF(rx+51,yy+22.f,(float)chatWidth,(float)std::max(20,row.height-22)));
   }
  }
  g.Restore(stateClip);
  int content=membersOpen?(int)members.size()*44:chatTotal,view=viewHeight(),offset=membersOpen?memberOffset:chatOffset;
  if(view>4&&content>view){float rail=view-4.f,thumb=std::max(20.f,rail*view/content),at=roomChat.top+2.f+(rail-thumb)*offset/std::max(1,content-view);
   rounded(g,RectF(W-7.f,at,3.f,thumb),1.5f,highContrast?sysColor(COLOR_WINDOWTEXT):ambient::rgb(0x555B64));}
  if(!membersOpen){
   if(!chatFeedback.empty())text(g,chatFeedback,RectF(rx+16,H-93.f,side-(chatRecover?130.f:30.f),26),13,chatRecover?surfaceColor(ambient::rgb(0xF1C89E),COLOR_WINDOWTEXT):muted);
   if(GetFocus()==ctrl[MESSAGE])outline(g,RectF(rx+16.5f,H-57.5f,side-33.f,43),18,focusAccent(),2);
  }
  }
 }
 text(g,str(TIME),RectF((float)timeRect.left,(float)timeRect.top,(float)(timeRect.right-timeRect.left),(float)(timeRect.bottom-timeRect.top)),14,white);
}

static void paint(HWND h){
 PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);RECT r;GetClientRect(h,&r);int W=r.right,H=r.bottom;
 int x=ps.rcPaint.left,y=ps.rcPaint.top,dw=ps.rcPaint.right-x,dh=ps.rcPaint.bottom-y;
 if(W>0&&H>0&&dw>0&&dh>0){
  HDC mem=CreateCompatibleDC(dc);HBITMAP bmp=CreateCompatibleBitmap(dc,dw,dh);auto old=SelectObject(mem,bmp);
  {Graphics g(mem);setupGraphics(g);g.TranslateTransform((float)-x,(float)-y);background(g,W,H);header(g,W,true);if(screen==0)drawHome(g,W,H);else if(screen==3)drawRoom(g,W,H);else drawSetup(g,W,H);}
  BitBlt(dc,x,y,dw,dh,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);
 }EndPaint(h,&ps);
}
static void browse(){
 wchar_t path[4096]={};OPENFILENAMEW o{};o.lStructSize=sizeof(o);o.hwndOwner=wnd;o.lpstrFile=path;o.nMaxFile=4096;o.lpstrFilter=L"Видео (*.mp4;*.m4v;*.wmv)\0*.mp4;*.m4v;*.wmv\0Все файлы\0*.*\0";o.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
 if(GetOpenFileNameW(&o)){SetWindowTextW(ctrl[PATH],path);queue(screen==0?HOME_DROP:BROWSE);}
}
static bool copyText(const std::wstring& value){if(value.empty()||value.size()>14000)return false;
 HGLOBAL h=GlobalAlloc(GMEM_MOVEABLE,(value.size()+1)*sizeof(wchar_t));if(!h)return false;
 auto target=(wchar_t*)GlobalLock(h);if(!target){GlobalFree(h);return false;}
 memcpy(target,value.c_str(),(value.size()+1)*sizeof(wchar_t));GlobalUnlock(h);
 if(!OpenClipboard(wnd)){GlobalFree(h);return false;}
 bool ok=EmptyClipboard()&&SetClipboardData(CF_UNICODETEXT,h)!=nullptr;
 if(!ok)GlobalFree(h);CloseClipboard();return ok;
}
static bool copyInvite(){return copyText(str(INVITE));}
extern "C" int gui_copy_text(const wchar_t* value){return value&&copyText(value)?1:0;}
static LRESULT CALLBACK video_proc(HWND h,UINT m,WPARAM a,LPARAM b){if(m==WM_SIZE){fit_media();return 0;}if(m==WM_PAINT){PAINTSTRUCT ps;BeginPaint(h,&ps);fit_media();EndPaint(h,&ps);return 0;}return DefWindowProcW(h,m,a,b);}
static void hideSeekTip(){
 if(seekTip){TOOLINFOW ti{sizeof(ti)};ti.hwnd=wnd;ti.uId=SEEK;SendMessageW(seekTip,TTM_TRACKACTIVATE,FALSE,(LPARAM)&ti);}
}
static void hideControlTip(){if(controlTip)SendMessageW(controlTip,TTM_POP,0,0);}
static void ensureControlTip(){
 if(controlTip||!windowActive()||GetForegroundWindow()!=wnd)return;
 controlTip=CreateWindowExW(WS_EX_TOOLWINDOW,TOOLTIPS_CLASSW,nullptr,WS_POPUP|TTS_NOPREFIX,0,0,0,0,wnd,nullptr,instance,nullptr);if(!controlTip)return;
 for(int id:{MENU,LEAVE,CANCEL,PLAY,MUTE,BACK,FWD,FULL,SEND,COPY,CHAT_VIS,SEARCH_CLEAR,WIN_MIN,WIN_MAX,WIN_CLOSE})if(ctrl[id]){TOOLINFOW info{sizeof(info)};info.hwnd=wnd;info.uFlags=TTF_IDISHWND|TTF_SUBCLASS;info.uId=(UINT_PTR)ctrl[id];info.lpszText=LPSTR_TEXTCALLBACKW;SendMessageW(controlTip,TTM_ADDTOOLW,0,(LPARAM)&info);}
 SendMessageW(controlTip,TTM_SETDELAYTIME,TTDT_INITIAL,500);SendMessageW(controlTip,TTM_SETDELAYTIME,TTDT_AUTOPOP,5000);
}
static void showSeekTip(HWND h,int px,int width){
 int per=std::clamp((px-6)*1000/std::max(1,width-12),0,1000);seekPreview=seekDuration*(uint64_t)per/1000;
 if(!seekDuration||!windowActive()||GetForegroundWindow()!=wnd)return;
 if(!seekTip){
  seekTip=CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW,TOOLTIPS_CLASSW,nullptr,WS_POPUP|TTS_NOPREFIX|TTS_ALWAYSTIP,0,0,0,0,wnd,nullptr,instance,nullptr);
  if(!seekTip)return;
  TOOLINFOW ti{sizeof(ti)};ti.uFlags=TTF_TRACK|TTF_ABSOLUTE;ti.hwnd=wnd;ti.uId=SEEK;ti.lpszText=(wchar_t*)L"00:00";
  SendMessageW(seekTip,TTM_ADDTOOLW,0,(LPARAM)&ti);
  SendMessageW(seekTip,TTM_SETTIPBKCOLOR,highContrast?GetSysColor(COLOR_INFOBK):RGB(37,39,47),0);SendMessageW(seekTip,TTM_SETTIPTEXTCOLOR,highContrast?GetSysColor(COLOR_INFOTEXT):RGB(246,246,249),0);
 }
 seekTipText=timeLabel(seekPreview);TOOLINFOW ti{sizeof(ti)};ti.hwnd=wnd;ti.uId=SEEK;ti.lpszText=seekTipText.data();
 SendMessageW(seekTip,TTM_UPDATETIPTEXTW,0,(LPARAM)&ti);
 POINT point{std::clamp(px-14,0,std::max(0,width-28)),-29};ClientToScreen(h,&point);
 SendMessageW(seekTip,TTM_TRACKPOSITION,0,MAKELPARAM(point.x,point.y));SendMessageW(seekTip,TTM_TRACKACTIVATE,TRUE,(LPARAM)&ti);
}
static void controlBackdrop(Graphics& g,HWND h){
 RECT host{},cr{};GetClientRect(wnd,&host);GetWindowRect(h,&cr);POINT p{cr.left,cr.top};ScreenToClient(wnd,&p);
 GraphicsState st=g.Save();g.TranslateTransform(-p.x,-p.y);background(g,host.right,host.bottom);roomSurfaces(g,host.right,host.bottom);g.Restore(st);
}
static LRESULT CALLBACK slider_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 RECT r;GetClientRect(h,&r);int w=r.right,cy=r.bottom/2;
 switch(m){
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);controlBackdrop(g,h);rounded(g,RectF(6,cy-1,w-12,2),1,surfaceColor(ambient::mix(warmSurface(),white,.42f),COLOR_WINDOWTEXT));float x=6+(w-12)*(slider/1000.f);
  float actualX=6+(w-12)*(actualSlider/1000.f);if(actualSlider>0)rounded(g,RectF(6,cy-1,actualX-6,2),1,highContrast?sysColor(COLOR_HIGHLIGHT):white);
   circle(g,actualX,cy,(seekHover||GetFocus()==h)?5.f:3.2f,IsWindowEnabled(h)?white:soft);
   if(dragging||seekIntent>=0){float tx=dragging?x:6+(w-12)*(seekIntent/1000.f);if(std::abs(tx-actualX)>3){Pen pen(focusAccent(),1.3f);pen.SetDashStyle(DashStyleDash);g.DrawLine(&pen,actualX,(float)cy,tx,(float)cy);circle(g,tx,cy,4.5f,trayTop());ring(g,tx,cy,4.5f,focusAccent(),1.5f);}}if(GetFocus()==h)ring(g,x,cy,8,focusAccent(),1.5f);EndPaint(h,&ps);return 0;}
 case WM_LBUTTONDOWN:if(IsWindowEnabled(h)){SetFocus(h);SetCapture(h);dragging=true;}else return 0;[[fallthrough]];
 case WM_MOUSEMOVE:{
  if(!IsWindowEnabled(h))return 0;
  int x=(short)LOWORD(b);if(!seekHover){seekHover=true;TRACKMOUSEEVENT t{sizeof(t),TME_LEAVE,h,0};TrackMouseEvent(&t);InvalidateRect(h,nullptr,FALSE);}
  showSeekTip(h,x,w);
  if(dragging){slider=std::clamp((x-6)*1000/std::max(1,w-12),0,1000);InvalidateRect(h,nullptr,FALSE);}return 0;}
 case WM_MOUSELEAVE:seekHover=false;if(!dragging)hideSeekTip();InvalidateRect(h,nullptr,FALSE);return 0;
 case WM_LBUTTONUP:if(dragging){int x=(short)LOWORD(b);slider=std::clamp((x-6)*1000/std::max(1,w-12),0,1000);dragging=false;queue(SEEK);ReleaseCapture();hideSeekTip();InvalidateRect(h,nullptr,FALSE);}return 0;
 case WM_CAPTURECHANGED:case WM_CANCELMODE:dragging=false;slider=actualSlider;hideSeekTip();InvalidateRect(h,nullptr,FALSE);return 0;
 case WM_KEYDOWN:if(a==VK_ESCAPE&&dragging){dragging=false;slider=actualSlider;ReleaseCapture();hideSeekTip();InvalidateRect(h,nullptr,FALSE);return 0;}
  if(IsWindowEnabled(h)&&(a==VK_LEFT||a==VK_RIGHT||a==VK_HOME||a==VK_END)){
   int step=seekDuration?int(std::clamp<uint64_t>(5000000/seekDuration,1,1000)):20,base=!seekEvents.empty()?seekEvents.back():seekIntent>=0?seekIntent:actualSlider;
   slider=a==VK_HOME?0:a==VK_END?1000:std::clamp(base+(a==VK_LEFT?-step:step),0,1000);queue(SEEK);return 0;}break;
 case WM_GETDLGCODE:return DLGC_WANTARROWS;case WM_SETFOCUS:case WM_KILLFOCUS:case WM_ENABLE:if(!IsWindowEnabled(h))hideSeekTip();InvalidateRect(h,nullptr,FALSE);break;
 }return DefWindowProcW(h,m,a,b);
}
static LRESULT CALLBACK volume_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 RECT r;GetClientRect(h,&r);int w=r.right,cy=r.bottom/2;
 auto set=[&](int value){if(media_set_volume(std::clamp(value,0,100)))InvalidateRect(h,nullptr,FALSE);InvalidateRect(ctrl[MUTE],nullptr,FALSE);};
 switch(m){
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);controlBackdrop(g,h);
  rounded(g,RectF(6,cy-1,w-12,2),1,surfaceColor(ambient::mix(warmSurface(),white,.42f),COLOR_WINDOWTEXT));float x=6+(w-12)*std::clamp(media_volume_value(),0,100)/100.f;
  if(x>6)rounded(g,RectF(6,cy-1,x-6,2),1,muted);circle(g,x,cy,3.5f,white);
  if(GetFocus()==h)ring(g,x,cy,7,focusAccent(),1.5f);
  EndPaint(h,&ps);return 0;}
 case WM_LBUTTONDOWN:SetFocus(h);SetCapture(h);volumeDragging=true;[[fallthrough]];
 case WM_MOUSEMOVE:if(volumeDragging)set(((short)LOWORD(b)-6)*100/std::max(1,w-12));return 0;
 case WM_LBUTTONUP:if(volumeDragging){volumeDragging=false;ReleaseCapture();}return 0;
 case WM_CAPTURECHANGED:case WM_CANCELMODE:volumeDragging=false;return 0;
 case WM_KEYDOWN:if(a==VK_LEFT||a==VK_RIGHT){set(media_volume_value()+(a==VK_LEFT?-5:5));return 0;}break;
 case WM_GETDLGCODE:return DLGC_WANTARROWS;
 case WM_SETFOCUS:case WM_KILLFOCUS:InvalidateRect(h,nullptr,FALSE);break;
 }return DefWindowProcW(h,m,a,b);
}

static void fullscreen(){
 if(screen!=3)return;
 hideSeekTip();
 if(!fullScreen){
  restorePlace.length=sizeof(restorePlace);GetWindowPlacement(wnd,&restorePlace);restoreStyle=GetWindowLongPtrW(wnd,GWL_STYLE);
  MONITORINFO mi{sizeof(mi)};GetMonitorInfoW(MonitorFromWindow(wnd,MONITOR_DEFAULTTONEAREST),&mi);fullScreen=true;
  SetWindowLongPtrW(wnd,GWL_STYLE,WS_POPUP|(IsWindowVisible(wnd)?WS_VISIBLE:0)|WS_CLIPCHILDREN);
  SetWindowPos(wnd,HWND_TOP,mi.rcMonitor.left,mi.rcMonitor.top,mi.rcMonitor.right-mi.rcMonitor.left,mi.rcMonitor.bottom-mi.rcMonitor.top,SWP_FRAMECHANGED);
 }else{
  fullScreen=false;SetWindowLongPtrW(wnd,GWL_STYLE,restoreStyle);SetWindowPlacement(wnd,&restorePlace);SetWindowPos(wnd,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER);
 }layout();
}
static void menu(){
 HMENU m=CreatePopupMenu();AppendMenuW(m,MF_STRING,LOCAL,L"Создать комнату");AppendMenuW(m,MF_STRING,HOME_JOIN,L"Войти по приглашению");AppendMenuW(m,MF_STRING,LOCAL,L"Открыть видео");
 POINT p{13,51};ClientToScreen(wnd,&p);UINT x=TrackPopupMenu(m,TPM_LEFTALIGN|TPM_TOPALIGN|TPM_RETURNCMD|TPM_NONOTIFY,p.x,p.y,0,wnd,nullptr);DestroyMenu(m);if(x)queue(x);
}

static int fieldAt(POINT p){for(int id:{PATH,NAME,ADDRESS,INVITE,MESSAGE})if(wanted[id]&&ctrl[id]&&IsWindowEnabled(ctrl[id])&&PtInRect(&fieldHit[id],p))return id;return 0;}
static LRESULT CALLBACK wnd_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 switch(m){
 case WM_NCCALCSIZE:if(a)return 0;break;
 case WM_NCHITTEST:{POINT p{(short)LOWORD(b),(short)HIWORD(b)};ScreenToClient(h,&p);RECT r;GetClientRect(h,&r);if(!fullScreen&&!IsZoomed(h)){int e=6;bool l=p.x<e,rr=p.x>r.right-e,t=p.y<e,bt=p.y>r.bottom-e;if(t&&l)return HTTOPLEFT;if(t&&rr)return HTTOPRIGHT;if(bt&&l)return HTBOTTOMLEFT;if(bt&&rr)return HTBOTTOMRIGHT;if(l)return HTLEFT;if(rr)return HTRIGHT;if(t)return HTTOP;if(bt)return HTBOTTOM;}
 if(!fullScreen&&p.y<chromeHeight(r.right)){HWND child=ChildWindowFromPointEx(h,p,CWP_SKIPINVISIBLE|CWP_SKIPDISABLED|CWP_SKIPTRANSPARENT);if(child&&child!=h)return HTCLIENT;return HTCAPTION;}return HTCLIENT;}
 case WM_GETMINMAXINFO:{auto p=(MINMAXINFO*)b;p->ptMinTrackSize.x=730;p->ptMinTrackSize.y=520;MONITORINFO mi{sizeof(mi)};if(GetMonitorInfoW(MonitorFromWindow(h,MONITOR_DEFAULTTONEAREST),&mi)){p->ptMaxPosition.x=mi.rcWork.left-mi.rcMonitor.left;p->ptMaxPosition.y=mi.rcWork.top-mi.rcMonitor.top;p->ptMaxSize.x=mi.rcWork.right-mi.rcWork.left;p->ptMaxSize.y=mi.rcWork.bottom-mi.rcWork.top;}return 0;}
 case WM_LBUTTONDOWN:{POINT p{(short)LOWORD(b),(short)HIWORD(b)};int id=fieldAt(p);if(id){SetFocus(ctrl[id]);return 0;}break;}
 case WM_SIZE:if(a==SIZE_MINIMIZED){resetMotion();hideSeekTip();hideControlTip();return 0;}layout();return 0;
 case WM_CLOSE:resetMotion();hideSeekTip();hideControlTip();closed=true;return 0;
 case SCENE_READY:{
  auto* r=(SceneMessage*)b;
  if(r){
   if((unsigned)a==sceneGeneration.load()&&screen==3&&windowActive()&&!fullScreen&&!highContrast){
    if(r->field.valid){
     if(scenePrevious){delete scenePrevious;scenePrevious=nullptr;}
     scenePrevious=sceneTexture;sceneTexture=new Bitmap(scene_field::W,scene_field::H,PixelFormat32bppARGB);
     if(sceneTexture&&sceneTexture->GetLastStatus()==Ok){
      for(int y=0;y<scene_field::H;y++)for(int x=0;x<scene_field::W;x++)sceneTexture->SetPixel(x,y,ambient::rgb(r->field.light[y*scene_field::W+x]));
      sceneAverage=r->field.average;sceneTop=r->field.top;sceneBottom=r->field.bottom;sceneCount++;sceneTimestamp=r->timestamp;sceneMs=r->elapsed;sceneFailures=0;
      updatePalette();
      if(scenePrevious&&motionEnabled()){sceneBlend=0.f;sceneFadeStart=GetTickCount64();startMotionTimer();if(!motionTimer){delete scenePrevious;scenePrevious=nullptr;sceneBlend=1.f;}}
      else {delete scenePrevious;scenePrevious=nullptr;sceneBlend=1.f;}
      RedrawWindow(wnd,nullptr,nullptr,RDW_INVALIDATE|RDW_ALLCHILDREN);
     }else{delete sceneTexture;sceneTexture=scenePrevious;scenePrevious=nullptr;sceneBlend=1.f;sceneFailures++;}
    }else sceneFailures++;
   }delete r;
  }return 0;
 }
 case WM_SETTINGCHANGE:case WM_SYSCOLORCHANGE:updateMotionPolicy();RedrawWindow(h,nullptr,nullptr,RDW_INVALIDATE|RDW_ALLCHILDREN);return 0;
 case WM_ACTIVATEAPP:foreground=a!=0;if(!a){hideSeekTip();hideControlTip();resetMotion();}else if(viewingChat()&&followBottom&&unread){unread=0;layout();}break;
 case WM_SHOWWINDOW:if(!a){resetMotion();hideSeekTip();hideControlTip();}break;
 case WM_NOTIFY:{NMHDR* n=(NMHDR*)b;if(n&&n->hwndFrom==controlTip&&n->code==TTN_GETDISPINFOW){auto info=(NMTTDISPINFOW*)b;int id=GetDlgCtrlID((HWND)info->hdr.idFrom);controlTipText=str(id);if((id==PLAY||id==BACK||id==FWD)&&!IsWindowEnabled(ctrl[id])&&roomStatusKind==1)controlTipText=L"Воспроизведением управляет ведущий";if(id==COPY&&controlTipText==L"Пригласить"){
 auto inv=str(INVITE);controlTipText=(inv.rfind(L"rave-rust://join/127.",0)==0||inv.rfind(L"rave-rust://join/[::1]",0)==0)?L"Скопировать приглашение — только этот ПК":L"Скопировать приглашение Rave-Rust";
 }info->lpszText=controlTipText.data();return 0;}break;}
 case WM_DROPFILES:{
  HDROP drop=(HDROP)a;UINT count=DragQueryFileW(drop,0xffffffff,nullptr,0);wchar_t path[4096]={};
  bool ok=count==1&&DragQueryFileW(drop,0,nullptr,0)<3500&&DragQueryFileW(drop,0,path,4096)>0&&acceptDrop(path,count);DragFinish(drop);
  if(!ok&&screen==0){SetWindowTextW(ctrl[STATUS],L"Перетащите один локальный MP4, M4V или WMV.");refresh();}
  return 0;
 }
 case WM_ERASEBKGND:return 1;
 case WM_PAINT:paint(h);return 0;
 case WM_MOUSEWHEEL:{
  POINT point{(short)LOWORD(b),(short)HIWORD(b)};ScreenToClient(h,&point);
  if(screen==3&&!fullScreen&&chatVisible&&PtInRect(&roomChat,point)){
   int delta=(short)HIWORD(a),shift=delta*72/WHEEL_DELTA;
   if(membersOpen){
    int maxOffset=std::max(0,(int)split(str(MEMBERS),L"\r\n").size()*44-viewHeight());
    memberOffset=std::clamp(memberOffset-shift,0,maxOffset);
   }else{
    chatOffset=std::clamp(chatOffset-shift,0,maxChatOffset());
    bool wasFollowing=followBottom;bool wasUnread=unread>0;followBottom=chatOffset>=maxChatOffset();
    if(followBottom&&viewingChat())unread=0;
    if(wasFollowing!=followBottom||wasUnread!=(unread>0))layout();
   }
   refresh();return 0;
  }return 0;
 }
 case WM_COMMAND:{int id=LOWORD(a);
 if(HIWORD(a)==EN_CHANGE){
  if(id==SEARCH&&screen==0){layout();return 0;}
  if(id==INVITE&&screen==2){queue(INVITE_CHANGED);return 0;}
  if(id==MESSAGE){++draftRevision;EnableWindow(ctrl[SEND],roomCanSend&&!trim(str(MESSAGE)).empty());return 0;}
 }
 if(HIWORD(a)==BN_CLICKED){
  if(id>=0&&id<150&&ctrl[id]&&!IsWindowEnabled(ctrl[id]))return 0;
  if(id==BROWSE)browse();
  else if(id==COPY){bool ok=copyInvite();SetWindowTextW(ctrl[COPY],ok?L"Скопировано":L"Не скопировано — повторить");SetTimer(wnd,300,1700,nullptr);InvalidateRect(ctrl[COPY],nullptr,FALSE);}
  else if(id==ADVANCED){advanced=!advanced;layout();}
  else if(id==MEMBER_TOGGLE){membersOpen=true;layout();if(IsWindowVisible(wnd))SetFocus(ctrl[CHAT_TAB]);}
  else if(id==CHAT_TAB){membersOpen=false;layout();if(IsWindowVisible(wnd))SetFocus(ctrl[MEMBER_TOGGLE]);}
  else if(id==CHAT_VIS){if(chatVisible)rememberAnchor();chatVisible=!chatVisible;layout();}
  else if(id==CHAT_BOTTOM){followBottom=true;unread=0;layout();if(IsWindowVisible(wnd))SetFocus(ctrl[MESSAGE]);}
  else if(id==SEARCH_CLEAR&&screen==0){SetWindowTextW(ctrl[SEARCH],L"");SetFocus(ctrl[SEARCH]);layout();}
  else if(id==MENU)menu();else if(id==FULL)fullscreen();else if(id==WIN_MIN)ShowWindow(wnd,SW_MINIMIZE);else if(id==WIN_MAX)ShowWindow(wnd,IsZoomed(wnd)?SW_RESTORE:SW_MAXIMIZE);else if(id==WIN_CLOSE)closed=true;
  else if(id>=101)queue(id);
 }return 0;}
 case WM_TIMER:if(a==MOTION_TIMER){updateMotion();return 0;}if(a==300){KillTimer(wnd,300);SetWindowTextW(ctrl[COPY],L"Пригласить");InvalidateRect(ctrl[COPY],nullptr,FALSE);return 0;}break;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{auto dc=(HDC)a;SetTextColor(dc,highContrast?GetSysColor(COLOR_WINDOWTEXT):RGB(255,245,236));if((HWND)b==ctrl[SEARCH]){SetBkColor(dc,searchColor);return (LRESULT)searchBrush;}if((HWND)b==ctrl[MESSAGE]){SetBkColor(dc,messageColor);return (LRESULT)messageBrush;}SetBkColor(dc,editColor);return (LRESULT)fieldBrush;}
 case WM_DRAWITEM:{
 auto d=(DRAWITEMSTRUCT*)b;if(d->CtlType!=ODT_BUTTON)return FALSE;Graphics g(d->hDC);setupGraphics(g);int id=d->CtlID,w=d->rcItem.right,h2=d->rcItem.bottom;RECT pr,cr;GetClientRect(wnd,&pr);GetWindowRect(d->hwndItem,&cr);POINT p{cr.left,cr.top};ScreenToClient(wnd,&p);GraphicsState gs=g.Save();g.TranslateTransform(-p.x,-p.y);background(g,pr.right,pr.bottom);header(g,pr.right);
 if(screen==0&&p.y>=chromeHeight(pr.right))homeSurfaces(g,pr.right,pr.bottom);
 else if(screen==3&&p.y>=chromeHeight(pr.right))roomSurfaces(g,pr.right,pr.bottom);
 else if((screen==1||screen==2)&&p.y>=chromeHeight(pr.right))setupSurfaces(g,pr.right,pr.bottom);
 g.Restore(gs);
 bool disabled=(d->itemState&ODS_DISABLED)!=0,down=(d->itemState&ODS_SELECTED)!=0,focus=(d->itemState&ODS_FOCUS)!=0;
 float hover=disabled?0.f:motion[id].hover.value,press=disabled?0.f:std::max(down?1.f:0.f,motion[id].press.value);
 bool hot=hover>0.01f;
 Color c=disabled?Color(255,108,110,118):white;
 if(highContrast){
  bool selected=(id==CHAT_TAB&&membersOpen)||(id==MODE_PC&&str(ADDRESS).rfind(L"127.",0)==0)||(id==MODE_LAN&&str(ADDRESS).rfind(L"127.",0)!=0);
  bool active=selected||down;Color fg=sysColor(disabled?COLOR_GRAYTEXT:active?COLOR_HIGHLIGHTTEXT:COLOR_BTNTEXT);material(g,RectF(1,1,w-2,h2-2),6,white,white,white,active);
  auto label=str(id);
  if(id==WIN_MIN||id==WIN_MAX||id==WIN_CLOSE){captionIcon(g,id,w/2.f,h2/2.f,fg);}
  else if(id==MENU||id==LEAVE||id==CANCEL||id==SEARCH_CLEAR||id==FULL||id==MUTE||id==PLAY||id==SEND||id==BACK||id==FWD){if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,16,fg);text(g,L"10",RectF(22,h2/2.f-8,19,20),11,fg);}else icon(g,id,w/2.f,h2/2.f,22,fg);}
  else {if(id==HOME_RECENT)label=mediaTitle(str(RECENT));if(id==MEMBER_TOGGLE)label=L"Участники ("+std::to_wstring(split(str(MEMBERS),L"\r\n").size())+L")";if(id==CHAT_BOTTOM)label=unread?L"Новые сообщения ("+std::to_wstring(unread)+L")":L"К последним";text(g,label,RectF(4,h2/2.f-12,w-8,28),13,fg,true,1,true);}
  if(focus)outline(g,RectF(3,3,w-6,h2-6),4,active?sysColor(COLOR_HIGHLIGHTTEXT):sysColor(COLOR_HIGHLIGHT),2);return TRUE;
 }
 // Buttons render over their actual parent pixels; there are no large tinted boxes.
 if(id==WIN_MIN||id==WIN_MAX||id==WIN_CLOSE){
  if(hot||press>0)box(g,0,0,w,h2,blend(Color(0,0,0,0),id==WIN_CLOSE?Color(255,159,42,51):Color(200,66,71,76),std::max(hover,press)));
  captionIcon(g,id,w/2.f,h2/2.f,c);if(focus)outline(g,RectF(1,1,w-2,h2-2),4,focusAccent(),1.5f);return TRUE;
 }
 if(screen==0&&(id==HOME_SAMPLE||id==HOME_RECENT||id==LOCAL||id==DIRECT_URL||id==HOME_JOIN)){
  bool primary=id==LOCAL,quiet=id==HOME_SAMPLE,source=id==LOCAL||id==DIRECT_URL;
  Color fg=primary?ink:quiet?((hot||focus)?white:muted):white;
  if(primary){
   Color top=blend(ambient::rgb(0xFAEEE2),ambient::rgb(0xF6D8C4),press),bottom=blend(ambient::rgb(0xE8D3C3),ambient::rgb(0xD3B69F),press);
   RectF b(1,1,w-2,h2-2);GraphicsPath p;roundpath(p,b,12);LinearGradientBrush br(PointF(0,0),PointF(0,(float)h2),top,bottom);g.FillPath(&br,&p);
   outline(g,RectF(1.5f,1.5f,w-3,h2-3),12,Color(135,255,248,238));
  }else if(!quiet||hot||press>0){
   Color fill=blend(Color(30,255,241,225),Color(64,255,239,223),std::max(hover,press));
   rounded(g,RectF(1,1,w-2,h2-2),source?12:10,fill);
   if(!quiet)outline(g,RectF(1.5f,1.5f,w-3,h2-3),source?12:10,Color(61,255,240,224));
  }
  if(id==HOME_RECENT){icon(g,LOCAL,23,h2/2.f,23,fg);text(g,mediaTitle(str(RECENT)),RectF(45,0,w-80,h2),15,fg,true);rave_glyph::draw(g,Glyph::ChevronRight,w-20.f,h2/2.f,17,muted);}
  else if(quiet){rave_glyph::draw(g,Glyph::Play,15,h2/2.f,19,fg);text(g,str(id),RectF(31,0,w-34,h2),14,fg);}
  else if(source){icon(g,id,26,h2/2.f,26,fg);text(g,id==LOCAL?L"Выбрать файл":L"Прямая ссылка",RectF(49,h2/2.f-22,w-89,24),16,fg,true);text(g,id==LOCAL?L"MP4 · M4V · WMV":L"HTTPS-видео",RectF(49,h2/2.f+2,w-89,20),13,primary?ambient::rgb(0x655044):muted);rave_glyph::draw(g,Glyph::ChevronRight,w-22.f,h2/2.f,17,primary?ink:muted);}
  else{icon(g,id,25,h2/2.f,25,fg);text(g,str(id),RectF(47,0,w-(w<240?54:80),h2),15,fg,true);if(w>=240)rave_glyph::draw(g,Glyph::ChevronRight,w-20.f,h2/2.f,17,muted);}
  if(focus)outline(g,RectF(2,2,w-4,h2-4),10,focusAccent(primary),2);return TRUE;
 }
 if(id==MENU||id==LEAVE||id==CANCEL||id==SEARCH_CLEAR||id==FULL||id==MUTE||id==PLAY||id==BACK||id==FWD||id==SEND){
  if(hot||press>0)rounded(g,RectF(1,1,w-2,h2-2),8,Color((BYTE)(30+55*press),255,237,220));
  if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,22,c);text(g,L"10",RectF(22,0,19,h2),12,c);}
  else if(id==MEMBER_TOGGLE){icon(g,id,17,h2/2.f,21,c);auto count=split(str(MEMBERS),L"\r\n").size();text(g,std::to_wstring(count),RectF(30,7,18,23),12,c,true);}
  else icon(g,id,w/2.f,h2/2.f+press,id==PLAY?29.f:25.f,c);
  if(focus)outline(g,RectF(1,1,w-2,h2-2),5,focusAccent(),1.8f);return TRUE;
 }
 auto label=str(id);
 if(setupLoading&&(id==CREATE||id==JOIN))label=L"\u041f\u043e\u0434\u0433\u043e\u0442\u043e\u0432\u043a\u0430 \u0432\u0438\u0434\u0435\u043e\u2026";
 if(id==CHAT_VIS){if(hot||press>0)rounded(g,RectF(1,1,w-2,h2-2),8,Color(48,255,237,220));icon(g,CHAT_VIS,16,h2/2.f,22,white);text(g,label,RectF(32,0,w-36,h2),14,white);if(focus)outline(g,RectF(1,1,w-2,h2-2),5,focusAccent(),1.8f);return TRUE;}
 if(id==CHAT_RECOVER){if(hot||press>0)rounded(g,RectF(1,1,w-2,h2-2),4,ambient::rgb(0x303437));text(g,str(id)==L"Скопировать неподтверждённые сообщения"?L"Копировать":str(id),RectF(2,2,w-4,h2-2),12,white,true,1);if(focus)outline(g,RectF(1,1,w-2,h2-2),4,focusAccent(),1.8f);return TRUE;}
 if(id==CHAT_TAB||id==MEMBER_TOGGLE||id==CHAT_BOTTOM){
  if(id==CHAT_BOTTOM||hot||press>0)tinted(g,RectF(1,1,w-2,h2-2),6,hover,press);
  if(id==MEMBER_TOGGLE){
   size_t count=split(str(MEMBERS),L"\r\n").size();
   label=std::to_wstring(count)+ (w<125?(roomStatusKind==1?L" вместе":L" чел."):roomStatusKind==1?L" в комнате":L" участников");
   text(g,label,RectF(0,0,w-21,h2),w<125?14.f:15.f,white,true);
   rave_glyph::draw(g,Glyph::ChevronDown,w-11.f,h2/2.f,13,muted);
  }else if(id==CHAT_TAB){
   icon(g,CANCEL,13,h2/2.f,18,white);label=unread?L"Чат ("+std::to_wstring(unread)+L")":L"Чат";
   text(g,label,RectF(25,0,w-27,h2),14,white,true);
  }else{
   label=unread?L"Новые сообщения ("+std::to_wstring(unread)+L")":L"К последним";
   text(g,label,RectF(4,0,w-8,h2),13,white,true,1);
  }
  if(focus)outline(g,RectF(1,1,w-2,h2-2),6,focusAccent(),1.8f);return TRUE;
 }
 if(id==MODE_PC||id==MODE_LAN){bool pc=str(ADDRESS).rfind(L"127.",0)==0||str(ADDRESS).rfind(L"[::1]",0)==0;bool selected=(id==MODE_PC)==pc;
  if(selected)material(g,RectF(1,1,w-2,h2-2),9,blend(white,Color(255,218,219,226),press),blend(Color(255,223,222,231),Color(255,199,198,209),press),Color(87,255,255,255));else tinted(g,RectF(1,1,w-2,h2-2),9,hover,press);
  text(g,label,RectF(4,0,w-8,h2),14,selected?ink:white,selected,1);if(focus)outline(g,RectF(1.5f,1.5f,w-3,h2-3),9,focusAccent(selected),2);return TRUE;}
 if(id==COPY){if(hot||press>0)rounded(g,RectF(1,1,w-2,h2-2),10,Color(53,255,237,220));if(label==L"Пригласить"){icon(g,id,15,h2/2.f,22,c);text(g,label,RectF(32,0,w-34,h2),14,c,true);}else text(g,label.rfind(L"Не ",0)==0?L"Повторить":label,RectF(2,0,w-4,h2),13,label.rfind(L"Не ",0)==0?ambient::rgb(0xF1C89E):green,true,1);if(focus)outline(g,RectF(1,1,w-2,h2-2),5,focusAccent(),1.8f);return TRUE;}
 bool primary=id==CREATE||id==JOIN||id==OPEN_OFFICIAL;float radius=10.f;
 if(primary&&!disabled){
  Color a=blend(ambient::rgb(0xFAEEE2),ambient::rgb(0xF6D8C4),press),z=blend(ambient::rgb(0xE8D3C3),ambient::rgb(0xD3B69F),press);
  RectF r(1,1,w-2,h2-2);GraphicsPath path;roundpath(path,r,radius);LinearGradientBrush grad(PointF(0,0),PointF(0,(float)h2),a,z);g.FillPath(&grad,&path);c=ink;
 }
 else if(disabled)rounded(g,RectF(1,1,w-2,h2-2),radius,Color(255,44,45,51));else if(id==HOME_INVITE_CTA){radius=13;material(g,RectF(1,1,w-2,h2-2),radius,blend(ambient::rgb(0x343E56),ambient::rgb(0x4A5778),hover),blend(ambient::rgb(0x222A3E),ambient::rgb(0x333F59),hover),Color(72,212,220,245));}else tinted(g,RectF(1,1,w-2,h2-2),radius,hover,press);
 if(id==HOME_INVITE_CTA){icon(g,id,18,h2/2.f,20,white);text(g,label,RectF(34,h2/2.f-10,w-61,24),14,white,true,0);rave_glyph::draw(g,Glyph::ChevronRight,w-19.f,h2/2.f,16,hot?white:muted);}
 else if(id==ADVANCED){icon(g,id,15,h2/2.f,18,muted);text(g,label,RectF(31,0,w-42,h2),14,muted);}
 else text(g,label,RectF(5,0,w-10,h2),15.f,c,primary,1);
 if(focus)outline(g,RectF(1.5f,1.5f,w-3,h2-3),radius,focusAccent(primary&&!disabled),2);return TRUE;
 }

 }return DefWindowProcW(h,m,a,b);
}
extern "C" long gui_open(int hidden){
 testHidden=hidden!=0;instance=GetModuleHandleW(nullptr);HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);if(FAILED(hr))return hr;com=true;GdiplusStartupInput gs;if(GdiplusStartup(&gdiToken,&gs,nullptr)!=Ok)return E_FAIL;
 INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_BAR_CLASSES|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
 wchar_t modPath[4096];DWORD n=GetModuleFileNameW(nullptr,modPath,4096);if(n>0&&n<4096){std::wstring p(modPath,n);auto a=p.find_last_of(L"\\/");if(a!=std::wstring::npos){p=p.substr(0,a+1);appFolder=p;demoFile=p+L"watch-demo.mp4";}}
 if(!initType())return E_FAIL;
 fieldBrush=CreateSolidBrush(editColor);blackBrush=CreateSolidBrush(RGB(0,0,0));searchBrush=CreateSolidBrush(searchColor);messageBrush=CreateSolidBrush(messageColor);
 WNDCLASSW c{};c.lpfnWndProc=wnd_proc;c.hInstance=instance;c.lpszClassName=L"RaveRustMainV3";c.hCursor=LoadCursor(nullptr,IDC_ARROW);if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=video_proc;c.lpszClassName=L"RaveRustVideoV3";c.hbrBackground=blackBrush;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=slider_proc;c.lpszClassName=L"RaveRustSliderV3";c.hbrBackground=nullptr;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=volume_proc;c.lpszClassName=L"RaveRustVolumeV3";if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 wnd=CreateWindowExW(0,L"RaveRustMainV3",L"Rave-Rust",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1120,650,nullptr,nullptr,instance,nullptr);if(!wnd)return HRESULT_FROM_WIN32(GetLastError());
 BOOL yes=TRUE;DwmSetWindowAttribute(wnd,20,&yes,sizeof(yes));COLORREF title=RGB(27,29,32);DwmSetWindowAttribute(wnd,35,&title,sizeof(title));
 edit(INVITE,ES_AUTOHSCROLL,14000,L"Вставьте ссылку-приглашение");edit(NAME,ES_AUTOHSCROLL,24);SetWindowTextW(ctrl[NAME],L"Гость");edit(ADDRESS,ES_AUTOHSCROLL,80);SetWindowTextW(ctrl[ADDRESS],L"127.0.0.1:39652");
 edit(PATH,ES_AUTOHSCROLL,3500,L"Выбрать видео");edit(MESSAGE,ES_AUTOHSCROLL,180,L"Сообщение…");edit(SEARCH,ES_AUTOHSCROLL,100,L"Поиск локального видео…");
 // hidden backing controls are kept for the Rust API and tests.
 edit(STATUS,ES_AUTOHSCROLL,2000);edit(MEMBERS,ES_MULTILINE,3000);edit(CHAT,ES_MULTILINE,12000);edit(TIME,ES_AUTOHSCROLL,100);edit(RECENT,ES_AUTOHSCROLL,3500);
 btn(BROWSE,L"Выбрать");btn(CREATE,L"Создать комнату");btn(JOIN,L"Войти в Rave-Rust");btn(OPEN_OFFICIAL,L"Открыть ссылку Rave");btn(LEAVE,L"Выйти");btn(COPY,L"Пригласить");
 btn(PLAY,L"Играть");btn(BACK,L"Назад на 10 секунд");btn(FWD,L"Вперёд на 10 секунд");btn(SEND,L"Отправить сообщение");btn(CHAT_RECOVER,L"Скопировать неподтверждённые сообщения");
 btn(SEARCH_CLEAR,L"Очистить поиск");btn(HOME_NEW,L"Создать комнату");btn(HOME_JOIN,L"Войти по ссылке");btn(HOME_INVITE_CTA,L"Войти по ссылке");btn(HOME_SAMPLE,L"Попробовать демо · 0:12");btn(LOCAL,L"Выбрать файл");btn(ADVANCED,L"Настройки сети");btn(CANCEL,L"Назад");btn(MEMBER_TOGGLE,L"Участники");btn(CHAT_TAB,L"Чат");btn(CHAT_BOTTOM,L"Новые сообщения");btn(CHAT_VIS,L"Скрыть чат");btn(MUTE,L"Выключить звук");btn(FULL,L"На весь экран");btn(MENU,L"Меню");btn(WIN_MIN,L"Свернуть");btn(WIN_MAX,L"Развернуть");btn(WIN_CLOSE,L"Закрыть");btn(HOME_RECENT,L"Недавнее видео");btn(MODE_PC,L"Только этот ПК");btn(MODE_LAN,L"Локальная сеть");btn(DIRECT_URL,L"Прямая ссылка на видео");
 video=CreateWindowExW(0,L"RaveRustVideoV3",L"",WS_CHILD,0,0,1,1,wnd,nullptr,instance,nullptr);
 child(L"RaveRustSliderV3",L"Позиция видео",SEEK,WS_TABSTOP);child(L"RaveRustVolumeV3",L"Громкость",VOLUME,WS_TABSTOP);
 for(int id:{LEAVE,PLAY,BACK,FWD,SEEK,SEND})EnableWindow(ctrl[id],FALSE);
 SetWindowPos(wnd,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER);updateMotionPolicy();DragAcceptFiles(wnd,TRUE);layout();if(!hidden){ShowWindow(wnd,SW_SHOWNORMAL);UpdateWindow(wnd);}return S_OK;
}
extern "C" HWND gui_surface(){return video;} extern "C" int gui_is_full(){return fullScreen?1:0;} extern "C" int gui_shown(int id){return id>=0&&id<150&&ctrl[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)?1:0;} extern "C" void gui_browse(){browse();}
extern "C" int gui_page(){return screen;}
extern "C" int gui_type_metric(int which){
 if(which==0)return privateType?1:0;
 if(which==1)return inspectEditFont((HFONT)SendMessageW(ctrl[NAME],WM_GETFONT,0,0))&&inspectEditFont((HFONT)SendMessageW(ctrl[MESSAGE],WM_GETFONT,0,0))?1:0;
 if(which==2)return editLineHeight;
 if(which==3&&screen==1){for(int id:{PATH,NAME}){RECT r=fieldHit[id];if(fieldAt(POINT{r.left+10,r.top+2})!=id||fieldAt(POINT{r.left+10,r.bottom-2})!=id)return 0;}return 1;}
 return 0;
}
static bool focusable(int id){return id>=0&&id<150&&ctrl[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)&&IsWindowEnabled(ctrl[id]);}
extern "C" void gui_focus(int id){
 if(wnd&&IsWindowVisible(wnd)&&GetForegroundWindow()==wnd&&focusable(id))SetFocus(ctrl[id]);
}
extern "C" void gui_screen(int page){
 int next=std::clamp(page,0,3);bool changed=screen!=next;
 if(fullScreen&&next!=3)fullscreen();
 if(changed&&screen==3&&next!=3){
  events.erase(std::remove(events.begin(),events.end(),SEND),events.end());sendDrafts.clear();hasDispatchedDraft=false;dispatchedDraft={};
  KillTimer(wnd,300);SetWindowTextW(ctrl[COPY],L"Пригласить");
 }
 if(changed&&screen==0&&(next==1||next==2)){int previous=GetDlgCtrlID(GetFocus());if(focusable(previous))homeReturnFocus=previous;}
 screen=next;
 if(changed){
  if(screen!=3){clearScene();updatePalette();}
  resetMotion();DragAcceptFiles(wnd,screen==0);hideSeekTip();hideControlTip();seekHover=false;if(screen==0)advanced=false;
  if(screen==3){chatVisible=true;videoFit={};mediaW=mediaH=0;lastSizeCheck=0;roomStatusKind=0;}
  membersOpen=false;memberOffset=0;followBottom=true;chatOffset=0;unread=0;anchorPending=false;seekIntent=-1;actualSlider=slider=0;
 }
 layout();
 if(changed&&IsWindowVisible(wnd)&&GetForegroundWindow()==wnd){
  if(screen==3)SetFocus(wnd);
  else gui_focus(screen==2?INVITE:screen==1?NAME:focusable(homeReturnFocus)?homeReturnFocus:LOCAL);
 }
}
extern "C" void gui_join_mode(int mode){int value=std::clamp(mode,0,3);if(joinMode!=value){joinMode=value;if(screen==2){int previous=GetDlgCtrlID(GetFocus());layout();if(previous>0&&!focusable(previous))gui_focus(INVITE);}}}
extern "C" void gui_room_status(int kind){int value=std::clamp(kind,0,3);if(roomStatusKind!=value){bool geometry=(roomStatusKind==2)!=(value==2);roomStatusKind=value;if(screen==3&&!fullScreen){EnableWindow(ctrl[COPY],value==1&&!str(INVITE).empty());if(geometry)layout();else{InvalidateRect(ctrl[MEMBER_TOGGLE],nullptr,FALSE);refresh();}}}}
extern "C" void gui_resize(int w,int h){
 if(!wnd)return;
 w=std::clamp(w,730,1800);h=std::clamp(h,520,1000);
 // Review/test entry points may request a wide window bigger than the
 // available work area. Keep its titlebar inside the selected monitor,
 // instead of leaving an off-screen caption child in PrintWindow.
 RECT rc{};GetWindowRect(wnd,&rc);
 MONITORINFO mi{sizeof(mi)};if(GetMonitorInfoW(MonitorFromWindow(wnd,MONITOR_DEFAULTTONEAREST),&mi)){
  int x=std::clamp((int)rc.left,(int)mi.rcWork.left,std::max((int)mi.rcWork.left,(int)mi.rcWork.right-w));
  int y=std::clamp((int)rc.top,(int)mi.rcWork.top,std::max((int)mi.rcWork.top,(int)mi.rcWork.bottom-h));
  SetWindowPos(wnd,nullptr,x,y,w,h,SWP_NOZORDER|SWP_NOACTIVATE);
 }else SetWindowPos(wnd,nullptr,0,0,w,h,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);
}
static int stepFormTab(bool backwards,int from=-1){
 std::vector<int> order=screen==0?std::vector<int>{LOCAL,DIRECT_URL,HOME_JOIN,HOME_RECENT,HOME_SAMPLE,WIN_MIN,WIN_MAX,WIN_CLOSE}:screen==3?std::vector<int>{LEAVE,CHAT_VIS,PLAY,BACK,FWD,SEEK,MUTE,VOLUME,FULL,COPY,CHAT_TAB,MEMBER_TOGGLE,CHAT_BOTTOM,CHAT_RECOVER,MESSAGE,SEND,WIN_MIN,WIN_MAX,WIN_CLOSE}:screen==1?std::vector<int>{CANCEL,PATH,BROWSE,NAME,MODE_PC,MODE_LAN,ADVANCED,ADDRESS,CREATE,WIN_MIN,WIN_MAX,WIN_CLOSE}:std::vector<int>{CANCEL,INVITE,NAME,PATH,BROWSE,JOIN,OPEN_OFFICIAL,WIN_MIN,WIN_MAX,WIN_CLOSE};
 order.erase(std::remove_if(order.begin(),order.end(),[](int id){return !ctrl[id]||!(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)||!IsWindowEnabled(ctrl[id]);}),order.end());if(order.empty())return 0;
 auto it=std::find_if(order.begin(),order.end(),[&](int id){return from>=0?from==id:ctrl[id]==GetFocus();});size_t idx=it==order.end()?(backwards?order.size()-1:0):((it-order.begin())+order.size()+(backwards?-1:1))%order.size();if(from<0)SetFocus(ctrl[order[idx]]);return order[idx];
}
extern "C" int gui_test_form_tab(int start,int backwards){return stepFormTab(backwards!=0,start);}
extern "C" int gui_pump(){
 MSG m;while(events.empty()&&PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){
  if(m.message==WM_QUIT)closed=true;
  if(m.message==WM_KEYDOWN&&screen==0&&!fullScreen){
   if((GetKeyState(VK_CONTROL)&0x8000)&&m.wParam=='O'){queue(LOCAL);continue;}

  }
  if(m.message==WM_KEYDOWN&&(screen==1||screen==2)&&m.wParam==VK_ESCAPE){if(!(m.lParam&(1L<<30)))queue(CANCEL);continue;}
  if(m.message==WM_KEYDOWN&&screen==3&&chatVisible&&!fullScreen&&(GetFocus()==ctrl[CHAT_TAB]||GetFocus()==ctrl[MEMBER_TOGGLE])&&(m.wParam==VK_PRIOR||m.wParam==VK_NEXT||m.wParam==VK_HOME||m.wParam==VK_END)){
    int maxOffset=membersOpen?std::max(0,(int)split(str(MEMBERS),L"\r\n").size()*44-viewHeight()):maxChatOffset();
    int& offset=membersOpen?memberOffset:chatOffset;int step=std::max(32,viewHeight()-32);
    offset=m.wParam==VK_HOME?0:m.wParam==VK_END?maxOffset:std::clamp(offset+(m.wParam==VK_PRIOR?-step:step),0,maxOffset);
    if(!membersOpen){followBottom=offset>=maxOffset;if(followBottom)unread=0;layout();}else refresh();continue;
   }
   if(m.message==WM_KEYDOWN&&m.wParam==VK_TAB){stepFormTab((GetKeyState(VK_SHIFT)&0x8000)!=0);continue;}
  if(m.message==WM_KEYDOWN&&m.wParam==VK_F11){fullscreen();continue;}
  if(fullScreen&&m.message==WM_KEYDOWN&&m.wParam==VK_ESCAPE){fullscreen();continue;}
  if(m.message==WM_KEYDOWN&&m.wParam==VK_RETURN&&GetFocus()==ctrl[MESSAGE]){if(!(m.lParam&(1L<<30))&&IsWindowEnabled(ctrl[SEND]))queue(SEND);continue;}
  if(wnd&&IsDialogMessageW(wnd,&m))continue;TranslateMessage(&m);DispatchMessageW(&m);
 }if(closed)return -1;if(events.empty())return 0;int x=events.front();events.pop_front();if(x==SEEK&&!seekEvents.empty()){dispatchedSeek=seekEvents.front();seekEvents.pop_front();}if(x==SEND&&!sendDrafts.empty()){dispatchedDraft=std::move(sendDrafts.front());sendDrafts.pop_front();hasDispatchedDraft=true;}return x;
}
extern "C" int gui_confirm_leave(){
 return MessageBoxW(wnd,L"Есть черновик или неподтверждённые сообщения. Если выйти, они будут удалены.\n\nВыйти из комнаты?",L"Rave-Rust",MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)==IDYES;
}
extern "C" void gui_cancel_close(){closed=false;}
extern "C" int gui_take_send_draft(wchar_t* out,int count,uint64_t* revision){
 if(!hasDispatchedDraft||!out||count<=0||!revision)return -1;
 int n=std::min((int)dispatchedDraft.text.size(),count-1);memcpy(out,dispatchedDraft.text.data(),n*sizeof(wchar_t));out[n]=0;*revision=dispatchedDraft.revision;hasDispatchedDraft=false;dispatchedDraft={};return n;
}
extern "C" void gui_clear_send_draft(uint64_t revision){if(revision==draftRevision)SetWindowTextW(ctrl[MESSAGE],L"");}
extern "C" void gui_wait(unsigned ms){if(!events.empty())return;MsgWaitForMultipleObjectsEx(0,nullptr,ms,QS_ALLINPUT,MWMO_INPUTAVAILABLE);}
extern "C" int gui_read(int id,wchar_t* textOut,int count){if(id<0||id>=150||!ctrl[id])return 0;return GetWindowTextW(ctrl[id],textOut,count);}
extern "C" void gui_write(int id,const wchar_t* t){
 if(id<0||id>=150||!ctrl[id]||str(id)==t)return;SetWindowTextW(ctrl[id],t);
 if(id==ADDRESS){InvalidateRect(ctrl[MODE_PC],nullptr,FALSE);InvalidateRect(ctrl[MODE_LAN],nullptr,FALSE);}
 if(id==RECENT){SetWindowTextW(ctrl[HOME_RECENT],mediaTitle(str(id)).c_str());if(screen==0)layout();}
 if(id==STATUS||id==TIME||id==PATH||id==MEMBERS||id==NAME){
  if(screen==3&&(id==TIME||id==STATUS||id==PATH)){
   RECT r;GetClientRect(wnd,&r);int rx=r.right-sideWidth(r.right);
   RECT dirty=id==TIME?timeRect:RECT{0,0,r.right,roomStatusKind==2?chromeHeight(r.right)+106:chromeHeight(r.right)+58};
   if(dirty.right>dirty.left)InvalidateRect(wnd,&dirty,FALSE);return;
  }
  if(id==MEMBERS&&screen==3){if(membersOpen)layout();else InvalidateRect(ctrl[MEMBER_TOGGLE],nullptr,FALSE);}
  refresh();
 }
}
extern "C" void gui_chat_feedback(const wchar_t* value,int recovery){
 std::wstring next=value?value:L"";bool recover=recovery!=0;
 if(next==chatFeedback&&recover==chatRecover)return;
 rememberAnchor();if(chatRecover!=recover&&ctrl[CHAT_RECOVER])SetWindowTextW(ctrl[CHAT_RECOVER],L"Скопировать неподтверждённые сообщения");chatFeedback=std::move(next);chatRecover=recover;
 if(screen==3&&chatVisible&&!fullScreen)layout();
}
extern "C" void gui_chat_update(const wchar_t* display,const wchar_t* data){
 if(!ctrl[CHAT])return;
 rememberAnchor();std::vector<ChatRow> next;
 for(auto& raw:split(data?data:L"",L"\x001e")){
  size_t a=raw.find(L'\x001f'),b=a==std::wstring::npos?a:raw.find(L'\x001f',a+1);
  if(a==std::wstring::npos||b==std::wstring::npos||next.size()>=24)continue;
  ChatRow row{raw.substr(0,a),raw.substr(a+1,b-a-1),raw.substr(b+1)};
  if((!followBottom||!viewingChat())&&std::none_of(chatRows.begin(),chatRows.end(),[&](const ChatRow& old){return old.id==row.id;}))unread=std::min(99,unread+1);
  next.push_back(std::move(row));
 }
 chatRows=std::move(next);SetWindowTextW(ctrl[CHAT],display?display:L"");chatDirty=true;
 if(chatRows.empty()){followBottom=true;chatOffset=0;chatTotal=0;unread=0;anchorPending=false;}
 if(screen==3)layout();else refresh();
}
extern "C" int gui_control_y(int id){if(id<0||id>=150||!ctrl[id])return -1;RECT r;GetWindowRect(ctrl[id],&r);POINT pt{r.left,r.top};ScreenToClient(wnd,&pt);return pt.y;}
extern "C" int gui_chat_metric(int which){switch(which){case 0:return chatTotal;case 1:return viewHeight();case 2:return chatOffset;case 3:return unread;default:return 0;}}
extern "C" void gui_test_chat_wheel(int inside,int delta){POINT point{inside?roomChat.left+4:10,roomChat.top+4};ClientToScreen(wnd,&point);SendMessageW(wnd,WM_MOUSEWHEEL,MAKEWPARAM(0,delta),MAKELPARAM(point.x,point.y));}
extern "C" void gui_enable(int id,int yes){
 if(id==SEND){roomCanSend=!!yes;yes=roomCanSend&&!trim(str(MESSAGE)).empty();}
 if(id>=0&&id<150&&ctrl[id]&&IsWindowEnabled(ctrl[id])!=!!yes)EnableWindow(ctrl[id],yes);
}
extern "C" void gui_setup_loading(int loading){
 bool v=loading!=0;if(v==setupLoading)return;setupLoading=v;
 for(int id:{CREATE,JOIN,OPEN_OFFICIAL})InvalidateRect(ctrl[id],nullptr,FALSE);
}
extern "C" int gui_enabled(int id){return id>=0&&id<150&&ctrl[id]&&IsWindowEnabled(ctrl[id]);}
extern "C" void gui_seek_intent(int v){if(v==seekIntent)return;seekIntent=v;InvalidateRect(ctrl[SEEK],nullptr,FALSE);}
extern "C" void gui_progress(int v,uint64_t duration){
 seekDuration=duration;
 if(screen==3&&duration)requestScene(duration*(uint64_t)std::clamp(v,0,1000)/1000);
 if(actualSlider!=v){actualSlider=v;if(!dragging)slider=v;if(ctrl[SEEK])InvalidateRect(ctrl[SEEK],nullptr,FALSE);}
 if(screen==3&&windowActive()){
  uint64_t now=GetTickCount64();
  if(now-lastSizeCheck>=500){lastSizeCheck=now;DWORD w=0,h=0;if(media_native_size(&w,&h)&&(w!=mediaW||h!=mediaH))fitVideoWindow();}
 }
}
extern "C" void gui_fit_video(){if(screen==3)fitVideoWindow();else fit_media();}
extern "C" int gui_video_metric(int which){
 switch(which){case 0:return playerViewport.right-playerViewport.left;case 1:return playerViewport.bottom-playerViewport.top;
 case 2:return videoFit.right-videoFit.left;case 3:return videoFit.bottom-videoFit.top;case 4:return (int)mediaW;case 5:return (int)mediaH;default:return 0;}
}
extern "C" uint64_t gui_test_seek_hover(int perMille){
 RECT r;GetClientRect(ctrl[SEEK],&r);int x=6+(r.right-12)*std::clamp(perMille,0,1000)/1000;
 SendMessageW(ctrl[SEEK],WM_MOUSEMOVE,0,MAKELPARAM(x,r.bottom/2));
 hideSeekTip();return seekPreview;
}
extern "C" int gui_test_volume(int percent){
 RECT r;GetClientRect(ctrl[VOLUME],&r);int x=6+(r.right-12)*std::clamp(percent,0,100)/100;
 SendMessageW(ctrl[VOLUME],WM_LBUTTONDOWN,MK_LBUTTON,MAKELPARAM(x,r.bottom/2));SendMessageW(ctrl[VOLUME],WM_LBUTTONUP,0,MAKELPARAM(x,r.bottom/2));
 return media_volume_value();
}

extern "C" int gui_seek(){return dispatchedSeek;}
extern "C" void gui_test_seek_queue(int value){slider=std::clamp(value,0,1000);queue(SEEK);slider=actualSlider;}
extern "C" void gui_click(int id){if(id>=0&&id<150&&ctrl[id])SendMessageW(ctrl[id],BM_CLICK,0,0);}
extern "C" void gui_close(){clearScene();resetMotion();hideSeekTip();if(seekTip){DestroyWindow(seekTip);seekTip=nullptr;}if(controlTip){DestroyWindow(controlTip);controlTip=nullptr;}if(wnd)DestroyWindow(wnd);if(messageFont){DeleteObject(messageFont);messageFont=nullptr;}if(font){DeleteObject(font);font=nullptr;}clearType();if(searchBrush)DeleteObject(searchBrush);if(messageBrush)DeleteObject(messageBrush);if(fieldBrush)DeleteObject(fieldBrush);if(blackBrush)DeleteObject(blackBrush);if(gdiToken)GdiplusShutdown(gdiToken);if(com)CoUninitialize();wnd=nullptr;video=nullptr;}


extern "C" long gui_capture(const wchar_t* file){
 if(!wnd)return E_FAIL;RedrawWindow(wnd,nullptr,nullptr,RDW_INVALIDATE|RDW_ALLCHILDREN|RDW_UPDATENOW);RECT r;GetWindowRect(wnd,&r);int w=r.right-r.left,h=r.bottom-r.top;
 if(w<=0||h<=0)return E_FAIL;HDC screenDc=GetDC(wnd);HDC mem=CreateCompatibleDC(screenDc);HBITMAP bmp=CreateCompatibleBitmap(screenDc,w,h);
 auto old=SelectObject(mem,bmp);BOOL ok=PrintWindow(wnd,mem,2);SelectObject(mem,old);
 Status result=GenericError;
 if(ok){
  Bitmap image(bmp,nullptr);CLSID png={0x557cf406,0x1a04,0x11d3,{0x9a,0x73,0x00,0x00,0xf8,0x1e,0xf3,0x2e}};
  result=image.Save(file,&png,nullptr);
 }
 DeleteObject(bmp);DeleteDC(mem);ReleaseDC(wnd,screenDc);
 return ok&&result==Ok?S_OK:E_FAIL;
}

// Only the Rust validator calls this, following an explicit user action.
extern "C" int gui_open_official(const wchar_t* url){
 if(!url||!*url)return -1;
 auto result=ShellExecuteW(wnd,L"open",url,nullptr,nullptr,SW_SHOWNORMAL);
 return (INT_PTR)result>32?0:-1;
}

extern "C" void gui_test_motion_mode(int value){resetMotion();motionOverride=std::clamp(value,-1,1);updateMotionPolicy();}
extern "C" void gui_test_contrast(int value){contrastOverride=std::clamp(value,-1,1);updateMotionPolicy();RedrawWindow(wnd,nullptr,nullptr,RDW_INVALIDATE|RDW_ALLCHILDREN);}
extern "C" void gui_test_suspend_motion(){SendMessageW(wnd,WM_SIZE,SIZE_MINIMIZED,0);}

extern "C" void gui_test_hover(int id){setHovered(id>=0&&id<150?id:0);}
extern "C" int gui_motion_active(){return motionTimer?1:0;}
extern "C" int gui_test_drop(const wchar_t* path,unsigned count){return acceptDrop(path?path:L"",count)?1:0;}


// Open only for the explicit sync-bench silent frame-counter fixture. No
// desktop/screen DC capture: PrintWindow targets our own video or root HWND.
static uint64_t probe_clock_ms(){LARGE_INTEGER f{},q{};QueryPerformanceFrequency(&f);QueryPerformanceCounter(&q);if(f.QuadPart<=0||q.QuadPart<0)return 0;uint64_t x=(uint64_t)q.QuadPart,d=(uint64_t)f.QuadPart;return x/d*1000+(x%d)*1000/d;}
static int decode_counter(const uint32_t* pixels,int pitch,RECT crop){
 int w=crop.right-crop.left,h=crop.bottom-crop.top;if(w<100||h<70||pitch<crop.right)return -1;
 auto stripe=[&](int y)->int{
  unsigned pre=0,id=0;int x0=w/20,span=w-2*x0;
  for(int i=0;i<28;i++){
   int x1=x0+i*span/28,x2=x0+(i+1)*span/28;if(x2-x1<3)return -1;int x=(x1+x2)/2;unsigned patch[9];int j=0;
   for(int dy=-1;dy<=1;dy++)for(int dx=-1;dx<=1;dx++){uint32_t c=pixels[(crop.top+y+dy)*pitch+crop.left+x+dx];unsigned b=c&255,g=(c>>8)&255,r=(c>>16)&255;patch[j++]=(77*r+150*g+29*b+128)>>8;}
   std::sort(patch,patch+9);unsigned bit=patch[4]>=128;if(i<4)pre=(pre<<1)|bit;else id=(id<<1)|bit;
  }
  return pre==10&&id<900?(int)id:-1;
 };int top=stripe((h/20+h/6)/2),bottom=stripe((5*h/6+19*h/20)/2);return top>=0&&top==bottom?top:-1;
}
static int print_counter(HWND target,RECT crop,uint64_t* begin,uint64_t* end){
 RECT cr{};GetClientRect(target,&cr);int w=cr.right,h=cr.bottom;
 if(w<=0||h<=0||w>1920||h>1200||crop.left<0||crop.top<0||crop.right>w||crop.bottom>h)return -1;
 BITMAPINFO bi{};bi.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);bi.bmiHeader.biWidth=w;bi.bmiHeader.biHeight=-h;bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;
 HDC dc=CreateCompatibleDC(nullptr);if(!dc)return -1;void* ptr=nullptr;HBITMAP bmp=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&ptr,nullptr,0);if(!bmp||!ptr){if(bmp)DeleteObject(bmp);DeleteDC(dc);return -1;}
 auto old=SelectObject(dc,bmp);auto pixels=(uint32_t*)ptr;std::fill(pixels,pixels+(size_t)w*h,0u);
 GdiFlush();*begin=probe_clock_ms();BOOL ok=PrintWindow(target,dc,2);GdiFlush();*end=probe_clock_ms();
 int decoded=ok?decode_counter(pixels,w,crop):-1;SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);return decoded;
}
extern "C" int gui_test_frame_probe(uint64_t* begin,uint64_t* end,int* method){
 if(!begin||!end||!method||screen!=3||!windowActive()||!video)return -1;
 *begin=*end=0;*method=1;RECT child{};GetClientRect(video,&child);int id=print_counter(video,child,begin,end);
 if(id>=0)return id;
 *method=2;return print_counter(wnd,videoFit,begin,end);
}
