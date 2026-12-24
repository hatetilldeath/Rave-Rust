// Rave-Rust desktop. The code draws its own UI; media.cpp owns the native video engine.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <objbase.h>
#include <commctrl.h>
#include <commdlg.h>
#include <shellapi.h>
#include <dwmapi.h>
#include <gdiplus.h>
#include <deque>
#include <vector>
#include <string>
#include <algorithm>
#include <cmath>
#include <cwctype>
#include <cstdint>
using namespace Gdiplus;
extern "C" void fit_media();
extern "C" int media_native_size(DWORD*,DWORD*);
extern "C" int media_set_volume(int);
extern "C" int media_volume_value();
static HWND wnd=nullptr,video=nullptr;static HINSTANCE instance=nullptr;static HFONT font=nullptr;
static HBRUSH fieldBrush=nullptr,blackBrush=nullptr,searchBrush=nullptr;static bool closed=false,com=false,advanced=false,membersOpen=false;
static ULONG_PTR gdiToken=0;static Image* sampleArt=nullptr;
static std::deque<int> events;
enum ID{PATH=10,NAME=11,ADDRESS=12,INVITE=13,MESSAGE=14,STATUS=15,MEMBERS=16,CHAT=17,TIME=18,
 BROWSE=101,CREATE=102,JOIN=103,LEAVE=104,COPY=105,PLAY=106,BACK=107,FWD=108,SEND=109,SEEK=110,
 HOME_NEW=120,HOME_JOIN=121,HOME_SAMPLE=122,LOCAL=123,ADVANCED=124,CANCEL=125,MEMBER_TOGGLE=126,MUTE=127,FULL=128,MENU=129,WIN_MIN=130,WIN_MAX=131,WIN_CLOSE=132,HOME_RECENT=133,MODE_PC=134,MODE_LAN=135,DIRECT_URL=136,OPEN_OFFICIAL=137,HOME_INVITE_CTA=138,CHAT_BOTTOM=139,CHAT_TAB=140,INVITE_CHANGED=141,CHAT_VIS=142,VOLUME=143,SEARCH_CLEAR=144,HOME_DROP=145,SEARCH=19,RECENT=20};
static HWND ctrl[150]={};
static int screen=0,hovered=0,slider=0,joinMode=0,roomStatusKind=0;static bool dragging=false,fullScreen=false;static WINDOWPLACEMENT restorePlace{sizeof(WINDOWPLACEMENT)};static LONG_PTR restoreStyle=0;static std::wstring trim(std::wstring);
static RECT roomChat{},playerViewport{},videoFit{};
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
static bool roomCanSend=false,followBottom=true,chatDirty=true,anchorPending=false;
static int chatOffset=0,memberOffset=0,chatTotal=0,chatWidth=0,unread=0,anchorInside=0;
static std::wstring anchorId;
struct ChatRow{std::wstring id,name,msg;int y=0,height=0;};
static std::vector<ChatRow> chatRows;
static std::vector<std::wstring> split(const std::wstring&,const std::wstring&);
static int sideWidth(int w){return fullScreen||!chatVisible?0:std::clamp(w*31/100,285,370);}
static int viewHeight(){return std::max(0,(int)(roomChat.bottom-roomChat.top));}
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
static const COLORREF normalEdit=RGB(42,43,53),normalSearch=RGB(57,49,66),normalMessage=RGB(40,42,51);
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
static Color focusAccent(bool bright=false){return highContrast?sysColor(COLOR_HIGHLIGHT):bright?Color(255,89,94,168):lavender;}
static Color surfaceColor(Color normal,int role=COLOR_WINDOW){return highContrast?sysColor(role):normal;}
static void updatePalette(){
 white=surfaceColor(Color(255,246,244,248),COLOR_WINDOWTEXT);muted=surfaceColor(Color(255,183,178,193),COLOR_WINDOWTEXT);soft=surfaceColor(Color(255,151,149,164),COLOR_GRAYTEXT);ink=surfaceColor(Color(255,23,21,30),COLOR_HIGHLIGHTTEXT);
 lavender=surfaceColor(Color(255,201,198,250),COLOR_HIGHLIGHT);panel=surfaceColor(Color(255,42,43,53),COLOR_WINDOW);border=surfaceColor(Color(255,64,64,78),COLOR_WINDOWTEXT);night=surfaceColor(Color(255,8,9,12),COLOR_WINDOW);green=surfaceColor(Color(255,119,210,177),COLOR_WINDOWTEXT);
 auto swapBrush=[](HBRUSH& brush,COLORREF color){HBRUSH next=CreateSolidBrush(color);if(next){HBRUSH old=brush;brush=next;if(old)DeleteObject(old);}};
 editColor=highContrast?GetSysColor(COLOR_WINDOW):normalEdit;searchColor=highContrast?GetSysColor(COLOR_WINDOW):normalSearch;messageColor=highContrast?GetSysColor(COLOR_WINDOW):normalMessage;
 swapBrush(fieldBrush,editColor);swapBrush(searchBrush,searchColor);swapBrush(messageBrush,messageColor);
 if(seekTip){SendMessageW(seekTip,TTM_SETTIPBKCOLOR,highContrast?GetSysColor(COLOR_INFOBK):RGB(37,39,47),0);SendMessageW(seekTip,TTM_SETTIPTEXTCOLOR,highContrast?GetSysColor(COLOR_INFOTEXT):RGB(246,246,249),0);}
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
 if(motionTimer&&wnd)KillTimer(wnd,MOTION_TIMER);motionTimer=false;hovered=0;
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
 if(!active&&motionTimer){KillTimer(wnd,MOTION_TIMER);motionTimer=false;}
}

