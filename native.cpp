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
using namespace Gdiplus;
extern "C" void fit_media();
static HWND wnd=nullptr,video=nullptr;static HINSTANCE instance=nullptr;static HFONT font=nullptr;
static HBRUSH fieldBrush=nullptr,blackBrush=nullptr,searchBrush=nullptr;static bool closed=false,com=false,advanced=false,membersOpen=false;
static ULONG_PTR gdiToken=0;static Image* sampleArt=nullptr;
static std::deque<int> events;
enum ID{PATH=10,NAME=11,ADDRESS=12,INVITE=13,MESSAGE=14,STATUS=15,MEMBERS=16,CHAT=17,TIME=18,
 BROWSE=101,CREATE=102,JOIN=103,LEAVE=104,COPY=105,PLAY=106,BACK=107,FWD=108,SEND=109,SEEK=110,
 HOME_NEW=120,HOME_JOIN=121,HOME_SAMPLE=122,LOCAL=123,ADVANCED=124,CANCEL=125,MEMBER_TOGGLE=126,MUTE=127,FULL=128,MENU=129,WIN_MIN=130,WIN_MAX=131,WIN_CLOSE=132,HOME_RECENT=133,MODE_PC=134,MODE_LAN=135,DIRECT_URL=136,OPEN_OFFICIAL=137,SEARCH=19};
static HWND ctrl[150]={};
static int screen=0,hovered=0,slider=0,chatScroll=0;static bool dragging=false,fullScreen=false;static WINDOWPLACEMENT restorePlace{sizeof(WINDOWPLACEMENT)};static LONG_PTR restoreStyle=0;static std::wstring trim(std::wstring);
static RECT roomChat{};
static const COLORREF editColor=RGB(34,37,45);
static Color white(255,248,248,250),muted(255,190,191,197),soft(255,141,143,151),ink(255,15,17,20),
 lavender(255,188,192,252),panel(255,34,37,45),border(255,57,60,69),night(255,5,6,9),green(255,119,210,177);