static void queue(int id){if(id==INVITE_CHANGED&&std::find(events.begin(),events.end(),id)!=events.end())return;if(events.size()<32)events.push_back(id);}
static std::wstring str(int id){if(id<0||id>=150||!ctrl[id])return L"";int n=GetWindowTextLengthW(ctrl[id]);std::wstring s(n+1,L'\0');GetWindowTextW(ctrl[id],s.data(),n+1);s.resize(n);return s;}
static void refresh(){if(wnd)InvalidateRect(wnd,nullptr,FALSE);}
static std::wstring lower(std::wstring v){std::transform(v.begin(),v.end(),v.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});return v;}
static std::wstring mediaTitle(std::wstring v){
 auto q=v.find_first_of(L"?#");if(q!=std::wstring::npos)v.resize(q);
 auto cut=v.find_last_of(L"\\/");if(cut!=std::wstring::npos)v=v.substr(cut+1);
 return v.empty()?L"Видео":v;
}
struct HomeLayout{int rail,main,cols,itemW,nextY;std::vector<int> items;};
static HomeLayout homeLayout(int W){
 HomeLayout h{};h.rail=std::clamp(W*15/100,150,200);h.main=W-h.rail;h.cols=h.main>=700?2:1;
 h.itemW=(h.main-28-(h.cols-1)*10)/h.cols;
 auto q=lower(trim(str(SEARCH))),recent=trim(str(RECENT));
 if(!recent.empty()&&lower(mediaTitle(recent))!=L"watch-demo.mp4"&&(q.empty()||lower(mediaTitle(recent)).find(q)!=std::wstring::npos))h.items.push_back(HOME_RECENT);
 if(q.empty()||std::wstring(L"ночной берег демонстрационный ролик локальное видео").find(q)!=std::wstring::npos)h.items.push_back(HOME_SAMPLE);
 int rows=(int(h.items.size())+h.cols-1)/h.cols;
 h.nextY=rows?155+rows*85+(rows-1)*10+25:223;
 return h;
}
static void roundpath(GraphicsPath& p,RectF a,float r){
 r=std::min(r,std::min(a.Width,a.Height)/2);float d=r*2;
 if(r<0.5f){p.AddRectangle(a);return;}p.AddArc(a.X,a.Y,d,d,180,90);p.AddArc(a.GetRight()-d,a.Y,d,d,270,90);
 p.AddArc(a.GetRight()-d,a.GetBottom()-d,d,d,0,90);p.AddArc(a.X,a.GetBottom()-d,d,d,90,90);p.CloseFigure();
}
static void rounded(Graphics& g,RectF a,float r,Color c){GraphicsPath p;roundpath(p,a,r);SolidBrush b(c);g.FillPath(&b,&p);}
static void outline(Graphics& g,RectF a,float r,Color c,float n=1){GraphicsPath p;roundpath(p,a,r);Pen b(c,n);g.DrawPath(&b,&p);}
// Local tinted material, never a backdrop capture/blur. A single clipped gradient
// and hairline supply depth; flat semantic colors are used in High Contrast.
static void material(Graphics& g,RectF a,float radius,Color top,Color bottom,Color edge=Color(44,224,219,240),bool selected=false){
 if(a.Width<=0||a.Height<=0)return;
 if(highContrast){rounded(g,a,radius,sysColor(selected?COLOR_HIGHLIGHT:COLOR_BTNFACE));outline(g,RectF(a.X+.5f,a.Y+.5f,std::max(1.f,a.Width-1),std::max(1.f,a.Height-1)),radius,sysColor(selected?COLOR_HIGHLIGHTTEXT:COLOR_BTNTEXT));return;}
 GraphicsPath path;roundpath(path,a,radius);LinearGradientBrush fill(PointF(a.X,a.Y),PointF(a.X,a.GetBottom()),top,bottom);g.FillPath(&fill,&path);
 if(edge.GetA()){
  LinearGradientBrush light(PointF(a.X,a.Y),PointF(a.X,a.GetBottom()),edge,Color(edge.GetA()/4,edge.GetR(),edge.GetG(),edge.GetB()));Pen stroke(&light,1.f);g.DrawPath(&stroke,&path);
 }
}
static void tinted(Graphics& g,RectF a,float radius,float hover,float press,bool selected=false){
 Color top=blend(blend(Color(196,29,28,41),Color(229,61,50,79),hover),Color(239,23,19,31),press);
 Color bot=blend(blend(Color(223,20,19,29),Color(239,38,32,49),hover),Color(247,17,15,24),press);
 material(g,a,radius,top,bot,Color((BYTE)std::clamp(43.f+52*hover,0.f,105.f),224,219,240),selected);
}
static void box(Graphics& g,float x,float y,float w,float h,Color c){SolidBrush b(c);g.FillRectangle(&b,x,y,w,h);}
static void line(Graphics& g,float x,float y,float x2,float y2,Color c,float n=1){Pen p(c,n);p.SetStartCap(LineCapRound);p.SetEndCap(LineCapRound);g.DrawLine(&p,x,y,x2,y2);}
static void circle(Graphics& g,float x,float y,float r,Color c){SolidBrush b(c);g.FillEllipse(&b,x-r,y-r,2*r,2*r);}
static void ring(Graphics& g,float x,float y,float r,Color c,float n=1.8f){Pen p(c,n);g.DrawEllipse(&p,x-r,y-r,2*r,2*r);}
static void text(Graphics& g,const std::wstring& s,RectF r,float size,Color c,bool bold=false,int align=0,bool wrap=false){
 FontFamily ff(L"Segoe UI");Font font(&ff,size,bold?FontStyleBold:FontStyleRegular,UnitPixel);SolidBrush brush(c);
 StringFormat fmt;fmt.SetAlignment(align==1?StringAlignmentCenter:align==2?StringAlignmentFar:StringAlignmentNear);
 fmt.SetLineAlignment(StringAlignmentNear);if(!wrap)fmt.SetFormatFlags(StringFormatFlagsNoWrap|StringFormatFlagsLineLimit);
 fmt.SetTrimming(StringTrimmingEllipsisCharacter);g.DrawString(s.c_str(),(INT)s.size(),&font,r,&fmt,&brush);
}
static void tri(Graphics& g,float cx,float cy,float s,Color c){PointF p[3]={{cx-s*.4f,cy-s*.6f},{cx-s*.4f,cy+s*.6f},{cx+s*.6f,cy}};SolidBrush b(c);g.FillPolygon(&b,p,3);}
static void icon(Graphics& g,int id,float x,float y,float s,Color c){
 float a=s/2,k=s*.29f;Pen p(c,1.8f);p.SetLineJoin(LineJoinRound);p.SetStartCap(LineCapRound);p.SetEndCap(LineCapRound);
 if(id==CREATE||id==HOME_NEW){line(g,x-a*.6f,y,x+a*.6f,y,c,2);line(g,x,y-a*.6f,x,y+a*.6f,c,2);}
 else if(id==DIRECT_URL){ring(g,x,y,a*.85f,c,1.8f);g.DrawEllipse(&p,x-a*.4f,y-a*.85f,a*.8f,a*1.7f);line(g,x-a*.8f,y,x+a*.8f,y,c,1.6f);}
 else if(id==HOME_JOIN||id==JOIN||id==COPY||id==HOME_INVITE_CTA){g.DrawArc(&p,x-a*.8f,y-a*.2f,k*2,k*1.7f,45,280);g.DrawArc(&p,x-a*.1f,y-a*.8f,k*2,k*1.7f,220,280);line(g,x-k*.2f,y+k*.3f,x+k*.5f,y-k*.3f,c);}
 else if(id==BACK||id==FWD){
  float sign=id==BACK?-1.f:1.f;g.DrawArc(&p,x-a*.65f,y-a*.65f,a*1.3f,a*1.3f,id==BACK?250.f:-25.f,285.f);
  line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.66f,y-a*.58f,c);line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.22f,y-a*.17f,c);
 }
 else if(id==PLAY){bool pause=str(PLAY).find(L"Пауза")!=std::wstring::npos||str(PLAY).find(L"Pause")!=std::wstring::npos;if(pause){box(g,x-4,y-7,3,14,c);box(g,x+2,y-7,3,14,c);}else tri(g,x,y,s*.63f,c);}
 else if(id==BROWSE||id==LOCAL||id==HOME_SAMPLE){GraphicsPath r;roundpath(r,RectF(x-a*.85f,y-a*.62f,s*.84f,s*.62f),3);g.DrawPath(&p,&r);tri(g,x,y,s*.38f,c);}
 else if(id==LEAVE||id==CANCEL||id==SEARCH_CLEAR){line(g,x-a*.45f,y-a*.45f,x+a*.45f,y+a*.45f,c,2);line(g,x+a*.45f,y-a*.45f,x-a*.45f,y+a*.45f,c,2);}
 else if(id==SEND){PointF pts[4]={{x-a*.7f,y-a*.6f},{x+a*.72f,y},{x-a*.7f,y+a*.6f},{x-a*.32f,y}};g.DrawPolygon(&p,pts,4);line(g,x-a*.32f,y,x+a*.5f,y,c);}
 else if(id==MENU){for(int i=-1;i<=1;i++)line(g,x-a*.75f,y+i*5,x+a*.75f,y+i*5,c,2);}
 else if(id==MEMBER_TOGGLE){circle(g,x-3,y-4,3,c);circle(g,x+5,y-3,2.5f,c);g.DrawArc(&p,x-10,y+1,13.f,10.f,180.f,180.f);g.DrawArc(&p,x+1,y+2,10.f,8.f,180.f,180.f);}
 else if(id==MUTE){PointF pts[6]={{x-9,y-3},{x-5,y-3},{x+2,y-8},{x+2,y+8},{x-5,y+3},{x-9,y+3}};g.DrawPolygon(&p,pts,6);if(str(MUTE).find(L"Включ")!=std::wstring::npos)line(g,x+5,y-5,x+10,y+5,c);else{g.DrawArc(&p,x-2,y-6,12.f,12.f,-45.f,90.f);}}
 else if(id==FULL){for(int sx:{-1,1})for(int sy:{-1,1}){line(g,x+sx*8,y+sy*8,x+sx*3,y+sy*8,c,1.8);line(g,x+sx*8,y+sy*8,x+sx*8,y+sy*3,c,1.8);}}
 else if(id==CHAT_VIS){GraphicsPath bubble;roundpath(bubble,RectF(x-a*.75f,y-a*.57f,s*.75f,s*.55f),3);g.DrawPath(&p,&bubble);line(g,x-a*.27f,y+a*.55f,x-a*.04f,y+a*.03f,c);}
 else if(id==ADVANCED){line(g,x-a*.45f,y-a*.2f,x,y+a*.22f,c);line(g,x,y+a*.22f,x+a*.45f,y-a*.2f,c);}
}
static void setupGraphics(Graphics& g){g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetPixelOffsetMode(PixelOffsetModeHighQuality);g.SetTextRenderingHint(TextRenderingHintClearTypeGridFit);}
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
  const wchar_t* cue=id==MESSAGE?L"Сообщение…":id==PATH?L"Файл или HTTPS-ссылка":id==INVITE?L"Вставьте ссылку-приглашение":id==SEARCH?L"Поиск локального видео…":nullptr;
  if(cue&&GetWindowTextLengthW(h)==0){
   HDC dc=GetDC(h);RECT r;GetClientRect(h,&r);
   if(cue&&GetWindowTextLengthW(h)==0&&GetFocus()!=h){r.left+=12;SetTextColor(dc,highContrast?GetSysColor(COLOR_WINDOWTEXT):RGB(200,195,208));SetBkMode(dc,TRANSPARENT);SelectObject(dc,font);DrawTextW(dc,cue,-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS);}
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
 HWND h=child(L"EDIT",L"",id,WS_TABSTOP|flags);SendMessageW(h,EM_LIMITTEXT,lim,0);SendMessageW(h,EM_SETMARGINS,EC_LEFTMARGIN|EC_RIGHTMARGIN,MAKELPARAM(12,12));if(hint||id==NAME||id==ADDRESS)SetWindowSubclass(h,edit_sub,1,0);return h;
}
static HWND btn(int id,const wchar_t* t){auto h=child(L"BUTTON",t,id,WS_TABSTOP|BS_OWNERDRAW);SetWindowSubclass(h,button_sub,1,0);return h;}
static void place(int id,int x,int y,int w,int h,bool visible=true){
 if(!ctrl[id])return;wanted[id]=visible;MoveWindow(ctrl[id],x,y,std::max(1,w),std::max(1,h),FALSE);
 bool shown=(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)!=0;
 if(shown!=visible)ShowWindow(ctrl[id],visible?SW_SHOWNA:SW_HIDE);
}
static int wrapHeight(Graphics& g,const std::wstring& value,int width){
 FontFamily ff(L"Segoe UI");Font f(&ff,14,FontStyleRegular,UnitPixel);StringFormat fmt;fmt.SetTrimming(StringTrimmingNone);
 RectF measured;g.MeasureString(value.c_str(),(INT)value.size(),&f,RectF(0,0,(float)std::max(20,width),4000),&fmt,&measured);
 return std::max(18,(int)std::ceil(measured.Height)+3);
}
static void wrappedText(Graphics& g,const std::wstring& value,RectF rect){
 FontFamily ff(L"Segoe UI");Font f(&ff,14,FontStyleRegular,UnitPixel);StringFormat fmt;fmt.SetTrimming(StringTrimmingNone);
 SolidBrush brush(white);g.DrawString(value.c_str(),(INT)value.size(),&f,rect,&fmt,&brush);
}
static void measureChat(int width){
 width=std::max(32,width);
 if(chatDirty||width!=chatWidth){
  rememberAnchor();HDC dc=GetDC(wnd);int y=0;
  {
   Graphics g(dc);setupGraphics(g);
   for(auto& r:chatRows){r.y=y;r.height=std::max(43,21+wrapHeight(g,r.msg,width)+10);y+=r.height;}
  }
  ReleaseDC(wnd,dc);chatTotal=y;chatWidth=width;chatDirty=false;
 }
 if(followBottom){chatOffset=maxChatOffset();unread=0;}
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
static void layout(){
 if(!wnd||!ctrl[PATH])return;RECT r;GetClientRect(wnd,&r);int W=r.right,H=r.bottom;
 std::fill(wanted,wanted+150,false);
 if(screen==0){
  auto h=homeLayout(W);
  place(MENU,8,11,38,38);
  bool hasQuery=!str(SEARCH).empty();
  place(SEARCH,47,77,h.main-(hasQuery?94:68),26);
  place(SEARCH_CLEAR,h.main-45,73,26,34,hasQuery);
  for(int i=0;i<(int)h.items.size();i++)place(h.items[i],14+(i%h.cols)*(h.itemW+10),155+(i/h.cols)*95,h.itemW,85);
  place(HOME_NEW,h.main+7,67,h.rail-14,40);
  place(LOCAL,h.main+7,118,h.rail-14,66);
  place(DIRECT_URL,h.main+7,187,h.rail-14,66);
  place(HOME_JOIN,h.main+7,254,h.rail-14,66);
  place(HOME_INVITE_CTA,14,h.nextY+70,std::min(208,h.main-28),36);
 }else if(screen==1||screen==2){
  int fw=std::min(540,W-70),x=(W-fw)/2,y=H<590?(screen==2?88:78):105;
  place(CANCEL,8,10,42,38);
  if(screen==2){
   place(INVITE,x+8,y+60,fw-16,30);
   if(joinMode==1){
    place(NAME,x+8,y+137,fw-16,28);
    place(PATH,x+8,y+211,fw-129,28);place(BROWSE,x+fw-110,y+203,105,44);
    place(JOIN,x+5,y+273,fw-10,42);
   }else if(joinMode==2){
    place(OPEN_OFFICIAL,x+5,y+150,fw-10,42);
   }
  }else{
   place(NAME,x+8,y+64,fw-16,28);
   place(PATH,x+8,y+136,fw-129,28);place(BROWSE,x+fw-110,y+128,105,44);
   int half=(fw-16)/2;place(MODE_PC,x+5,y+212,half,34);place(MODE_LAN,x+5+half+6,y+212,half,34);
   place(ADVANCED,x+5,y+251,fw-10,29);if(advanced)place(ADDRESS,x+8,y+302,fw-16,28);
   place(CREATE,x+5,y+(advanced?351:294),fw-10,42);
  }
 }else{
   int side=sideWidth(W),rx=W-side,left=rx;
   if(!fullScreen){
    place(LEAVE,8,8,44,38);
    std::wstring toggle=chatVisible?L"Скрыть чат":(unread>0?L"Чат ("+std::to_wstring(unread)+L")":L"Показать чат");
    if(str(CHAT_VIS)!=toggle)SetWindowTextW(ctrl[CHAT_VIS],toggle.c_str());
    place(CHAT_VIS,W-213,8,126,36);
    if(side>0){
     place(COPY,rx+14,94,side-28,32);
     int half=(side-32)/2;
     place(CHAT_TAB,rx+12,130,half,32);place(MEMBER_TOGGLE,rx+16+half,130,half,32);
     if(!membersOpen){
      place(MESSAGE,rx+17,H-42,side-74,27);place(SEND,W-49,H-46,35,35);
      place(CHAT_BOTTOM,rx+40,H-88,side-80,28,unread>0&&!followBottom);
     }
     roomChat={rx+1,164,W-1,H-(membersOpen?9:(unread>0&&!followBottom?91:58))};
     measureChat(side-71);
     int maxMembers=std::max(0,(int)split(str(MEMBERS),L"\r\n").size()*44-viewHeight());
     memberOffset=std::clamp(memberOffset,0,maxMembers);
    }else roomChat={0,0,0,0};
   }else roomChat={0,0,0,0};
   int top=fullScreen?0:80;
   playerViewport={0,top,std::max(1,left-1),std::max(top+1,H-58)};
   fitVideoWindow();ShowWindow(video,SW_SHOWNA);
   place(SEEK,7,H-58,left-14,18);place(PLAY,6,H-36,34,33);place(MUTE,43,H-36,33,33);
   place(VOLUME,80,H-36,62,33);place(BACK,146,H-36,42,33);place(FWD,190,H-36,42,33);place(FULL,left-38,H-36,32,33);
 }
 if(screen!=3&&video)ShowWindow(video,SW_HIDE);
 if(!fullScreen){place(WIN_MIN,W-79,2,25,21);place(WIN_MAX,W-53,2,25,21);place(WIN_CLOSE,W-27,2,25,21);}
 for(int id=0;id<150;id++)if(ctrl[id]&&!wanted[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE))ShowWindow(ctrl[id],SW_HIDE);
 refresh();
}
static void wash(Graphics& g,RectF rect,Color center){
 GraphicsPath p;p.AddEllipse(rect);PathGradientBrush b(&p);b.SetCenterColor(center);Color surround(0,center.GetR(),center.GetG(),center.GetB());INT n=1;b.SetSurroundColors(&surround,&n);g.FillPath(&b,&p);
}
static void background(Graphics& g,int W,int H){
 if(highContrast||screen==3){box(g,0,0,W,H,night);return;}
 if(screen!=0){box(g,0,0,W,H,Color(255,19,20,27));return;}
 // Color layout from the public Rave lobby reference: warm muted center-left, blue/violet right.
 LinearGradientBrush b(PointF(0,0),PointF((float)W,(float)H),Color(255,19,19,28),Color(255,17,21,31));g.FillRectangle(&b,0,0,W,H);
 wash(g,RectF(-W*.15f,-H*.43f,W*1.1f,H*1.5f),Color(146,123,88,78));
 wash(g,RectF(W*.38f,-H*.48f,W*1.0f,H*1.15f),Color(151,65,30,166));
 wash(g,RectF(W*.35f,H*.02f,W*.95f,H*1.30f),Color(72,44,80,116));
 wash(g,RectF(-W*.18f,H*.37f,W*.95f,H*1.06f),Color(112,34,36,47));
}

static void mark(Graphics& g,float x,float y){
 circle(g,x-10,y,12,Color(255,89,103,171));circle(g,x+10,y,12,Color(255,167,169,234));tri(g,x+5,y,10,white);
}
static void header(Graphics& g,int W){
 if(fullScreen)return;
 int height=screen==0?63:53;
 if(highContrast)box(g,0,0,W,height,sysColor(COLOR_WINDOW));else if(screen==0)box(g,0,0,W,height,Color(68,8,10,19));else{LinearGradientBrush top(PointF(0,0),PointF(0,(float)height),Color(255,21,23,30),Color(255,11,12,16));g.FillRectangle(&top,0,0,W,height);}
 line(g,0,height,W,height,surfaceColor(screen==0?Color(56,245,245,255):Color(255,49,51,62),COLOR_WINDOWTEXT));
 text(g,L"Rave-Rust",RectF(W/2.f-134,screen==0?11:9,268,46),screen==0?30.f:26.f,white,true,1);
}
static void sourceIcon(Graphics& g,float x,float y,int id){
 rounded(g,RectF(x,y,48,48),14,Color(255,55,61,94));icon(g,id,x+24,y+24,25,white);
}
static void homeSurfaces(Graphics& g,int W,int H){auto h=homeLayout(W);int rw=h.main;
 material(g,RectF(rw+7.f,70.f,h.rail-14.f,H-81.f),18,Color(112,33,31,51),Color(167,20,23,35),Color(57,216,213,238));
 rounded(g,RectF(14,69,rw-28.f,39),12,fromRef(searchColor));
 outline(g,RectF(14.5f,69.5f,rw-29.f,38),12,surfaceColor(Color(74,222,211,236),COLOR_WINDOWTEXT));
}
static void roomSurfaces(Graphics& g,int W,int H){int side=sideWidth(W),rx=W-side;
 if(!fullScreen&&side>0){box(g,rx,54,side,H-54,surfaceColor(Color(255,21,23,28)));line(g,rx,54,rx,H,surfaceColor(Color(255,58,60,74),COLOR_WINDOWTEXT));
  if(!membersOpen){material(g,RectF((float)rx,H-56.f,(float)side,56),0,Color(255,32,35,43),Color(255,25,28,35),Color(0,0,0,0));rounded(g,RectF(rx+12.f,H-48.f,side-24.f,40),13,fromRef(messageColor));outline(g,RectF(rx+12.5f,H-47.5f,side-25.f,39),13,surfaceColor(Color(255,62,63,76),COLOR_WINDOWTEXT));}}
 // A fixed tray over black, never over the video child. Keep the seek background seamless.
 if(highContrast)box(g,0,H-58,rx,58,sysColor(COLOR_WINDOW));else{LinearGradientBrush tray(PointF(0,H-58.f),PointF(0,(float)H),Color(255,25,28,36),Color(255,13,15,20));g.FillRectangle(&tray,0,H-58,rx,58);}
 line(g,0,H-58,rx,H-58,surfaceColor(Color(255,53,55,67),COLOR_WINDOWTEXT));
}
static Color trayColor(int y,int H){return highContrast?sysColor(COLOR_WINDOW):blend(Color(255,25,28,36),Color(255,13,15,20),std::clamp((y-(H-58))/58.f,0.f,1.f));}
static void drawHome(Graphics& g,int W,int H){
 auto h=homeLayout(W);int rail=h.rail,rw=h.main;
 homeSurfaces(g,W,H);
 ring(g,31,86,7.5f,muted,1.8f);line(g,37,92,41,96,muted,1.8f);
 if(GetFocus()==ctrl[SEARCH])outline(g,RectF(14.5f,69.5f,rw-29.f,38),12,focusAccent(),2);

 text(g,L"Локальные видео",RectF(14,119,rw-28,32),20,white,true);
 if(h.items.empty()){
  text(g,L"Видео не найдено",RectF(14,155,rw-28,26),16,white,true);
  text(g,L"Попробуйте другой запрос.",RectF(14,181,rw-28,28),14,muted);
 }
 text(g,L"Есть приглашение?",RectF(14,h.nextY,rw-28,28),20,white,true);
 text(g,L"Войдите в Rave-Rust или откройте приглашение в оригинальном Rave.",RectF(14,h.nextY+31,rw-28,37),14,muted,false,0,true);
 auto status=str(STATUS);if(!status.empty())text(g,status,RectF(14,h.nextY+114,rw-28,std::max(20,H-h.nextY-120)),13,surfaceColor(Color(255,244,207,176),COLOR_WINDOWTEXT),false,0,true);
}

static void drawSetup(Graphics& g,int W,int H){
 int fw=std::min(540,W-70),x=(W-fw)/2,y=H<590?(screen==2?88:78):105,bottom=0;
 text(g,screen==1?L"Создать комнату":L"Войти по приглашению",RectF(x+5,y-26,fw-10,39),23,white,true);
 auto label=[&](const wchar_t* t,int yy){text(g,t,RectF(x+5,yy,fw-10,25),14,muted);};
 auto field=[&](int id,int yy,int wi){RectF a(x+5.f,(float)yy,(float)wi,44);rounded(g,a,10,fromRef(editColor));outline(g,RectF(a.X+.5f,a.Y+.5f,a.Width-1,a.Height-1),10,GetFocus()==ctrl[id]?focusAccent():surfaceColor(Color(255,61,61,75),COLOR_WINDOWTEXT),GetFocus()==ctrl[id]?2.f:1.f);};
 if(screen==2){
  label(L"Ссылка-приглашение",y+30);field(INVITE,y+52,fw-10);
  if(joinMode==1){
   label(L"Имя",y+107);field(NAME,y+129,fw-10);
   label(L"То же видео, что у ведущего",y+181);field(PATH,y+203,fw-123);
   bottom=y+320;
  }else if(joinMode==2){
   text(g,L"Ссылка Rave: rave.link / rave.watch",RectF(x+5,y+105,fw-10,21),15,white,true);
   text(g,L"Проверить тип комнаты можно только в Rave; откроется отдельно.",RectF(x+5,y+126,fw-10,22),13,muted);
   bottom=y+198;
  }else{
   if(joinMode==0)text(g,L"Вставьте ссылку Rave-Rust, rave.link или rave.watch. Мы покажем подходящий способ входа.",RectF(x+5,y+110,fw-10,55),14,muted,false,0,true);
   bottom=y+104;
  }
 }else{
  label(L"Имя",y+34);field(NAME,y+56,fw-10);
  label(L"Видео или ссылка MP4",y+105);field(PATH,y+128,fw-123);
  label(L"Где будет доступна комната",y+185);
  if(advanced){label(L"IP и порт ведущего",y+275);field(ADDRESS,y+294,fw-10);}
  bottom=y+(advanced?398:346);
 }
 auto status=str(STATUS);if(!status.empty())text(g,status,RectF(x+5,bottom+12,fw-10,std::max(34,H-bottom-16)),14,screen==2&&joinMode==3?surfaceColor(Color(255,250,193,145),COLOR_WINDOWTEXT):muted,false,0,true);
}

static std::vector<std::wstring> split(const std::wstring& s,const std::wstring& delim){
 std::vector<std::wstring> v;size_t p=0;while(p<s.size()){auto n=s.find(delim,p);if(n==std::wstring::npos)n=s.size();if(n>p)v.push_back(s.substr(p,n-p));p=n+delim.size();}return v;
}
static std::wstring trim(std::wstring n){auto a=n.find_first_not_of(L" \t");if(a==std::wstring::npos)return L"";return n.substr(a,n.find_last_not_of(L" \t")-a+1);}
static Color avatarColor(const std::wstring& n){unsigned h=2166136261;for(auto c:n)h=(h^c)*16777619;Color palette[]={Color(255,111,103,184),Color(255,66,135,155),Color(255,161,91,135),Color(255,82,141,123),Color(255,175,126,99)};return highContrast?sysColor(COLOR_HIGHLIGHT):palette[h%5];}
static void avatar(Graphics& g,const std::wstring& name,float x,float y,float r){
 circle(g,x,y,r,avatarColor(name));std::wstring ch=name.empty()?L"?":name.substr(0,1);text(g,ch,RectF(x-r,y-r+2,2*r,2*r),r*1.13f,highContrast?sysColor(COLOR_HIGHLIGHTTEXT):white,true,1);
}
static void drawRoom(Graphics& g,int W,int H){
 int side=sideWidth(W),rx=W-side;roomSurfaces(g,W,H);
 if(!fullScreen){
  auto members=split(str(MEMBERS),L"\r\n");auto name=mediaTitle(str(PATH));
  auto status=str(STATUS);FontFamily family(L"Segoe UI");Font sf(&family,12,FontStyleRegular,UnitPixel);StringFormat fmt;fmt.SetFormatFlags(StringFormatFlagsNoWrap);
  RectF measured;g.MeasureString(status.c_str(),(INT)status.size(),&sf,RectF(0,0,4000,30),&fmt,&measured);
  int statusWidth=std::clamp((int)std::ceil(measured.Width)+4,42,std::clamp(rx/3,118,230));
  int sx=rx-statusWidth-12;
  text(g,name,RectF(14,59,std::max(35,sx-35),21),13,white,true);
  Color state=roomStatusKind==1?green:roomStatusKind==2?surfaceColor(Color(255,250,193,145),COLOR_WINDOWTEXT):muted;
  circle(g,sx-8.f,68,3.5f,state);
  text(g,status,RectF((float)sx,59,(float)statusWidth,22),12,state,false,0);
  if(side>0){
  Pen lockPen(muted,1.5f);g.DrawArc(&lockPen,rx+15.f,65.f,10.f,11.f,180.f,180.f);
  GraphicsPath lock;roundpath(lock,RectF(rx+13.f,71.f,14.f,10.f),2);g.DrawPath(&lockPen,&lock);
  text(g,L"Только по приглашению",RectF(rx+34,66,side-48,26),14,white,true);
  line(g,rx+12,162,W-12,162,surfaceColor(Color(255,53,55,66),COLOR_WINDOWTEXT));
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
   text(g,L"Начните разговор",RectF(rx+14,roomChat.top+19.f,side-28,25),15,white,true);
   text(g,L"Сообщения появятся здесь.",RectF(rx+14,roomChat.top+45.f,side-28,30),13,muted,false,0,true);
  }else{
   for(auto& row:chatRows){
    int yy=roomChat.top+row.y-chatOffset;
    if(yy+row.height<=roomChat.top||yy>=roomChat.bottom)continue;
    avatar(g,row.name,rx+27.f,yy+16,12);
    text(g,row.name,RectF(rx+47,yy+3.f,side-64,19),13,white,true);
    wrappedText(g,row.msg,RectF(rx+47,yy+21.f,(float)chatWidth,(float)std::max(18,row.height-25)));
   }
  }
  g.Restore(stateClip);
  if(!membersOpen){
   if(GetFocus()==ctrl[MESSAGE])outline(g,RectF(rx+12.5f,H-47.5f,side-25.f,39),13,focusAccent(),2);
  }
  }
 }
 text(g,str(TIME),RectF(242,H-33,std::max(25,rx-291),25),13,muted);
}