static void queue(int id){if(events.size()<32)events.push_back(id);}
static std::wstring str(int id){if(id<0||id>=150||!ctrl[id])return L"";int n=GetWindowTextLengthW(ctrl[id]);std::wstring s(n+1,L'\0');GetWindowTextW(ctrl[id],s.data(),n+1);s.resize(n);return s;}
static void refresh(){if(wnd)InvalidateRect(wnd,nullptr,FALSE);}
static void roundpath(GraphicsPath& p,RectF a,float r){
 r=std::min(r,std::min(a.Width,a.Height)/2);float d=r*2;
 if(r<0.5f){p.AddRectangle(a);return;}p.AddArc(a.X,a.Y,d,d,180,90);p.AddArc(a.GetRight()-d,a.Y,d,d,270,90);
 p.AddArc(a.GetRight()-d,a.GetBottom()-d,d,d,0,90);p.AddArc(a.X,a.GetBottom()-d,d,d,90,90);p.CloseFigure();
}
static void rounded(Graphics& g,RectF a,float r,Color c){GraphicsPath p;roundpath(p,a,r);SolidBrush b(c);g.FillPath(&b,&p);}
static void outline(Graphics& g,RectF a,float r,Color c,float n=1){GraphicsPath p;roundpath(p,a,r);Pen b(c,n);g.DrawPath(&b,&p);}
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
 else if(id==HOME_JOIN||id==JOIN||id==COPY||id==DIRECT_URL){g.DrawArc(&p,x-a*.8f,y-a*.2f,k*2,k*1.7f,45,280);g.DrawArc(&p,x-a*.1f,y-a*.8f,k*2,k*1.7f,220,280);line(g,x-k*.2f,y+k*.3f,x+k*.5f,y-k*.3f,c);}
 else if(id==BACK||id==FWD){
  float sign=id==BACK?-1.f:1.f;g.DrawArc(&p,x-a*.65f,y-a*.65f,a*1.3f,a*1.3f,id==BACK?250.f:-25.f,285.f);
  line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.66f,y-a*.58f,c);line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.22f,y-a*.17f,c);
 }
 else if(id==PLAY){bool pause=str(PLAY).find(L"Пауза")!=std::wstring::npos||str(PLAY).find(L"Pause")!=std::wstring::npos;if(pause){box(g,x-4,y-7,3,14,c);box(g,x+2,y-7,3,14,c);}else tri(g,x,y,s*.63f,c);}
 else if(id==BROWSE||id==LOCAL||id==HOME_SAMPLE){GraphicsPath r;roundpath(r,RectF(x-a*.85f,y-a*.62f,s*.84f,s*.62f),3);g.DrawPath(&p,&r);tri(g,x,y,s*.38f,c);}
 else if(id==LEAVE||id==CANCEL){line(g,x-a*.45f,y-a*.45f,x+a*.45f,y+a*.45f,c,2);line(g,x+a*.45f,y-a*.45f,x-a*.45f,y+a*.45f,c,2);}
 else if(id==SEND){PointF pts[4]={{x-a*.7f,y-a*.6f},{x+a*.72f,y},{x-a*.7f,y+a*.6f},{x-a*.32f,y}};g.DrawPolygon(&p,pts,4);line(g,x-a*.32f,y,x+a*.5f,y,c);}
 else if(id==MENU){for(int i=-1;i<=1;i++)line(g,x-a*.75f,y+i*5,x+a*.75f,y+i*5,c,2);}
 else if(id==MEMBER_TOGGLE){circle(g,x-3,y-4,3,c);circle(g,x+5,y-3,2.5f,c);g.DrawArc(&p,x-10,y+1,13.f,10.f,180.f,180.f);g.DrawArc(&p,x+1,y+2,10.f,8.f,180.f,180.f);}
 else if(id==MUTE){PointF pts[6]={{x-9,y-3},{x-5,y-3},{x+2,y-8},{x+2,y+8},{x-5,y+3},{x-9,y+3}};g.DrawPolygon(&p,pts,6);if(str(MUTE).find(L"Включ")!=std::wstring::npos)line(g,x+5,y-5,x+10,y+5,c);else{g.DrawArc(&p,x-2,y-6,12.f,12.f,-45.f,90.f);}}
 else if(id==FULL){for(int sx:{-1,1})for(int sy:{-1,1}){line(g,x+sx*8,y+sy*8,x+sx*3,y+sy*8,c,1.8);line(g,x+sx*8,y+sy*8,x+sx*8,y+sy*3,c,1.8);}}
 else if(id==ADVANCED){line(g,x-a*.45f,y-a*.2f,x,y+a*.22f,c);line(g,x,y+a*.22f,x+a*.45f,y-a*.2f,c);}
}
static void setupGraphics(Graphics& g){g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetPixelOffsetMode(PixelOffsetModeHighQuality);g.SetTextRenderingHint(TextRenderingHintClearTypeGridFit);}
static LRESULT CALLBACK button_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 int id=GetDlgCtrlID(h);if(m==WM_MOUSEMOVE&&hovered!=id){hovered=id;TRACKMOUSEEVENT t{sizeof(t),TME_LEAVE,h,0};TrackMouseEvent(&t);InvalidateRect(h,nullptr,FALSE);}
 if(m==WM_MOUSELEAVE&&hovered==id){hovered=0;InvalidateRect(h,nullptr,FALSE);}return DefSubclassProc(h,m,a,b);
}
static LRESULT CALLBACK edit_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 if(m==WM_PAINT){LRESULT v=DefSubclassProc(h,m,a,b);int id=GetDlgCtrlID(h);if(GetWindowTextLengthW(h)==0&&GetFocus()!=h){const wchar_t* cue=id==MESSAGE?L"Сообщение…":id==PATH?L"Файл или HTTPS-ссылка":id==INVITE?L"Вставить приглашение":id==SEARCH?L"Поиск локального видео…":nullptr;if(cue){HDC dc=GetDC(h);RECT r;GetClientRect(h,&r);r.left+=12;SetTextColor(dc,RGB(149,164,194));SetBkMode(dc,TRANSPARENT);SelectObject(dc,font);DrawTextW(dc,cue,-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS);ReleaseDC(h,dc);}}return v;}if(m==WM_SETFOCUS||m==WM_KILLFOCUS){InvalidateRect(h,nullptr,TRUE);}return DefSubclassProc(h,m,a,b);}
static HWND child(const wchar_t* cls,const wchar_t* t,int id,DWORD style,DWORD ex=0){
 auto h=CreateWindowExW(ex,cls,t,WS_CHILD|style,0,0,1,1,wnd,(HMENU)(INT_PTR)id,instance,nullptr);if(id>=0&&id<150)ctrl[id]=h;SendMessageW(h,WM_SETFONT,(WPARAM)font,TRUE);return h;
}
static HWND edit(int id,DWORD flags,int lim,const wchar_t* hint=nullptr){
 HWND h=child(L"EDIT",L"",id,WS_TABSTOP|flags);SendMessageW(h,EM_LIMITTEXT,lim,0);SendMessageW(h,EM_SETMARGINS,EC_LEFTMARGIN|EC_RIGHTMARGIN,MAKELPARAM(12,12));if(hint)SetWindowSubclass(h,edit_sub,1,0);return h;
}
static HWND btn(int id,const wchar_t* t){auto h=child(L"BUTTON",t,id,WS_TABSTOP|BS_OWNERDRAW);SetWindowSubclass(h,button_sub,1,0);return h;}
static void place(int id,int x,int y,int w,int h,bool visible=true){
 if(!ctrl[id])return;MoveWindow(ctrl[id],x,y,std::max(1,w),std::max(1,h),FALSE);ShowWindow(ctrl[id],visible?SW_SHOWNA:SW_HIDE);
}
static void hideAll(){
 for(int i:{PATH,NAME,ADDRESS,INVITE,MESSAGE,BROWSE,CREATE,JOIN,LEAVE,COPY,PLAY,BACK,FWD,SEND,SEEK,HOME_NEW,HOME_JOIN,HOME_SAMPLE,LOCAL,ADVANCED,CANCEL,MEMBER_TOGGLE,MUTE,FULL,MENU,WIN_MIN,WIN_MAX,WIN_CLOSE,HOME_RECENT,SEARCH,MODE_PC,MODE_LAN,DIRECT_URL,OPEN_OFFICIAL})if(ctrl[i])ShowWindow(ctrl[i],SW_HIDE);
 if(video)ShowWindow(video,SW_HIDE);
}
static void layout(){
 if(!wnd||!ctrl[PATH])return;RECT r;GetClientRect(wnd,&r);int W=r.right,H=r.bottom;
 hideAll();
 if(screen==0){
  int rail=std::max(150,W*15/100),rw=W-rail, col=(rw-20)/2;
  place(MENU,8,11,38,38);
  place(SEARCH,43,73,rw-54,30);
  auto q=trim(str(SEARCH));std::wstring lc=q;std::transform(lc.begin(),lc.end(),lc.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});
  bool found=lc.empty()||std::wstring(L"ночной берег демонстрационный ролик локальное видео").find(lc)!=std::wstring::npos;
  place(HOME_SAMPLE,8,155,col-5,85,found);
  place(HOME_NEW,8+col,155,col-5,85,lc.empty());
  auto current=trim(str(PATH));bool recent=!current.empty()&&current.find(L"watch-demo.mp4")==std::wstring::npos;
  std::wstring rec=current;std::transform(rec.begin(),rec.end(),rec.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});bool showRecent=recent&&(lc.empty()||rec.find(lc)!=std::wstring::npos);place(HOME_RECENT,8,lc.empty()?251:250,col-5,85,showRecent);
  place(LOCAL,rw+7,118,rail-14,65);place(DIRECT_URL,rw+7,187,rail-14,66);
  place(HOME_JOIN,rw+7,254,rail-14,66);
 } else if(screen==1||screen==2){
  int formW=std::min(540,W-70),x=(W-formW)/2,y=H<590?83:112;
  place(CANCEL,8,10,42,38);
  place(NAME,x+5,y+74,formW-10,32);
  place(PATH,x+5,y+150,formW-115,32);place(BROWSE,x+formW-105,y+142,105,43);
  if(screen==2)place(INVITE,x+5,y+225,formW-10,32);
  else{int half=(formW-16)/2;place(MODE_PC,x+5,y+212,half,34);place(MODE_LAN,x+5+half+6,y+212,half,34);place(ADVANCED,x+5,y+251,formW-10,29);if(advanced)place(ADDRESS,x+5,y+302,formW-10,31);}
  int by=y+(screen==1?(advanced?351:294):285);
  if(screen==1)place(CREATE,x+5,by,formW-10,42);
  else{
   int joinW=(formW-16)/2;
   place(JOIN,x+5,by,joinW,42);
   place(OPEN_OFFICIAL,x+5+joinW+6,by,formW-10-joinW-6,42);
  }
 } else {
   int side=fullScreen?0:std::clamp(W*31/100,285,370),rx=W-side, left=rx;
   if(!fullScreen){place(LEAVE,8,8,44,38);place(MEMBER_TOGGLE,W-149,9,49,35);place(COPY,rx+14,123,side-28,34);}
   int top=fullScreen?0:80;MoveWindow(video,0,top,left-1,std::max(135,H-top-42),FALSE);ShowWindow(video,SW_SHOWNA);
   place(SEEK,7,H-43,left-14,13);place(PLAY,6,H-32,34,30);place(MUTE,43,H-32,33,30);place(BACK,80,H-32,42,30);place(FWD,124,H-32,42,30);place(FULL,left-38,H-32,32,30);
   if(!fullScreen){
    place(MESSAGE,rx+12,H-38,side-61,25,!membersOpen);place(SEND,W-43,H-43,39,38,!membersOpen);
    roomChat={rx+1,210,W,H-52};
   }
   fit_media();
 }
 if(!fullScreen){place(WIN_MIN,W-79,2,25,21);place(WIN_MAX,W-53,2,25,21);place(WIN_CLOSE,W-27,2,25,21);}
 refresh();
}
static void wash(Graphics& g,RectF rect,Color center){
 GraphicsPath p;p.AddEllipse(rect);PathGradientBrush b(&p);b.SetCenterColor(center);Color surround(0,center.GetR(),center.GetG(),center.GetB());INT n=1;b.SetSurroundColors(&surround,&n);g.FillPath(&b,&p);
}
static void background(Graphics& g,int W,int H){
 if(screen==3){box(g,0,0,W,H,night);return;}
 if(screen!=0){box(g,0,0,W,H,Color(255,16,19,25));return;}
 // Color layout from the public Rave lobby reference: warm muted center-left, blue/violet right.
 LinearGradientBrush b(PointF(0,0),PointF((float)W,(float)H),Color(255,24,16,23),Color(255,35,8,93));g.FillRectangle(&b,0,0,W,H);
 wash(g,RectF(-W*.15f,-H*.48f,W*1.1f,H*1.5f),Color(190,146,89,67));
 wash(g,RectF(W*.40f,-H*.40f,W*.9f,H*1.5f),Color(180,44,0,167));
 wash(g,RectF(-W*.18f,H*.37f,W*.95f,H*1.06f),Color(122,38,30,37));
}