static void paint(HWND h){
 PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);RECT r;GetClientRect(h,&r);int W=r.right,H=r.bottom;
 int x=ps.rcPaint.left,y=ps.rcPaint.top,dw=ps.rcPaint.right-x,dh=ps.rcPaint.bottom-y;
 if(W>0&&H>0&&dw>0&&dh>0){
  HDC mem=CreateCompatibleDC(dc);HBITMAP bmp=CreateCompatibleBitmap(dc,dw,dh);auto old=SelectObject(mem,bmp);
  {Graphics g(mem);setupGraphics(g);g.TranslateTransform((float)-x,(float)-y);background(g,W,H);header(g,W);if(screen==0)drawHome(g,W,H);else if(screen==3)drawRoom(g,W,H);else drawSetup(g,W,H);}
  BitBlt(dc,x,y,dw,dh,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);
 }EndPaint(h,&ps);
}
static void browse(){
 wchar_t path[4096]={};OPENFILENAMEW o{};o.lStructSize=sizeof(o);o.hwndOwner=wnd;o.lpstrFile=path;o.nMaxFile=4096;o.lpstrFilter=L"Видео (*.mp4;*.m4v;*.wmv)\0*.mp4;*.m4v;*.wmv\0Все файлы\0*.*\0";o.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
 if(GetOpenFileNameW(&o)){SetWindowTextW(ctrl[PATH],path);queue(BROWSE);}
}
static bool copyInvite(){
 auto value=str(INVITE);if(value.empty()||value.size()>14000)return false;
 HGLOBAL h=GlobalAlloc(GMEM_MOVEABLE,(value.size()+1)*sizeof(wchar_t));if(!h)return false;
 auto target=(wchar_t*)GlobalLock(h);if(!target){GlobalFree(h);return false;}
 memcpy(target,value.c_str(),(value.size()+1)*sizeof(wchar_t));GlobalUnlock(h);
 if(!OpenClipboard(wnd)){GlobalFree(h);return false;}
 bool ok=EmptyClipboard()&&SetClipboardData(CF_UNICODETEXT,h)!=nullptr;
 if(!ok)GlobalFree(h);CloseClipboard();return ok;
}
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
static LRESULT CALLBACK slider_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 RECT r;GetClientRect(h,&r);int w=r.right,cy=r.bottom/2;
 switch(m){
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);RECT host;GetClientRect(wnd,&host);LinearGradientBrush bg(PointF(0,0),PointF(0,(float)r.bottom),trayColor(host.bottom-58,host.bottom),trayColor(host.bottom-40,host.bottom));g.FillRectangle(&bg,0,0,w,r.bottom);rounded(g,RectF(6,cy-1,w-12,2),1,surfaceColor(Color(255,103,105,122),COLOR_WINDOWTEXT));float x=6+(w-12)*(slider/1000.f);
  if(slider>0)rounded(g,RectF(6,cy-1,x-6,2),1,highContrast?sysColor(COLOR_HIGHLIGHT):white);circle(g,x,cy,(seekHover||dragging||GetFocus()==h)?5.f:3.2f,IsWindowEnabled(h)?white:soft);if(GetFocus()==h)ring(g,x,cy,8,focusAccent(),1.5f);EndPaint(h,&ps);return 0;}
 case WM_LBUTTONDOWN:if(IsWindowEnabled(h)){SetFocus(h);SetCapture(h);dragging=true;}else return 0;[[fallthrough]];
 case WM_MOUSEMOVE:{
  if(!IsWindowEnabled(h))return 0;
  int x=(short)LOWORD(b);if(!seekHover){seekHover=true;TRACKMOUSEEVENT t{sizeof(t),TME_LEAVE,h,0};TrackMouseEvent(&t);InvalidateRect(h,nullptr,FALSE);}
  showSeekTip(h,x,w);
  if(dragging){slider=std::clamp((x-6)*1000/std::max(1,w-12),0,1000);InvalidateRect(h,nullptr,FALSE);}return 0;}
 case WM_MOUSELEAVE:seekHover=false;if(!dragging)hideSeekTip();InvalidateRect(h,nullptr,FALSE);return 0;
 case WM_LBUTTONUP:if(dragging){dragging=false;ReleaseCapture();hideSeekTip();queue(SEEK);InvalidateRect(h,nullptr,FALSE);}return 0;
 case WM_CAPTURECHANGED:case WM_CANCELMODE:dragging=false;hideSeekTip();InvalidateRect(h,nullptr,FALSE);return 0;
 case WM_KEYDOWN:if(a==VK_LEFT||a==VK_RIGHT){slider=std::clamp(slider+(a==VK_LEFT?-20:20),0,1000);InvalidateRect(h,nullptr,FALSE);queue(SEEK);return 0;}break;
 case WM_GETDLGCODE:return DLGC_WANTARROWS;case WM_SETFOCUS:case WM_KILLFOCUS:case WM_ENABLE:if(!IsWindowEnabled(h))hideSeekTip();InvalidateRect(h,nullptr,FALSE);break;
 }return DefWindowProcW(h,m,a,b);
}
static LRESULT CALLBACK volume_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 RECT r;GetClientRect(h,&r);int w=r.right,cy=r.bottom/2;
 auto set=[&](int value){if(media_set_volume(std::clamp(value,0,100)))InvalidateRect(h,nullptr,FALSE);InvalidateRect(ctrl[MUTE],nullptr,FALSE);};
 switch(m){
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);RECT host;GetClientRect(wnd,&host);LinearGradientBrush bg(PointF(0,0),PointF(0,(float)r.bottom),trayColor(host.bottom-36,host.bottom),trayColor(host.bottom-3,host.bottom));g.FillRectangle(&bg,0,0,w,r.bottom);
  rounded(g,RectF(6,cy-1,w-12,2),1,surfaceColor(Color(255,91,93,103),COLOR_WINDOWTEXT));float x=6+(w-12)*std::clamp(media_volume_value(),0,100)/100.f;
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
 HMENU m=CreatePopupMenu();AppendMenuW(m,MF_STRING,HOME_NEW,L"Создать комнату");AppendMenuW(m,MF_STRING,HOME_JOIN,L"Войти по приглашению");AppendMenuW(m,MF_STRING,LOCAL,L"Открыть видео");
 POINT p{13,51};ClientToScreen(wnd,&p);UINT x=TrackPopupMenu(m,TPM_LEFTALIGN|TPM_TOPALIGN|TPM_RETURNCMD|TPM_NONOTIFY,p.x,p.y,0,wnd,nullptr);DestroyMenu(m);if(x)queue(x);
}