static void mark(Graphics& g,float x,float y){
 circle(g,x-10,y,12,Color(255,89,103,171));circle(g,x+10,y,12,Color(255,167,169,234));tri(g,x+5,y,10,white);
}
static void header(Graphics& g,int W){
 if(fullScreen)return;
 int height=screen==0?63:53;Color h=screen==0?Color(76,8,7,19):Color(255,8,9,12);box(g,0,0,W,height,h);
 line(g,0,height,W,height,screen==0?Color(80,245,245,255):Color(255,57,59,65));
 text(g,L"Rave-Rust",RectF(W/2.f-114,screen==0?15:10,228,40),26,white,true,1);
}
static void sourceIcon(Graphics& g,float x,float y,int id){
 rounded(g,RectF(x,y,48,48),14,Color(255,55,61,94));icon(g,id,x+24,y+24,25,white);
}
static void drawHome(Graphics& g,int W,int H){
 int rail=std::max(150,W*15/100),rw=W-rail,col=(rw-20)/2;
 box(g,rw,63,rail,H-63,Color(58,12,10,33));line(g,rw,63,rw,H,Color(101,203,195,230));
 box(g,0,63,rw,44,Color(255,95,82,109));
 ring(g,23,84,8,white,2);line(g,29,90,35,96,white,2);
 text(g,L"Начать",RectF(rw+13,75,rail-24,30),20,white,false);
 // Reference-shaped feed, honest data: selected local media, no fictitious live rooms.
 text(g,L"Локальные видео",RectF(14,119,rw-28,32),22,white,false);
 auto q=trim(str(SEARCH));if(!q.empty()){
  auto lc=q;std::transform(lc.begin(),lc.end(),lc.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});
  auto current=trim(str(PATH));std::transform(current.begin(),current.end(),current.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});if(std::wstring(L"ночной берег демонстрационный ролик локальное видео").find(lc)==std::wstring::npos&&(current.empty()||current.find(lc)==std::wstring::npos))text(g,L"Нет видео с таким названием.",RectF(16,162,rw-32,40),16,white);
 }else{
  text(g,L"Комнаты по приглашению",RectF(14,348,rw-28,29),20,white,false);
  text(g,L"Нет активных комнат. Создай свою или войди по приглашению.",RectF(16,385,rw-32,51),15,muted,false,0,true);
 }
 // A narrow source rail as in the reference. Only actionable sources look active.
 line(g,rw+16,332,W-16,332,Color(88,224,221,245));
 text(g,L"Не подключены",RectF(rw+14,345,rail-28,26),12,muted,false,1);
 text(g,L"YouTube",RectF(rw+6,380,rail-12,28),21,Color(175,203,194,226),true,1);
 text(g,L"Netflix",RectF(rw+6,425,rail-12,28),21,Color(144,203,194,226),true,1);
 text(g,L"Drive",RectF(rw+6,470,rail-12,28),21,Color(125,203,194,226),true,1);
}

static void drawSetup(Graphics& g,int W,int H){
 int fw=std::min(540,W-70),x=(W-fw)/2,y=H<590?83:112,bottom=y+(screen==1?(advanced?398:346):340);
 text(g,screen==1?L"Создать комнату":L"Войти в комнату",RectF(x+5,y-26,fw-10,39),23,white,true);
 auto label=[&](const wchar_t* s,int yy){text(g,s,RectF(x+5,yy,fw-10,25),14,muted);};
 auto field=[&](int yy,int wid){rounded(g,RectF(x+5,yy,wid,44),8,Color(255,34,37,45));};
 label(L"Имя",y+41);field(y+66,fw-10);
 label(L"Видео или ссылка MP4",y+119);field(y+142,fw-115);
 if(screen==2){label(L"Приглашение",y+194);field(y+217,fw-10);}
 else{label(L"Где будет доступна комната",y+185);if(advanced){label(L"IP и порт ведущего",y+275);field(y+294,fw-10);}}
 auto s=str(STATUS);if(!s.empty())text(g,s,RectF(x+5,bottom+12,fw-10,65),14,muted,false,0,true);
}

static std::vector<std::wstring> split(const std::wstring& s,const std::wstring& delim){
 std::vector<std::wstring> v;size_t p=0;while(p<s.size()){auto n=s.find(delim,p);if(n==std::wstring::npos)n=s.size();if(n>p)v.push_back(s.substr(p,n-p));p=n+delim.size();}return v;
}
static std::wstring trim(std::wstring n){auto a=n.find_first_not_of(L" \t");if(a==std::wstring::npos)return L"";return n.substr(a,n.find_last_not_of(L" \t")-a+1);}
static Color avatarColor(const std::wstring& n){unsigned h=2166136261;for(auto c:n)h=(h^c)*16777619;Color palette[]={Color(255,111,103,184),Color(255,66,135,155),Color(255,161,91,135),Color(255,82,141,123),Color(255,175,126,99)};return palette[h%5];}
static void avatar(Graphics& g,const std::wstring& name,float x,float y,float r){
 circle(g,x,y,r,avatarColor(name));std::wstring ch=name.empty()?L"?":name.substr(0,1);text(g,ch,RectF(x-r,y-r+2,2*r,2*r),r*1.13f,white,true,1);
}
static void drawRoom(Graphics& g,int W,int H){
 int side=fullScreen?0:std::clamp(W*31/100,285,370),rx=W-side;
 auto members=split(str(MEMBERS),L"\r\n");auto chat=split(str(CHAT),L"\r\n\r\n");
 std::wstring path=str(PATH);auto off=path.find_last_of(L"\\/");if(off!=std::wstring::npos)path=path.substr(off+1);auto query=path.find(L"?");if(query!=std::wstring::npos)path.resize(query);
 if(!fullScreen){
  box(g,rx,54,side,H-54,Color(255,17,18,22));line(g,rx,54,rx,H,Color(255,64,65,71));
  text(g,path.empty()?L"Видео":path,RectF(10,59,rx-170,21),13,white,true);
  auto status=str(STATUS);bool ok=status==L"Ведущий"||status==L"В комнате"||status.find(L"Чат")==0;circle(g,rx-143.f,68,3.5f,ok?green:muted);
  text(g,status,RectF(rx-132,59,126,22),12,ok?muted:Color(255,245,185,145),false,2);
  text(g,L"Комната",RectF(rx+14,66,side-90,22),16,white,true);
  text(g,std::to_wstring(members.size())+L" участ.",RectF(W-100,67,86,20),12,muted,false,2);
  // Contextual privacy and invite sit in the conversation, as in the actual reference.
  Pen p(muted,1.6f);p.SetStartCap(LineCapRound);p.SetEndCap(LineCapRound);
  g.DrawArc(&p,rx+17.f,92.f,13.f,13.f,180,180);GraphicsPath lock;roundpath(lock,RectF(rx+15.f,100.f,17,11),2);g.DrawPath(&p,&lock);
  text(g,L"Закрытая комната",RectF(rx+42,91,side-49,22),14,white,true);
  text(g,L"Только по приглашению",RectF(rx+42,110,side-49,21),12,muted);
  line(g,rx+13,165,W-13,165,Color(255,51,53,59));
  if(!membersOpen){
   text(g,L"Сейчас смотрим",RectF(rx+14,175,side-28,19),12,muted);
   text(g,(!ok&&status!=L"Подключаемся…"&&status!=L"Переподключение…")?status:(path.empty()?L"Локальное видео":path),RectF(rx+14,193,side-28,24),14,ok?white:muted,true);
  }else{text(g,L"Участники",RectF(rx+14,180,side-28,25),15,white,true);}
  line(g,rx+13,220,W-13,220,Color(255,51,53,59));
  if(membersOpen){
   int yy=236;for(auto raw:members){size_t p=raw.find(L"] ");auto n=p==std::wstring::npos?raw:trim(raw.substr(p+2));avatar(g,n,rx+28.f,yy+14,13);text(g,n,RectF(rx+48,yy,side-63,21),14,white,true);text(g,raw.find(L"[Host]")==0?L"Ведущий":L"Зритель",RectF(rx+48,yy+20,side-63,18),12,muted);yy+=42;}
  }else if(chat.empty()){
   text(g,L"Нет сообщений",RectF(rx+12,260,side-24,24),14,muted,false,1);
  }else {
   GraphicsState state=g.Save();g.SetClip(RectF(rx+1.f,229.f,side-2.f,std::max(10,H-281)));
   int maxRows=std::max(1,(H-283)/64),from=std::max(0,(int)chat.size()-maxRows-chatScroll),yy=235;
   for(int i=from;i<(int)chat.size()&&yy<H-55;i++){
    auto s=chat[i];size_t j=s.find(L": ");auto name=j==std::wstring::npos?L"Друг":s.substr(0,j);auto msg=j==std::wstring::npos?s:s.substr(j+2);
    avatar(g,name,rx+28.f,yy+16,13);text(g,name,RectF(rx+49,yy,side-65,22),13,white,true);
    text(g,msg,RectF(rx+49,yy+21,side-64,43),14,Color(255,225,226,231),false,0,true);yy+=64;
   }g.Restore(state);
  }
  if(!membersOpen){box(g,rx,H-47,side,47,Color(255,36,38,44));line(g,rx,H-47,W,H-47,Color(255,60,63,70));}
 }
 box(g,0,H-43,rx,43,night);
 text(g,str(TIME),RectF(176,H-31,rx-220,25),13,muted);
}