static LRESULT CALLBACK wnd_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 switch(m){
 case WM_NCCALCSIZE:if(a)return 0;break;
 case WM_NCHITTEST:{POINT p{(short)LOWORD(b),(short)HIWORD(b)};ScreenToClient(h,&p);RECT r;GetClientRect(h,&r);if(!fullScreen&&!IsZoomed(h)){int e=6;bool l=p.x<e,rr=p.x>r.right-e,t=p.y<e,bt=p.y>r.bottom-e;if(t&&l)return HTTOPLEFT;if(t&&rr)return HTTOPRIGHT;if(bt&&l)return HTBOTTOMLEFT;if(bt&&rr)return HTBOTTOMRIGHT;if(l)return HTLEFT;if(rr)return HTRIGHT;if(t)return HTTOP;if(bt)return HTBOTTOM;}
 if(!fullScreen&&p.y<(screen==0?63:53)){HWND child=ChildWindowFromPointEx(h,p,CWP_SKIPINVISIBLE|CWP_SKIPDISABLED|CWP_SKIPTRANSPARENT);if(child&&child!=h)return HTCLIENT;return HTCAPTION;}return HTCLIENT;}
 case WM_GETMINMAXINFO:{auto p=(MINMAXINFO*)b;p->ptMinTrackSize.x=730;p->ptMinTrackSize.y=520;MONITORINFO mi{sizeof(mi)};if(GetMonitorInfoW(MonitorFromWindow(h,MONITOR_DEFAULTTONEAREST),&mi)){p->ptMaxPosition.x=mi.rcWork.left-mi.rcMonitor.left;p->ptMaxPosition.y=mi.rcWork.top-mi.rcMonitor.top;p->ptMaxSize.x=mi.rcWork.right-mi.rcWork.left;p->ptMaxSize.y=mi.rcWork.bottom-mi.rcWork.top;}return 0;}
 case WM_SIZE:if(a==SIZE_MINIMIZED){resetMotion();hideSeekTip();hideControlTip();return 0;}layout();return 0;
 case WM_CLOSE:resetMotion();hideSeekTip();hideControlTip();closed=true;return 0;
 case WM_SETTINGCHANGE:case WM_SYSCOLORCHANGE:updateMotionPolicy();RedrawWindow(h,nullptr,nullptr,RDW_INVALIDATE|RDW_ALLCHILDREN);return 0;
 case WM_ACTIVATEAPP:if(!a){hideSeekTip();hideControlTip();resetMotion();}break;
 case WM_SHOWWINDOW:if(!a){resetMotion();hideSeekTip();hideControlTip();}break;
 case WM_NOTIFY:{NMHDR* n=(NMHDR*)b;if(n&&n->hwndFrom==controlTip&&n->code==TTN_GETDISPINFOW){auto info=(NMTTDISPINFOW*)b;int id=GetDlgCtrlID((HWND)info->hdr.idFrom);controlTipText=str(id);info->lpszText=controlTipText.data();return 0;}break;}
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
    bool wasUnread=unread>0;followBottom=chatOffset>=maxChatOffset();
    if(followBottom)unread=0;
    if(wasUnread!=(unread>0))layout();
   }
   refresh();return 0;
  }return 0;
 }
 case WM_COMMAND:{int id=LOWORD(a);
 if(HIWORD(a)==EN_CHANGE){
  if(id==SEARCH&&screen==0){layout();return 0;}
  if(id==INVITE&&screen==2){queue(INVITE_CHANGED);return 0;}
  if(id==MESSAGE){EnableWindow(ctrl[SEND],roomCanSend&&!trim(str(MESSAGE)).empty());return 0;}
 }
 if(HIWORD(a)==BN_CLICKED){
  if(id==BROWSE)browse();
  else if(id==COPY){bool ok=copyInvite();SetWindowTextW(ctrl[COPY],ok?L"Скопировано":L"Не скопировано — повторить");SetTimer(wnd,300,1700,nullptr);InvalidateRect(ctrl[COPY],nullptr,FALSE);}
  else if(id==ADVANCED){advanced=!advanced;layout();}
  else if(id==MEMBER_TOGGLE){membersOpen=true;layout();}
  else if(id==CHAT_TAB){membersOpen=false;layout();}
  else if(id==CHAT_VIS){if(chatVisible){followBottom=false;rememberAnchor();}chatVisible=!chatVisible;layout();}
  else if(id==CHAT_BOTTOM){followBottom=true;unread=0;layout();}
  else if(id==SEARCH_CLEAR&&screen==0){SetWindowTextW(ctrl[SEARCH],L"");SetFocus(ctrl[SEARCH]);layout();}
  else if(id==MENU)menu();else if(id==FULL)fullscreen();else if(id==WIN_MIN)ShowWindow(wnd,SW_MINIMIZE);else if(id==WIN_MAX)ShowWindow(wnd,IsZoomed(wnd)?SW_RESTORE:SW_MAXIMIZE);else if(id==WIN_CLOSE)closed=true;
  else if(id>=101)queue(id);
 }return 0;}
 case WM_TIMER:if(a==MOTION_TIMER){updateMotion();return 0;}if(a==300){KillTimer(wnd,300);SetWindowTextW(ctrl[COPY],L"Пригласить");InvalidateRect(ctrl[COPY],nullptr,FALSE);return 0;}break;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{auto dc=(HDC)a;SetTextColor(dc,highContrast?GetSysColor(COLOR_WINDOWTEXT):RGB(246,244,248));if((HWND)b==ctrl[SEARCH]){SetBkColor(dc,searchColor);return (LRESULT)searchBrush;}if((HWND)b==ctrl[MESSAGE]){SetBkColor(dc,messageColor);return (LRESULT)messageBrush;}SetBkColor(dc,editColor);return (LRESULT)fieldBrush;}
 case WM_DRAWITEM:{
 auto d=(DRAWITEMSTRUCT*)b;if(d->CtlType!=ODT_BUTTON)return FALSE;Graphics g(d->hDC);setupGraphics(g);int id=d->CtlID,w=d->rcItem.right,h2=d->rcItem.bottom;RECT pr,cr;GetClientRect(wnd,&pr);GetWindowRect(d->hwndItem,&cr);POINT p{cr.left,cr.top};ScreenToClient(wnd,&p);GraphicsState gs=g.Save();g.TranslateTransform(-p.x,-p.y);background(g,pr.right,pr.bottom);header(g,pr.right);
 if(screen==0&&p.y>=63)homeSurfaces(g,pr.right,pr.bottom);
 else if(screen==3&&p.y>=54)roomSurfaces(g,pr.right,pr.bottom);
 g.Restore(gs);
 bool disabled=(d->itemState&ODS_DISABLED)!=0,down=(d->itemState&ODS_SELECTED)!=0,focus=(d->itemState&ODS_FOCUS)!=0;
 float hover=disabled?0.f:motion[id].hover.value,press=disabled?0.f:std::max(down?1.f:0.f,motion[id].press.value);
 bool hot=hover>0.01f;
 Color c=disabled?Color(255,108,110,118):white;
 if(highContrast){
  bool selected=(id==CHAT_TAB&&!membersOpen)||(id==MEMBER_TOGGLE&&membersOpen)||(id==MODE_PC&&str(ADDRESS).rfind(L"127.",0)==0)||(id==MODE_LAN&&str(ADDRESS).rfind(L"127.",0)!=0);
  bool active=selected||down;Color fg=sysColor(disabled?COLOR_GRAYTEXT:active?COLOR_HIGHLIGHTTEXT:COLOR_BTNTEXT);material(g,RectF(1,1,w-2,h2-2),6,white,white,white,active);
  auto label=str(id);
  if(id==WIN_MIN||id==WIN_MAX||id==WIN_CLOSE){float x=w/2.f,y=h2/2.f;if(id==WIN_MIN)line(g,x-4,y+2,x+4,y+2,fg);else if(id==WIN_MAX){Pen p(fg,1);g.DrawRectangle(&p,x-4,y-4,8.f,8.f);}else{line(g,x-4,y-4,x+4,y+4,fg);line(g,x+4,y-4,x-4,y+4,fg);}}
  else if(id==MENU||id==LEAVE||id==CANCEL||id==SEARCH_CLEAR||id==FULL||id==MUTE||id==PLAY||id==SEND||id==BACK||id==FWD){if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,16,fg);text(g,L"10",RectF(22,h2/2.f-8,19,20),11,fg);}else icon(g,id,w/2.f,h2/2.f,22,fg);}
  else {if(id==HOME_SAMPLE)label=L"Ночной берег · Демо · 0:12";if(id==HOME_RECENT)label=mediaTitle(str(RECENT));if(id==MEMBER_TOGGLE)label=L"Участники ("+std::to_wstring(split(str(MEMBERS),L"\r\n").size())+L")";if(id==CHAT_BOTTOM)label=L"Новые сообщения ("+std::to_wstring(unread)+L")";text(g,label,RectF(4,h2/2.f-12,w-8,28),13,fg,true,1,true);}
  if(focus)outline(g,RectF(3,3,w-6,h2-6),4,active?sysColor(COLOR_HIGHLIGHTTEXT):sysColor(COLOR_HIGHLIGHT),2);return TRUE;
 }
 // Buttons render over their actual parent pixels; there are no large tinted boxes.
 if(id==WIN_MIN||id==WIN_MAX||id==WIN_CLOSE){
  if(hot||press>0)box(g,0,0,w,h2,blend(Color(0,0,0,0),id==WIN_CLOSE?Color(255,159,42,51):Color(180,78,77,94),std::max(hover,press)));
  float x=w/2.f,y=h2/2.f;if(id==WIN_MIN)line(g,x-4,y+2,x+4,y+2,c);
  else if(id==WIN_MAX){Pen p(c,1);g.DrawRectangle(&p,x-4,y-4,8.f,8.f);}
  else{line(g,x-4,y-4,x+4,y+4,c);line(g,x+4,y-4,x-4,y+4,c);}if(focus)outline(g,RectF(1,1,w-2,h2-2),3,focusAccent(),1.5f);return TRUE;
 }
 if(screen==0&&(id==HOME_SAMPLE||id==HOME_RECENT)){
  tinted(g,RectF(1,1,w-2,h2-2),18,hover,press);
  int thumb=std::min(145,w/3)-10;GraphicsState state=g.Save();GraphicsPath path;roundpath(path,RectF(7,7,thumb,h2-14.f),12);g.SetClip(&path);
  if(id==HOME_SAMPLE&&sampleArt&&sampleArt->GetLastStatus()==Ok)g.DrawImage(sampleArt,RectF(7,7,thumb,h2-14.f));
  else{box(g,7,7,thumb,h2-14.f,Color(255,39,48,61));icon(g,BROWSE,7+thumb/2.f,h2/2.f,31,white);}
  g.Restore(state);std::wstring title=id==HOME_SAMPLE?L"Ночной берег":mediaTitle(str(RECENT));
  text(g,title,RectF(thumb+21,14,w-thumb-36,28),15,white,true);
  text(g,id==HOME_SAMPLE?L"Демо · 0:12":L"Недавно открыто",RectF(thumb+21,41,w-thumb-36,25),13,muted);
  if(focus)outline(g,RectF(1,1,w-2,h2-2),18,focusAccent(),2);return TRUE;
 }
 if(screen==0&&(id==HOME_NEW||id==LOCAL||id==HOME_JOIN||id==DIRECT_URL)){
  if(id==HOME_NEW||hot||press>0||focus)tinted(g,RectF(5,3,w-10,h2-6),12,hover,press);
  if(id==HOME_NEW){icon(g,id,22,h2/2.f,22,white);text(g,L"Создать",RectF(39,9,w-44,30),17,white,true);}
  else{icon(g,id,w/2.f,23+press,28,white);text(g,id==LOCAL?L"С компьютера":id==DIRECT_URL?L"Веб-видео":L"Приглашение",RectF(1,37,w-2,29),14,white,true,1,true);}
  if(focus)outline(g,RectF(5,3,w-10,h2-6),12,focusAccent(),2);return TRUE;
 }
 if(id==MENU||id==LEAVE||id==CANCEL||id==SEARCH_CLEAR||id==FULL||id==MUTE||id==PLAY||id==BACK||id==FWD||id==SEND){
  if(id==PLAY||id==SEND){Color fill=disabled?Color(255,53,55,62):blend(blend(white,Color(255,230,231,237),hover),Color(255,194,197,209),press);circle(g,w/2.f,h2/2.f,std::min(w,h2)/2.f-2,fill);c=disabled?muted:ink;}
  else if(hot||focus||press>0)rounded(g,RectF(1,1,w-2,h2-2),5,Color((BYTE)std::min(135.f,70*hover+50*press+(focus?15:0)),220,223,240));
  if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,16,c);text(g,L"10",RectF(22,h2/2.f-8,19,20),11,c);}
  else if(id==MEMBER_TOGGLE){icon(g,id,17,h2/2.f,21,c);auto count=split(str(MEMBERS),L"\r\n").size();text(g,std::to_wstring(count),RectF(30,7,18,23),12,c,true);}
  else icon(g,id,w/2.f,h2/2.f+press,22,c);
  if(focus){if((id==PLAY||id==SEND)&&!disabled)ring(g,w/2.f,h2/2.f,std::min(w,h2)/2.f-4,focusAccent(true),2);else outline(g,RectF(1,1,w-2,h2-2),6,focusAccent(),1.8f);}return TRUE;
 }
 auto label=str(id);
 if(id==CHAT_VIS){tinted(g,RectF(1,1,w-2,h2-2),16,hover,press);icon(g,CHAT_VIS,17,h2/2.f,18,muted);text(g,label,RectF(29,h2/2.f-9,w-34,23),12,white,true,1);if(focus)outline(g,RectF(1,1,w-2,h2-2),16,focusAccent(),1.8f);return TRUE;}
 if(id==CHAT_TAB||id==MEMBER_TOGGLE||id==CHAT_BOTTOM){
  bool selected=id==CHAT_TAB?!membersOpen:id==MEMBER_TOGGLE?membersOpen:false;
  if(id==CHAT_BOTTOM||hot||press>0)tinted(g,RectF(1,1,w-2,h2-2),8,hover,press);
  if(selected)line(g,11,h2-3,w-11,h2-3,focusAccent(),2.f);
  if(id==MEMBER_TOGGLE)label=L"Участники ("+std::to_wstring(split(str(MEMBERS),L"\r\n").size())+L")";
  if(id==CHAT_BOTTOM)label=L"Новые сообщения ("+std::to_wstring(unread)+L")";
  text(g,label,RectF(4,h2/2.f-9,w-8,22),13,selected||id==CHAT_BOTTOM?white:muted,selected,1);
  if(focus)outline(g,RectF(1,1,w-2,h2-2),8,focusAccent(),1.8f);return TRUE;
 }
 if(id==MODE_PC||id==MODE_LAN){bool pc=str(ADDRESS).rfind(L"127.",0)==0||str(ADDRESS).rfind(L"[::1]",0)==0;bool selected=(id==MODE_PC)==pc;
  if(selected)material(g,RectF(1,1,w-2,h2-2),9,blend(white,Color(255,218,219,226),press),blend(Color(255,223,222,231),Color(255,199,198,209),press),Color(87,255,255,255));else tinted(g,RectF(1,1,w-2,h2-2),9,hover,press);
  text(g,label,RectF(4,h2/2.f-9,w-8,24),14,selected?ink:white,selected,1);if(focus)outline(g,RectF(1.5f,1.5f,w-3,h2-3),9,focusAccent(selected),2);return TRUE;}
 if(id==COPY){tinted(g,RectF(1,1,w-2,h2-2),8,hover,press);icon(g,id,17,h2/2.f,20,white);text(g,label,RectF(34,6,w-38,24),13,white);if(focus)outline(g,RectF(1,1,w-2,h2-2),8,focusAccent(),1.8f);return TRUE;}
 bool primary=id==CREATE||id==JOIN||id==OPEN_OFFICIAL;float radius=primary?h2/2.f:10.f;
 if(primary&&!disabled){material(g,RectF(1,1,w-2,h2-2),radius,blend(blend(white,Color(255,255,255,255),hover),Color(255,223,221,235),press),blend(blend(Color(255,223,222,231),Color(255,238,238,244),hover),Color(255,200,198,212),press),Color(95,255,255,255));c=ink;}
 else if(disabled)rounded(g,RectF(1,1,w-2,h2-2),radius,Color(255,44,45,51));else tinted(g,RectF(1,1,w-2,h2-2),radius,hover,press);
 if(id==HOME_INVITE_CTA){icon(g,id,18,h2/2.f,18,white);text(g,label,RectF(34,h2/2.f-10,w-43,24),14,white,true,0);}
 else if(id==ADVANCED){icon(g,id,15,h2/2.f,18,muted);text(g,label,RectF(31,h2/2.f-9,w-42,24),14,muted);}
 else text(g,label,RectF(5,h2/2.f-11,w-10,26),15,c,primary,1);
 if(focus)outline(g,RectF(1.5f,1.5f,w-3,h2-3),radius,focusAccent(primary&&!disabled),2);return TRUE;
 }

 }return DefWindowProcW(h,m,a,b);
}
extern "C" long gui_open(int hidden){
 instance=GetModuleHandleW(nullptr);HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);if(FAILED(hr))return hr;com=true;GdiplusStartupInput gs;if(GdiplusStartup(&gdiToken,&gs,nullptr)!=Ok)return E_FAIL;
 INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_BAR_CLASSES|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
 wchar_t modPath[4096];DWORD n=GetModuleFileNameW(nullptr,modPath,4096);if(n>0&&n<4096){std::wstring p(modPath,n);auto a=p.find_last_of(L"\\/");if(a!=std::wstring::npos){p=p.substr(0,a+1)+L"watch-demo.png";sampleArt=Image::FromFile(p.c_str());}}
 font=CreateFontW(-17,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 fieldBrush=CreateSolidBrush(editColor);blackBrush=CreateSolidBrush(RGB(0,0,0));searchBrush=CreateSolidBrush(searchColor);messageBrush=CreateSolidBrush(messageColor);
 WNDCLASSW c{};c.lpfnWndProc=wnd_proc;c.hInstance=instance;c.lpszClassName=L"RaveRustMainV3";c.hCursor=LoadCursor(nullptr,IDC_ARROW);if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=video_proc;c.lpszClassName=L"RaveRustVideoV3";c.hbrBackground=blackBrush;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=slider_proc;c.lpszClassName=L"RaveRustSliderV3";c.hbrBackground=nullptr;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=volume_proc;c.lpszClassName=L"RaveRustVolumeV3";if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 wnd=CreateWindowExW(0,L"RaveRustMainV3",L"Rave-Rust",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1120,650,nullptr,nullptr,instance,nullptr);if(!wnd)return HRESULT_FROM_WIN32(GetLastError());
 BOOL yes=TRUE;DwmSetWindowAttribute(wnd,20,&yes,sizeof(yes));COLORREF title=RGB(20,24,35);DwmSetWindowAttribute(wnd,35,&title,sizeof(title));
 edit(INVITE,ES_AUTOHSCROLL,14000,L"Вставьте ссылку-приглашение");edit(NAME,ES_AUTOHSCROLL,24);SetWindowTextW(ctrl[NAME],L"Гость");edit(ADDRESS,ES_AUTOHSCROLL,80);SetWindowTextW(ctrl[ADDRESS],L"127.0.0.1:39652");
 edit(PATH,ES_AUTOHSCROLL,3500,L"Выбрать видео");edit(MESSAGE,ES_AUTOHSCROLL,180,L"Сообщение…");edit(SEARCH,ES_AUTOHSCROLL,100,L"Поиск локального видео…");
 // hidden backing controls are kept for the Rust API and tests.
 edit(STATUS,ES_AUTOHSCROLL,2000);edit(MEMBERS,ES_MULTILINE,3000);edit(CHAT,ES_MULTILINE,12000);edit(TIME,ES_AUTOHSCROLL,100);edit(RECENT,ES_AUTOHSCROLL,3500);
 btn(BROWSE,L"Выбрать");btn(CREATE,L"Создать комнату");btn(JOIN,L"Войти в Rave-Rust");btn(OPEN_OFFICIAL,L"Открыть ссылку Rave");btn(LEAVE,L"Выйти");btn(COPY,L"Пригласить");
 btn(PLAY,L"Играть");btn(BACK,L"Назад на 10 секунд");btn(FWD,L"Вперёд на 10 секунд");btn(SEND,L"Отправить сообщение");
 btn(SEARCH_CLEAR,L"Очистить поиск");btn(HOME_NEW,L"Создать комнату");btn(HOME_JOIN,L"Войти по ссылке");btn(HOME_INVITE_CTA,L"Войти по ссылке");btn(HOME_SAMPLE,L"Демонстрационное видео   ·   12 сек.");btn(LOCAL,L"Локальное видео");btn(ADVANCED,L"Настройки сети");btn(CANCEL,L"Назад");btn(MEMBER_TOGGLE,L"Участники");btn(CHAT_TAB,L"Чат");btn(CHAT_BOTTOM,L"Новые сообщения");btn(CHAT_VIS,L"Скрыть чат");btn(MUTE,L"Выключить звук");btn(FULL,L"На весь экран");btn(MENU,L"Меню");btn(WIN_MIN,L"Свернуть");btn(WIN_MAX,L"Развернуть");btn(WIN_CLOSE,L"Закрыть");btn(HOME_RECENT,L"Недавнее видео");btn(MODE_PC,L"Этот ПК");btn(MODE_LAN,L"Локальная сеть");btn(DIRECT_URL,L"Веб-видео");
 video=CreateWindowExW(0,L"RaveRustVideoV3",L"",WS_CHILD,0,0,1,1,wnd,nullptr,instance,nullptr);
 child(L"RaveRustSliderV3",L"Позиция видео",SEEK,WS_TABSTOP);child(L"RaveRustVolumeV3",L"Громкость",VOLUME,WS_TABSTOP);
 for(int id:{LEAVE,PLAY,BACK,FWD,SEEK,SEND})EnableWindow(ctrl[id],FALSE);
 SetWindowPos(wnd,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER);updateMotionPolicy();DragAcceptFiles(wnd,TRUE);layout();if(!hidden){ShowWindow(wnd,SW_SHOWNORMAL);UpdateWindow(wnd);}return S_OK;
}
extern "C" HWND gui_surface(){return video;} extern "C" int gui_is_full(){return fullScreen?1:0;} extern "C" int gui_shown(int id){return id>=0&&id<150&&ctrl[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)?1:0;} extern "C" void gui_browse(){browse();}
extern "C" int gui_page(){return screen;}
extern "C" void gui_screen(int page){
 int next=std::clamp(page,0,3);bool changed=screen!=next;
 if(fullScreen&&next!=3)fullscreen();
 screen=next;
 if(changed){
  resetMotion();DragAcceptFiles(wnd,screen==0);hideSeekTip();hideControlTip();seekHover=false;if(screen==0)advanced=false;if(screen==3){chatVisible=true;videoFit={};mediaW=mediaH=0;lastSizeCheck=0;}
  membersOpen=false;memberOffset=0;followBottom=true;chatOffset=0;unread=0;anchorPending=false;
 }
 layout();
 if(changed&&IsWindowVisible(wnd)){
  HWND focus=screen==2?ctrl[INVITE]:screen==1?ctrl[NAME]:screen==0?ctrl[SEARCH]:ctrl[MESSAGE];
  if(focus)SetFocus(focus);
 }
}
extern "C" void gui_join_mode(int mode){int value=std::clamp(mode,0,3);if(joinMode!=value){joinMode=value;if(screen==2)layout();}}
extern "C" void gui_room_status(int kind){int value=std::clamp(kind,0,2);if(roomStatusKind!=value){roomStatusKind=value;if(screen==3&&!fullScreen){RECT r;GetClientRect(wnd,&r);RECT strip{0,54,r.right-sideWidth(r.right),80};InvalidateRect(wnd,&strip,FALSE);}}}
extern "C" void gui_resize(int w,int h){if(wnd)SetWindowPos(wnd,nullptr,0,0,std::clamp(w,730,1800),std::clamp(h,520,1000),SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);}
static int stepFormTab(bool backwards,int from=-1){
 if(screen!=1&&screen!=2)return 0;
 std::vector<int> order=screen==1?std::vector<int>{CANCEL,NAME,PATH,BROWSE,MODE_PC,MODE_LAN,ADVANCED,ADDRESS,CREATE,WIN_MIN,WIN_MAX,WIN_CLOSE}:std::vector<int>{CANCEL,INVITE,NAME,PATH,BROWSE,JOIN,OPEN_OFFICIAL,WIN_MIN,WIN_MAX,WIN_CLOSE};
 order.erase(std::remove_if(order.begin(),order.end(),[](int id){return !ctrl[id]||!(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)||!IsWindowEnabled(ctrl[id]);}),order.end());if(order.empty())return 0;
 auto it=std::find_if(order.begin(),order.end(),[&](int id){return from>=0?from==id:ctrl[id]==GetFocus();});size_t idx=it==order.end()?(backwards?order.size()-1:0):((it-order.begin())+order.size()+(backwards?-1:1))%order.size();if(from<0)SetFocus(ctrl[order[idx]]);return order[idx];
}
extern "C" int gui_test_form_tab(int start,int backwards){return stepFormTab(backwards!=0,start);}
extern "C" int gui_pump(){
 MSG m;while(PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){
  if(m.message==WM_QUIT)closed=true;
  if(m.message==WM_KEYDOWN&&screen==0&&!fullScreen){
   if((GetKeyState(VK_CONTROL)&0x8000)&&m.wParam=='K'){SetFocus(ctrl[SEARCH]);continue;}
   if((GetKeyState(VK_CONTROL)&0x8000)&&m.wParam=='O'){queue(LOCAL);continue;}
   if(m.wParam==VK_ESCAPE&&GetFocus()==ctrl[SEARCH]&&!str(SEARCH).empty()){SetWindowTextW(ctrl[SEARCH],L"");layout();continue;}
  }
  if(m.message==WM_KEYDOWN&&m.wParam==VK_TAB&&(screen==1||screen==2)){stepFormTab((GetKeyState(VK_SHIFT)&0x8000)!=0);continue;}
  if(m.message==WM_KEYDOWN&&m.wParam==VK_F11){fullscreen();continue;}
  if(fullScreen&&m.message==WM_KEYDOWN&&m.wParam==VK_ESCAPE){fullscreen();continue;}
  if(m.message==WM_KEYDOWN&&m.wParam==VK_RETURN&&GetFocus()==ctrl[MESSAGE]){if(IsWindowEnabled(ctrl[SEND]))queue(SEND);continue;}
  if(wnd&&IsDialogMessageW(wnd,&m))continue;TranslateMessage(&m);DispatchMessageW(&m);
 }if(closed)return -1;if(events.empty())return 0;int x=events.front();events.pop_front();return x;
}
extern "C" void gui_wait(unsigned ms){MsgWaitForMultipleObjectsEx(0,nullptr,ms,QS_ALLINPUT,MWMO_INPUTAVAILABLE);}
extern "C" int gui_read(int id,wchar_t* textOut,int count){if(id<0||id>=150||!ctrl[id])return 0;return GetWindowTextW(ctrl[id],textOut,count);}
extern "C" void gui_write(int id,const wchar_t* t){
 if(id<0||id>=150||!ctrl[id]||str(id)==t)return;SetWindowTextW(ctrl[id],t);
 if(id==ADDRESS){InvalidateRect(ctrl[MODE_PC],nullptr,FALSE);InvalidateRect(ctrl[MODE_LAN],nullptr,FALSE);}
 if(id==RECENT&&screen==0)layout();
 if(id==STATUS||id==TIME||id==PATH||id==MEMBERS||id==NAME){
  if(screen==3&&(id==TIME||id==STATUS||id==PATH)){
   RECT r;GetClientRect(wnd,&r);int rx=r.right-sideWidth(r.right);
   RECT dirty=id==TIME?RECT{236,r.bottom-33,rx-36,r.bottom}:RECT{0,54,rx,80};
   if(dirty.right>dirty.left)InvalidateRect(wnd,&dirty,FALSE);return;
  }
  if(id==MEMBERS&&screen==3){if(membersOpen)layout();else InvalidateRect(ctrl[MEMBER_TOGGLE],nullptr,FALSE);}
  refresh();
 }
}
extern "C" void gui_chat_update(const wchar_t* display,const wchar_t* data){
 if(!ctrl[CHAT])return;
 rememberAnchor();std::vector<ChatRow> next;
 for(auto& raw:split(data?data:L"",L"\x001e")){
  size_t a=raw.find(L'\x001f'),b=a==std::wstring::npos?a:raw.find(L'\x001f',a+1);
  if(a==std::wstring::npos||b==std::wstring::npos||next.size()>=24)continue;
  ChatRow row{raw.substr(0,a),raw.substr(a+1,b-a-1),raw.substr(b+1)};
  if(!followBottom&&std::none_of(chatRows.begin(),chatRows.end(),[&](const ChatRow& old){return old.id==row.id;}))unread=std::min(99,unread+1);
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
extern "C" void gui_progress(int v,uint64_t duration){
 seekDuration=duration;
 if(!dragging&&slider!=v){slider=v;if(ctrl[SEEK])InvalidateRect(ctrl[SEEK],nullptr,FALSE);}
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

extern "C" int gui_seek(){return slider;}
extern "C" void gui_click(int id){if(id>=0&&id<150&&ctrl[id])SendMessageW(ctrl[id],BM_CLICK,0,0);}
extern "C" void gui_close(){resetMotion();hideSeekTip();if(seekTip){DestroyWindow(seekTip);seekTip=nullptr;}if(controlTip){DestroyWindow(controlTip);controlTip=nullptr;}if(wnd)DestroyWindow(wnd);if(font)DeleteObject(font);if(searchBrush)DeleteObject(searchBrush);if(messageBrush)DeleteObject(messageBrush);if(fieldBrush)DeleteObject(fieldBrush);if(blackBrush)DeleteObject(blackBrush);if(sampleArt)delete sampleArt;if(gdiToken)GdiplusShutdown(gdiToken);if(com)CoUninitialize();wnd=nullptr;video=nullptr;}


extern "C" long gui_capture(const wchar_t* file){
 if(!wnd)return E_FAIL;UpdateWindow(wnd);RECT r;GetWindowRect(wnd,&r);int w=r.right-r.left,h=r.bottom-r.top;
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