static void paint(HWND h){
 PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);RECT r;GetClientRect(h,&r);int W=r.right,H=r.bottom;if(W>0&&H>0){
 HDC mem=CreateCompatibleDC(dc);HBITMAP bmp=CreateCompatibleBitmap(dc,W,H);auto old=SelectObject(mem,bmp);
 {Graphics g(mem);setupGraphics(g);background(g,W,H);header(g,W);if(screen==0)drawHome(g,W,H);else if(screen==3)drawRoom(g,W,H);else drawSetup(g,W,H);}
 BitBlt(dc,0,0,W,H,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);
 }EndPaint(h,&ps);
}
static void browse(){
 wchar_t path[4096]={};OPENFILENAMEW o{};o.lStructSize=sizeof(o);o.hwndOwner=wnd;o.lpstrFile=path;o.nMaxFile=4096;o.lpstrFilter=L"Видео (*.mp4;*.m4v;*.wmv)\0*.mp4;*.m4v;*.wmv\0Все файлы\0*.*\0";o.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
 if(GetOpenFileNameW(&o)){SetWindowTextW(ctrl[PATH],path);queue(BROWSE);}
}
static void copyInvite(){
 auto s=str(INVITE);if(s.empty()||s.size()>14000)return;if(!OpenClipboard(wnd))return;
 HGLOBAL h=GlobalAlloc(GMEM_MOVEABLE,(s.size()+1)*sizeof(wchar_t));if(h){auto p=(wchar_t*)GlobalLock(h);if(p){memcpy(p,s.c_str(),(s.size()+1)*sizeof(wchar_t));GlobalUnlock(h);EmptyClipboard();if(!SetClipboardData(CF_UNICODETEXT,h))GlobalFree(h);}else GlobalFree(h);}CloseClipboard();
 MessageBeep(MB_OK);
}
static LRESULT CALLBACK video_proc(HWND h,UINT m,WPARAM a,LPARAM b){if(m==WM_SIZE){fit_media();return 0;}if(m==WM_PAINT){PAINTSTRUCT ps;BeginPaint(h,&ps);fit_media();EndPaint(h,&ps);return 0;}return DefWindowProcW(h,m,a,b);}
static LRESULT CALLBACK slider_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 RECT r;GetClientRect(h,&r);int w=r.right,cy=r.bottom/2;
 switch(m){
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);box(g,0,0,w,r.bottom,night);rounded(g,RectF(6,cy-1,w-12,2),1,Color(255,95,97,105));float x=6+(w-12)*(slider/1000.f);
  if(slider>0)rounded(g,RectF(6,cy-1,x-6,2),1,white);circle(g,x,cy,3.2f,IsWindowEnabled(h)?white:soft);if(GetFocus()==h)ring(g,x,cy,8,lavender,1.5f);EndPaint(h,&ps);return 0;}
 case WM_LBUTTONDOWN:if(IsWindowEnabled(h)){SetFocus(h);SetCapture(h);dragging=true;}else return 0;[[fallthrough]];
 case WM_MOUSEMOVE:if(dragging){int x=(short)LOWORD(b);slider=std::clamp((x-6)*1000/std::max(1,w-12),0,1000);InvalidateRect(h,nullptr,FALSE);}return 0;
 case WM_LBUTTONUP:if(dragging){dragging=false;ReleaseCapture();queue(SEEK);}return 0;
 case WM_CAPTURECHANGED:dragging=false;return 0;
 case WM_KEYDOWN:if(a==VK_LEFT||a==VK_RIGHT){slider=std::clamp(slider+(a==VK_LEFT?-20:20),0,1000);InvalidateRect(h,nullptr,FALSE);queue(SEEK);return 0;}break;
 case WM_GETDLGCODE:return DLGC_WANTARROWS;case WM_SETFOCUS:case WM_KILLFOCUS:case WM_ENABLE:InvalidateRect(h,nullptr,FALSE);break;
 }return DefWindowProcW(h,m,a,b);
}

static void fullscreen(){
 if(screen!=3)return;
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
 case WM_SIZE:layout();return 0;
 case WM_CLOSE:closed=true;return 0;
 case WM_ERASEBKGND:return 1;
 case WM_PAINT:paint(h);return 0;
 case WM_MOUSEWHEEL:if(screen==3){if((short)HIWORD(a)>0)chatScroll=std::min(23,chatScroll+1);else chatScroll=std::max(0,chatScroll-1);refresh();}return 0;
 case WM_COMMAND:{int id=LOWORD(a);if(id==SEARCH&&HIWORD(a)==EN_CHANGE&&screen==0){auto q=trim(str(SEARCH));std::wstring lc=q;std::transform(lc.begin(),lc.end(),lc.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});bool found=lc.empty()||std::wstring(L"ночной берег демонстрационный ролик локальное видео").find(lc)!=std::wstring::npos;ShowWindow(ctrl[HOME_SAMPLE],found?SW_SHOWNA:SW_HIDE);ShowWindow(ctrl[HOME_NEW],lc.empty()?SW_SHOWNA:SW_HIDE);auto current=trim(str(PATH));std::transform(current.begin(),current.end(),current.begin(),[](wchar_t c){return (wchar_t)std::towlower(c);});ShowWindow(ctrl[HOME_RECENT],!current.empty()&&current.find(L"watch-demo.mp4")==std::wstring::npos&&(lc.empty()||current.find(lc)!=std::wstring::npos)?SW_SHOWNA:SW_HIDE);refresh();return 0;}if(HIWORD(a)==BN_CLICKED){
 if(id==BROWSE)browse();else if(id==COPY){copyInvite();SetWindowTextW(ctrl[COPY],L"Приглашение скопировано");SetTimer(wnd,300,1700,nullptr);InvalidateRect(ctrl[COPY],nullptr,FALSE);}
 else if(id==ADVANCED){advanced=!advanced;layout();}else if(id==MEMBER_TOGGLE){membersOpen=!membersOpen;layout();}
 else if(id==MENU)menu();else if(id==FULL)fullscreen();else if(id==WIN_MIN)ShowWindow(wnd,SW_MINIMIZE);else if(id==WIN_MAX)ShowWindow(wnd,IsZoomed(wnd)?SW_RESTORE:SW_MAXIMIZE);else if(id==WIN_CLOSE)closed=true;
 else if(id>=101)queue(id);}return 0;}
 case WM_TIMER:if(a==300){KillTimer(wnd,300);SetWindowTextW(ctrl[COPY],L"Скопировать ссылку");InvalidateRect(ctrl[COPY],nullptr,FALSE);return 0;}break;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{auto dc=(HDC)a;SetTextColor(dc,RGB(244,244,248));if((HWND)b==ctrl[SEARCH]){SetBkColor(dc,RGB(95,82,109));return (LRESULT)searchBrush;}SetBkColor(dc,editColor);return (LRESULT)fieldBrush;}
 case WM_DRAWITEM:{
 auto d=(DRAWITEMSTRUCT*)b;if(d->CtlType!=ODT_BUTTON)return FALSE;Graphics g(d->hDC);setupGraphics(g);int id=d->CtlID,w=d->rcItem.right,h2=d->rcItem.bottom;RECT pr,cr;GetClientRect(wnd,&pr);GetWindowRect(d->hwndItem,&cr);POINT p{cr.left,cr.top};ScreenToClient(wnd,&p);GraphicsState gs=g.Save();g.TranslateTransform(-p.x,-p.y);background(g,pr.right,pr.bottom);header(g,pr.right);if(screen==0)drawHome(g,pr.right,pr.bottom);else if(screen==3)drawRoom(g,pr.right,pr.bottom);else drawSetup(g,pr.right,pr.bottom);g.Restore(gs);
 bool disabled=(d->itemState&ODS_DISABLED)!=0,down=(d->itemState&ODS_SELECTED)!=0,hot=hovered==id,focus=(d->itemState&ODS_FOCUS)!=0;
 Color c=disabled?Color(255,108,110,118):white;
 // Buttons render over their actual parent pixels; there are no large tinted boxes.
 if(id==WIN_MIN||id==WIN_MAX||id==WIN_CLOSE){
  if(hot)box(g,0,0,w,h2,id==WIN_CLOSE?Color(255,159,42,51):Color(144,78,77,94));
  float x=w/2.f,y=h2/2.f;if(id==WIN_MIN)line(g,x-4,y+2,x+4,y+2,c);
  else if(id==WIN_MAX){Pen p(c,1);g.DrawRectangle(&p,x-4,y-4,8.f,8.f);}
  else{line(g,x-4,y-4,x+4,y+4,c);line(g,x+4,y-4,x-4,y+4,c);}return TRUE;
 }
 if(screen==0&&(id==HOME_SAMPLE||id==HOME_NEW||id==HOME_RECENT)){
  rounded(g,RectF(0,0,w,h2),h2/2.f,hot?Color(205,26,22,33):Color(172,16,14,22));
  int thumb=std::min(145,w/3);GraphicsState state=g.Save();GraphicsPath path;roundpath(path,RectF(0,0,w,h2),h2/2.f);g.SetClip(&path);
  if(id==HOME_SAMPLE&&sampleArt&&sampleArt->GetLastStatus()==Ok)g.DrawImage(sampleArt,RectF(0,0,thumb,h2));
  else{box(g,0,0,thumb,h2,id==HOME_NEW?Color(255,57,45,76):Color(255,39,48,61));icon(g,id==HOME_NEW?CREATE:BROWSE,thumb/2.f,h2/2.f,31,white);}
  g.Restore(state);std::wstring title=id==HOME_SAMPLE?L"Ночной берег":id==HOME_NEW?L"Новая комната":str(PATH);auto cut=title.find_last_of(L"\\/");if(cut!=std::wstring::npos)title=title.substr(cut+1);auto query=title.find(L"?");if(query!=std::wstring::npos)title.resize(query);
  text(g,title,RectF(thumb+13,11,w-thumb-30,28),15,white,true);text(g,id==HOME_SAMPLE?L"Локальное видео · 0:12":id==HOME_NEW?L"Выбрать файл и начать":L"Недавно открыто",RectF(thumb+13,39,w-thumb-30,25),13,muted);
  if(focus)outline(g,RectF(1,1,w-2,h2-2),h2/2.f,white,1.5f);return TRUE;
 }
 if(screen==0&&(id==LOCAL||id==HOME_JOIN||id==DIRECT_URL)){
  if(hot||focus)rounded(g,RectF(2,2,w-4,h2-4),9,Color(65,236,222,251));icon(g,id,w/2.f,24,28,white);
  text(g,id==LOCAL?L"Видео":id==DIRECT_URL?L"Веб-видео":L"По приглашению",RectF(1,38,w-2,42),15,white,true,1,true);return TRUE;
 }
 if(id==MENU||id==LEAVE||id==CANCEL||id==MEMBER_TOGGLE||id==FULL||id==MUTE||id==PLAY||id==BACK||id==FWD||id==SEND){
  if(id==PLAY||id==SEND){circle(g,w/2.f,h2/2.f,std::min(w,h2)/2.f-2,disabled?Color(255,53,55,62):hot?Color(255,208,210,220):white);c=disabled?muted:ink;}
  else if(hot||focus)rounded(g,RectF(1,1,w-2,h2-2),5,Color(70,220,223,240));
  if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,16,c);text(g,L"10",RectF(22,h2/2.f-8,19,20),11,c);}
  else if(id==MEMBER_TOGGLE){icon(g,id,17,h2/2.f,21,c);auto count=split(str(MEMBERS),L"\r\n").size();text(g,std::to_wstring(count),RectF(30,7,18,23),12,c,true);}
  else icon(g,id,w/2.f,h2/2.f,22,c);
  if(focus)outline(g,RectF(1,1,w-2,h2-2),5,lavender,1.5f);return TRUE;
 }
 auto label=str(id);if(id==MODE_PC||id==MODE_LAN){bool pc=str(ADDRESS).rfind(L"127.",0)==0||str(ADDRESS).rfind(L"[::1]",0)==0;bool selected=(id==MODE_PC)==pc;rounded(g,RectF(0,0,w,h2),7,selected?white:hot?Color(255,55,58,68):Color(255,36,39,47));text(g,label,RectF(4,h2/2.f-9,w-8,24),14,selected?ink:white,selected,1);return TRUE;}if(id==COPY){if(hot||focus)rounded(g,RectF(0,0,w,h2),5,Color(255,40,42,49));icon(g,id,10,h2/2.f,23,white);text(g,label,RectF(30,7,w-33,24),13,white);return TRUE;}
 bool primary=id==CREATE||id==JOIN;Color fill=disabled?Color(255,44,45,51):primary?white:hot?Color(255,57,60,71):Color(255,38,41,48);rounded(g,RectF(.5f,.5f,w-1,h2-1),primary?h2/2.f:7,fill);if(primary)c=ink;
 if(focus)outline(g,RectF(1,1,w-2,h2-2),7,lavender,1.7f);
 if(id==ADVANCED){icon(g,id,15,h2/2.f,18,muted);text(g,label,RectF(31,h2/2.f-9,w-42,24),14,muted);}
 else text(g,label,RectF(5,h2/2.f-11,w-10,26),15,c,primary,1);return TRUE;
 }

 }return DefWindowProcW(h,m,a,b);
}
extern "C" long gui_open(int hidden){
 instance=GetModuleHandleW(nullptr);HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);if(FAILED(hr))return hr;com=true;GdiplusStartupInput gs;if(GdiplusStartup(&gdiToken,&gs,nullptr)!=Ok)return E_FAIL;
 INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_BAR_CLASSES|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
 wchar_t modPath[4096];DWORD n=GetModuleFileNameW(nullptr,modPath,4096);if(n>0&&n<4096){std::wstring p(modPath,n);auto a=p.find_last_of(L"\\/");if(a!=std::wstring::npos){p=p.substr(0,a+1)+L"watch-demo.png";sampleArt=Image::FromFile(p.c_str());}}
 font=CreateFontW(-17,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 fieldBrush=CreateSolidBrush(editColor);blackBrush=CreateSolidBrush(RGB(0,0,0));searchBrush=CreateSolidBrush(RGB(95,82,109));
 WNDCLASSW c{};c.lpfnWndProc=wnd_proc;c.hInstance=instance;c.lpszClassName=L"RaveRustMainV3";c.hCursor=LoadCursor(nullptr,IDC_ARROW);if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=video_proc;c.lpszClassName=L"RaveRustVideoV3";c.hbrBackground=blackBrush;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=slider_proc;c.lpszClassName=L"RaveRustSliderV3";c.hbrBackground=nullptr;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 wnd=CreateWindowExW(0,L"RaveRustMainV3",L"Rave-Rust",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1120,650,nullptr,nullptr,instance,nullptr);if(!wnd)return HRESULT_FROM_WIN32(GetLastError());
 BOOL yes=TRUE;DwmSetWindowAttribute(wnd,20,&yes,sizeof(yes));COLORREF title=RGB(20,24,35);DwmSetWindowAttribute(wnd,35,&title,sizeof(title));
 edit(NAME,ES_AUTOHSCROLL,24);SetWindowTextW(ctrl[NAME],L"Гость");edit(ADDRESS,ES_AUTOHSCROLL,80);SetWindowTextW(ctrl[ADDRESS],L"127.0.0.1:39652");
 edit(PATH,ES_AUTOHSCROLL,3500,L"Выбрать видео");edit(INVITE,ES_AUTOHSCROLL,14000,L"Вставить приглашение");edit(MESSAGE,ES_AUTOHSCROLL,180,L"Сообщение…");edit(SEARCH,ES_AUTOHSCROLL,100,L"Поиск локального видео…");
 // hidden backing controls are kept for the Rust API and tests.
 edit(STATUS,ES_AUTOHSCROLL,2000);edit(MEMBERS,ES_MULTILINE,3000);edit(CHAT,ES_MULTILINE,12000);edit(TIME,ES_AUTOHSCROLL,100);
 btn(BROWSE,L"Выбрать");btn(CREATE,L"Создать комнату");btn(JOIN,L"Войти в Rave-Rust");btn(OPEN_OFFICIAL,L"Открыть в оригинальном Rave");btn(LEAVE,L"Выйти");btn(COPY,L"Скопировать ссылку");
 btn(PLAY,L"Играть");btn(BACK,L"");btn(FWD,L"");btn(SEND,L"");
 btn(HOME_NEW,L"Создать");btn(HOME_JOIN,L"Войти");btn(HOME_SAMPLE,L"Демонстрационное видео   ·   12 сек.");btn(LOCAL,L"Локальное видео");btn(ADVANCED,L"Настройки сети");btn(CANCEL,L"Назад");btn(MEMBER_TOGGLE,L"Участники");btn(MUTE,L"Выключить звук");btn(FULL,L"На весь экран");btn(MENU,L"Меню");btn(WIN_MIN,L"Свернуть");btn(WIN_MAX,L"Развернуть");btn(WIN_CLOSE,L"Закрыть");btn(HOME_RECENT,L"Недавнее видео");btn(MODE_PC,L"Этот ПК");btn(MODE_LAN,L"Локальная сеть");btn(DIRECT_URL,L"Веб-видео");
 video=CreateWindowExW(0,L"RaveRustVideoV3",L"",WS_CHILD,0,0,1,1,wnd,nullptr,instance,nullptr);
 child(L"RaveRustSliderV3",L"Позиция видео",SEEK,WS_TABSTOP);
 for(int id:{LEAVE,PLAY,BACK,FWD,SEEK,SEND})EnableWindow(ctrl[id],FALSE);
 SetWindowPos(wnd,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER);layout();if(!hidden){ShowWindow(wnd,SW_SHOWNORMAL);UpdateWindow(wnd);}return S_OK;
}
extern "C" HWND gui_surface(){return video;} extern "C" int gui_is_full(){return fullScreen?1:0;} extern "C" int gui_shown(int id){return id>=0&&id<150&&ctrl[id]&&(GetWindowLongPtrW(ctrl[id],GWL_STYLE)&WS_VISIBLE)?1:0;} extern "C" void gui_browse(){browse();}
extern "C" void gui_screen(int page){if(fullScreen&&page!=3)fullscreen();screen=std::clamp(page,0,3);if(screen==0)advanced=false,membersOpen=false;chatScroll=0;membersOpen=false;SetWindowTextW(ctrl[MEMBER_TOGGLE],L"Все");layout();}
extern "C" int gui_pump(){MSG m;while(PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){if(m.message==WM_QUIT)closed=true;if(m.message==WM_KEYDOWN&&m.wParam==VK_F11){fullscreen();continue;}if(fullScreen&&m.message==WM_KEYDOWN&&m.wParam==VK_ESCAPE){fullscreen();continue;}if(wnd&&IsDialogMessageW(wnd,&m))continue;TranslateMessage(&m);DispatchMessageW(&m);}if(closed)return -1;if(events.empty())return 0;int x=events.front();events.pop_front();return x;}
extern "C" void gui_wait(unsigned ms){MsgWaitForMultipleObjectsEx(0,nullptr,ms,QS_ALLINPUT,MWMO_INPUTAVAILABLE);}
extern "C" int gui_read(int id,wchar_t* textOut,int count){if(id<0||id>=150||!ctrl[id])return 0;return GetWindowTextW(ctrl[id],textOut,count);}
extern "C" void gui_write(int id,const wchar_t* t){if(id<0||id>=150||!ctrl[id]||str(id)==t)return;SetWindowTextW(ctrl[id],t);if(id==ADDRESS){InvalidateRect(ctrl[MODE_PC],nullptr,FALSE);InvalidateRect(ctrl[MODE_LAN],nullptr,FALSE);}if(id==STATUS||id==TIME||id==PATH||id==MEMBERS||id==CHAT||id==NAME){if(id==CHAT)chatScroll=0;refresh();}}
extern "C" void gui_enable(int id,int yes){if(id>=0&&id<150&&ctrl[id]&&IsWindowEnabled(ctrl[id])!=!!yes)EnableWindow(ctrl[id],yes);}
extern "C" void gui_progress(int v){if(!dragging&&slider!=v){slider=v;if(ctrl[SEEK])InvalidateRect(ctrl[SEEK],nullptr,FALSE);}}
extern "C" int gui_seek(){return slider;}
extern "C" void gui_click(int id){if(id>=0&&id<150&&ctrl[id])SendMessageW(ctrl[id],BM_CLICK,0,0);}
extern "C" void gui_close(){if(wnd)DestroyWindow(wnd);if(font)DeleteObject(font);if(searchBrush)DeleteObject(searchBrush);if(fieldBrush)DeleteObject(fieldBrush);if(blackBrush)DeleteObject(blackBrush);if(sampleArt)delete sampleArt;if(gdiToken)GdiplusShutdown(gdiToken);if(com)CoUninitialize();wnd=nullptr;video=nullptr;}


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
