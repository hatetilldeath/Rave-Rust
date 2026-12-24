// Rave-Rust desktop. The code draws its own UI; media.cpp owns the native video engine.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <objbase.h>
#include <commctrl.h>
#include <commdlg.h>
#include <dwmapi.h>
#include <gdiplus.h>
#include <deque>
#include <vector>
#include <string>
#include <algorithm>
#include <cmath>
using namespace Gdiplus;
extern "C" void fit_media();
static HWND wnd=nullptr,video=nullptr;static HINSTANCE instance=nullptr;static HFONT font=nullptr;
static HBRUSH fieldBrush=nullptr,blackBrush=nullptr;static bool closed=false,com=false,advanced=false,membersOpen=false;
static ULONG_PTR gdiToken=0;static Image* sampleArt=nullptr;
static std::deque<int> events;
enum ID{PATH=10,NAME=11,ADDRESS=12,INVITE=13,MESSAGE=14,STATUS=15,MEMBERS=16,CHAT=17,TIME=18,
 BROWSE=101,CREATE=102,JOIN=103,LEAVE=104,COPY=105,PLAY=106,BACK=107,FWD=108,SEND=109,SEEK=110,
 HOME_NEW=120,HOME_JOIN=121,HOME_SAMPLE=122,LOCAL=123,ADVANCED=124,CANCEL=125,MEMBER_TOGGLE=126};
static HWND ctrl[150]={};
static int screen=0,hovered=0,slider=0,chatScroll=0;static bool dragging=false;
static RECT roomChat{};
static const COLORREF editColor=RGB(27,31,45);
static Color white(255,245,246,251),muted(255,166,179,207),soft(255,118,133,166),ink(255,22,27,41),
 lavender(255,185,186,255),panel(255,27,32,48),border(255,54,63,89),night(255,12,15,24),green(255,119,210,177);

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
 else if(id==HOME_JOIN||id==JOIN||id==COPY){g.DrawArc(&p,x-a*.8f,y-a*.2f,k*2,k*1.7f,45,280);g.DrawArc(&p,x-a*.1f,y-a*.8f,k*2,k*1.7f,220,280);line(g,x-k*.2f,y+k*.3f,x+k*.5f,y-k*.3f,c);}
 else if(id==BACK||id==FWD){
  float sign=id==BACK?-1.f:1.f;g.DrawArc(&p,x-a*.65f,y-a*.65f,a*1.3f,a*1.3f,id==BACK?250.f:-25.f,285.f);
  line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.66f,y-a*.58f,c);line(g,x+sign*a*.66f,y-a*.20f,x+sign*a*.22f,y-a*.17f,c);
 }
 else if(id==PLAY){bool pause=str(PLAY).find(L"Пауза")!=std::wstring::npos||str(PLAY).find(L"Pause")!=std::wstring::npos;if(pause){box(g,x-4,y-7,3,14,c);box(g,x+2,y-7,3,14,c);}else tri(g,x,y,s*.63f,c);}
 else if(id==BROWSE||id==LOCAL||id==HOME_SAMPLE){GraphicsPath r;roundpath(r,RectF(x-a*.85f,y-a*.62f,s*.84f,s*.62f),3);g.DrawPath(&p,&r);tri(g,x,y,s*.38f,c);}
 else if(id==LEAVE||id==CANCEL){line(g,x+a*.42f,y,x-a*.48f,y,c,2);line(g,x-a*.48f,y,x-a*.08f,y-a*.44f,c,2);line(g,x-a*.48f,y,x-a*.08f,y+a*.44f,c,2);}
 else if(id==SEND){PointF pts[4]={{x-a*.7f,y-a*.6f},{x+a*.72f,y},{x-a*.7f,y+a*.6f},{x-a*.32f,y}};g.DrawPolygon(&p,pts,4);line(g,x-a*.32f,y,x+a*.5f,y,c);}
 else if(id==ADVANCED){line(g,x-a*.45f,y-a*.2f,x,y+a*.22f,c);line(g,x,y+a*.22f,x+a*.45f,y-a*.2f,c);}
}
static void setupGraphics(Graphics& g){g.SetSmoothingMode(SmoothingModeAntiAlias);g.SetPixelOffsetMode(PixelOffsetModeHighQuality);g.SetTextRenderingHint(TextRenderingHintClearTypeGridFit);}
static LRESULT CALLBACK button_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 int id=GetDlgCtrlID(h);if(m==WM_MOUSEMOVE&&hovered!=id){hovered=id;TRACKMOUSEEVENT t{sizeof(t),TME_LEAVE,h,0};TrackMouseEvent(&t);InvalidateRect(h,nullptr,FALSE);}
 if(m==WM_MOUSELEAVE&&hovered==id){hovered=0;InvalidateRect(h,nullptr,FALSE);}return DefSubclassProc(h,m,a,b);
}
static LRESULT CALLBACK edit_sub(HWND h,UINT m,WPARAM a,LPARAM b,UINT_PTR,DWORD_PTR){
 if(m==WM_PAINT){LRESULT v=DefSubclassProc(h,m,a,b);int id=GetDlgCtrlID(h);if(GetWindowTextLengthW(h)==0&&GetFocus()!=h){const wchar_t* cue=id==MESSAGE?L"Сообщение…":id==PATH?L"Выбрать видео":id==INVITE?L"Вставить приглашение":nullptr;if(cue){HDC dc=GetDC(h);RECT r;GetClientRect(h,&r);r.left+=12;SetTextColor(dc,RGB(149,164,194));SetBkMode(dc,TRANSPARENT);SelectObject(dc,font);DrawTextW(dc,cue,-1,&r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS);ReleaseDC(h,dc);}}return v;}if(m==WM_SETFOCUS||m==WM_KILLFOCUS){InvalidateRect(h,nullptr,TRUE);}return DefSubclassProc(h,m,a,b);}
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
 for(int i:{PATH,NAME,ADDRESS,INVITE,MESSAGE,BROWSE,CREATE,JOIN,LEAVE,COPY,PLAY,BACK,FWD,SEND,SEEK,HOME_NEW,HOME_JOIN,HOME_SAMPLE,LOCAL,ADVANCED,CANCEL,MEMBER_TOGGLE})if(ctrl[i])ShowWindow(ctrl[i],SW_HIDE);
 if(video)ShowWindow(video,SW_HIDE);
}
static void layout(){
 if(!wnd||!ctrl[PATH])return;RECT r;GetClientRect(wnd,&r);int W=r.right,H=r.bottom,margin=28;
 hideAll();
 if(screen==0){
  int lx=margin,side=265,rx=W-margin-side,mainW=rx-lx-23;
  place(HOME_NEW,lx+26,219,164,40);place(HOME_JOIN,lx+201,219,151,40);
  place(HOME_SAMPLE,lx+18,395,mainW-36,74);
  place(LOCAL,rx+14,180,side-28,43);place(120+1,0,0,1,1,false); // Home Join is visible in main card.
  place(HOME_JOIN,lx+201,219,151,40);
 } else if(screen==1||screen==2){
  int formW=std::min(680,W-80),x=(W-formW)/2, y=148;
  place(CANCEL,x,y-44,108,32);
  place(NAME,x+28,y+93,formW-56,31);
  place(PATH,x+28,y+164,formW-56-118,31);place(BROWSE,x+formW-136,y+155,108,46);
  if(screen==2){place(INVITE,x+28,y+235,formW-56,31);}
  else{place(ADVANCED,x+28,y+219,230,38);if(advanced)place(ADDRESS,x+28,y+294,formW-56,31);}
  int by=y+((screen==1&&advanced)?355:300);
  place(screen==1?CREATE:JOIN,x+28,by,formW-56,44);
 } else {
  int side=std::clamp(W*30/100,290,360),rx=W-side, m=18, left=rx;
  place(LEAVE,16,13,116,36);place(COPY,rx+side-141,13,125,36);
  int vh=std::max(140,H-215),vw=left-2*m;MoveWindow(video,m,82,vw,vh,FALSE);ShowWindow(video,SW_SHOWNA);
  place(SEEK,m,H-91,vw,23);place(BACK,m,H-58,48,36);place(PLAY,m+55,H-58,90,36);place(FWD,m+152,H-58,48,36);
  place(MEMBER_TOGGLE,W-82,74,64,30);place(MESSAGE,rx+18,H-46,side-91,27,!membersOpen);place(SEND,W-59,H-53,42,40,!membersOpen);
  roomChat={rx+1,201,W,H-68};fit_media();
 }
 refresh();
}
static void background(Graphics& g,int W,int H){
 if(screen==3){box(g,0,0,(float)W,(float)H,night);return;}
 LinearGradientBrush b(PointF(0,0),PointF((float)W,(float)H),Color(255,44,40,79),Color(255,17,24,39));
 g.FillRectangle(&b,0,0,W,H);
 LinearGradientBrush h(PointF(0,0),PointF((float)W,0),Color(35,112,72,169),Color(10,51,109,155));g.FillRectangle(&h,0,0,W,H);
}
static void mark(Graphics& g,float x,float y){
 circle(g,x-10,y,12,Color(255,89,103,171));circle(g,x+10,y,12,Color(255,167,169,234));tri(g,x+5,y,10,white);
}
static void header(Graphics& g,int W){
 box(g,0,0,(float)W,66,screen==3?Color(255,20,24,35):Color(90,11,15,31));
 line(g,0,66,(float)W,66,Color(255,50,54,79));
 mark(g,W/2.f-77,33);text(g,L"Rave-Rust",RectF(W/2.f-58,18,180,39),23,white,true);
 if(screen!=3){
  text(g,L"Совместный просмотр",RectF(24,24,235,25),14,muted);
  auto n=str(NAME);std::wstring initial=n.empty()?L"Я":n.substr(0,1);circle(g,(float)W-41,33,17,Color(255,97,102,169));text(g,initial,RectF(W-56.f,22,30,25),16,white,true,1);
 }
}
static void sourceIcon(Graphics& g,float x,float y,int id){
 rounded(g,RectF(x,y,48,48),14,Color(255,55,61,94));icon(g,id,x+24,y+24,25,white);
}
static void drawHome(Graphics& g,int W,int H){
 const int x=28,side=265,rx=W-28-side,mainW=rx-x-23;
 text(g,L"Смотреть вместе",RectF(x,92,mainW,39),29,white,true);
 text(g,L"Создай комнату для фильма или присоединяйся к друзьям.",RectF(x,132,mainW,24),15,muted);
 rounded(g,RectF(x,174,mainW,119),17,Color(255,46,47,76));outline(g,RectF(x,174,mainW,119),17,Color(255,84,82,124));
 circle(g,x+mainW-90,229,35,Color(255,70,72,120));circle(g,x+mainW-44,229,23,Color(255,111,119,186));tri(g,x+mainW-90,229,25,white);
 text(g,L"Твоя следующая вечеринка",RectF(x+26,189,mainW-190,29),19,white,true);
 text(g,L"Закрытые комнаты",RectF(x,326,mainW,29),21,white,true);
 text(g,L"Выбирайте один и тот же видеоролик.",RectF(x,356,mainW,21),14,muted);
 rounded(g,RectF(x,390,mainW,116),17,Color(255,27,33,53));outline(g,RectF(x,390,mainW,116),17,Color(255,64,68,100));
 // Sample is not a fake party; native action inside a clear, honest list row.
 text(g,L"Никаких публичных комнат: просмотр только по приглашению.",RectF(x+18,477,mainW-36,24),13,muted);
 text(g,L"Источники",RectF(rx,92,side,33),21,white,true);
 rounded(g,RectF(rx,139,side,225),17,Color(255,30,35,56));outline(g,RectF(rx,139,side,225),17,Color(255,62,68,101));
 text(g,L"Доступно сейчас",RectF(rx+16,151,side-32,22),14,muted);
 line(g,rx+16,234,rx+side-16,234,Color(255,63,68,99));
 sourceIcon(g,rx+16,248,BROWSE);text(g,L"YouTube / веб",RectF(rx+76,250,side-92,24),17,muted,true);
 text(g,L"Позже",RectF(rx+76,275,side-92,20),13,soft);
 text(g,L"Пока используйте локальное видео.",RectF(rx+16,315,side-32,39),13,muted,false,0,true);
 text(g,L"Приватно  ·  Без загрузки видео",RectF(x,H-37,mainW,24),14,soft);
}
static void drawSetup(Graphics& g,int W,int H){
 int fw=std::min(680,W-80),x=(W-fw)/2,y=148,bottom=y+((screen==1&&advanced)?416:362);
 text(g,screen==1?L"Новая комната":L"Присоединиться",RectF(x+138,y-48,fw-138,40),27,white,true);
 rounded(g,RectF(x,y+4,fw,bottom-y-4),20,Color(255,27,32,49));outline(g,RectF(x,y+4,fw,bottom-y-4),20,border);
 text(g,screen==1?L"Приглашение появится после создания.":L"Вставь приглашение друга и выбери то же видео.",RectF(x+28,y+22,fw-56,26),15,muted);
 text(g,L"Имя",RectF(x+28,y+62,fw-56,22),15,white,true);
 rounded(g,RectF(x+28,y+86,fw-56,44),9,panel);outline(g,RectF(x+28,y+86,fw-56,44),9,border);
 text(g,L"Видео на компьютере",RectF(x+28,y+134,fw-56,21),15,white,true);
 rounded(g,RectF(x+28,y+157,fw-56-118,44),9,panel);outline(g,RectF(x+28,y+157,fw-56-118,44),9,border);
 if(screen==2){
  text(g,L"Приглашение в комнату",RectF(x+28,y+205,fw-56,23),15,white,true);
  rounded(g,RectF(x+28,y+228,fw-56,44),9,panel);outline(g,RectF(x+28,y+228,fw-56,44),9,border);
 } else if(advanced){
  text(g,L"Адрес комнаты для локальной сети",RectF(x+28,y+264,fw-56,24),15,white,true);
  rounded(g,RectF(x+28,y+287,fw-56,44),9,panel);outline(g,RectF(x+28,y+287,fw-56,44),9,border);
 }
 auto status=str(STATUS);if(!status.empty())text(g,status,RectF(x+28,bottom+9,fw-56,54),14,muted,false,0,true);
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
 int side=std::clamp(W*30/100,290,360),rx=W-side,left=rx,m=18;box(g,rx,67,side,H-67,Color(255,24,29,43));
 line(g,rx,67,rx,H,Color(255,52,62,85));
 auto members=split(str(MEMBERS),L"\r\n");auto chat=split(str(CHAT),L"\r\n\r\n");
 text(g,L"В комнате",RectF(rx+18,83,side-82,26),17,white,true);
 auto count=std::to_wstring(members.size());text(g,count,RectF(W-115.f,82,27,24),14,muted,false,2);
 if(members.empty())text(g,L"Подключение…",RectF(rx+18,121,side-36,26),14,muted);
 int maxAv=std::min(5,(int)members.size());for(int i=0;i<maxAv;i++){
  auto raw=members[i];size_t p=raw.find(L"] ");std::wstring n=p==std::wstring::npos?raw:trim(raw.substr(p+2));
  float cx=rx+33.f+i*34;avatar(g,n,cx,136,17);if(i==0&&raw.find(L"[Host]")==0)circle(g,cx+12,148,5,green);
 }
 if(maxAv>0){auto raw=members[0];size_t p=raw.find(L"] ");std::wstring n=p==std::wstring::npos?raw:trim(raw.substr(p+2));text(g,n+(members.size()>1?L" и ещё "+std::to_wstring(members.size()-1):L""),RectF(rx+18,161,side-36,25),14,muted);}
 line(g,rx+18,191,W-18,191,Color(255,53,62,85));text(g,membersOpen?L"Участники":L"Чат",RectF(rx+18,204,side-36,25),17,white,true);
 if(membersOpen){int yy=246;for(auto raw:members){size_t p=raw.find(L"] ");auto n=p==std::wstring::npos?raw:trim(raw.substr(p+2));avatar(g,n,rx+36.f,yy+15,16);text(g,n,RectF(rx+61,yy,side-78,24),15,white,true);text(g,raw.find(L"[Host]")==0?L"Ведущий":L"Зритель",RectF(rx+61,yy+21,side-78,20),12,muted);yy+=47;}} else if(chat.empty()){
  ring(g,rx+side/2.f,(H+230)/2.f-18,22,soft);line(g,rx+side/2.f-6,(H+230)/2.f-10,rx+side/2.f-11,(H+230)/2.f+1,soft);
  text(g,L"Начните разговор",RectF(rx+18,(H+230)/2.f+13,side-36,27),17,white,true,1);
  text(g,L"Сообщения увидят все в комнате.",RectF(rx+16,(H+230)/2.f+44,side-32,46),14,muted,false,1,true);
 }else{
  GraphicsState state=g.Save();g.SetClip(RectF(rx+1.f,235.f,side-2.f,std::max(10,H-305)));
  int maxRows=std::max(1,(H-315)/76);int from=std::max(0,(int)chat.size()-maxRows-chatScroll);
  int yy=241;for(int i=from;i<(int)chat.size()&&yy<H-80;i++){
   auto s=chat[i];size_t p=s.find(L": ");auto n=p==std::wstring::npos?L"Друг":s.substr(0,p);
   auto msg=p==std::wstring::npos?s:s.substr(p+2);
   avatar(g,n,rx+34.f,yy+14,15);text(g,n,RectF(rx+58,yy,side-76,22),14,lavender,true);
   text(g,msg,RectF(rx+58,yy+23,side-76,50),15,white,false,0,true);yy+=76;
  }g.Restore(state);
 }
 if(!membersOpen){rounded(g,RectF(rx+14,H-55,side-72,44),14,Color(255,32,38,56));outline(g,RectF(rx+14,H-55,side-72,44),14,border);}
 std::wstring path=str(PATH);auto n=path.find_last_of(L"\\/");if(n!=std::wstring::npos)path=path.substr(n+1);
 text(g,path.empty()?L"Локальное видео":path,RectF(m,H-119,left-2*m-180,26),16,white,true);
 auto status=str(STATUS);text(g,status,RectF(left-230,H-119,210,26),13,green,false,2);
 text(g,str(TIME),RectF(m+217,H-50,left-m-235,25),14,muted);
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
 case WM_PAINT:{PAINTSTRUCT ps;HDC dc=BeginPaint(h,&ps);Graphics g(dc);setupGraphics(g);box(g,0,0,w,r.bottom,night);rounded(g,RectF(6,cy-2,w-12,4),2,Color(255,61,69,94));float x=6+(w-12)*(slider/1000.f);
  if(slider>0)rounded(g,RectF(6,cy-2,x-6,4),2,lavender);circle(g,x,cy,5,IsWindowEnabled(h)?white:soft);if(GetFocus()==h)ring(g,x,cy,8,lavender,1.5f);EndPaint(h,&ps);return 0;}
 case WM_LBUTTONDOWN:if(IsWindowEnabled(h)){SetFocus(h);SetCapture(h);dragging=true;}else return 0;[[fallthrough]];
 case WM_MOUSEMOVE:if(dragging){int x=(short)LOWORD(b);slider=std::clamp((x-6)*1000/std::max(1,w-12),0,1000);InvalidateRect(h,nullptr,FALSE);}return 0;
 case WM_LBUTTONUP:if(dragging){dragging=false;ReleaseCapture();queue(SEEK);}return 0;
 case WM_CAPTURECHANGED:dragging=false;return 0;
 case WM_KEYDOWN:if(a==VK_LEFT||a==VK_RIGHT){slider=std::clamp(slider+(a==VK_LEFT?-20:20),0,1000);InvalidateRect(h,nullptr,FALSE);queue(SEEK);return 0;}break;
 case WM_GETDLGCODE:return DLGC_WANTARROWS;case WM_SETFOCUS:case WM_KILLFOCUS:case WM_ENABLE:InvalidateRect(h,nullptr,FALSE);break;
 }return DefWindowProcW(h,m,a,b);
}
static LRESULT CALLBACK wnd_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 switch(m){
 case WM_GETMINMAXINFO:{auto p=(MINMAXINFO*)b;p->ptMinTrackSize.x=900;p->ptMinTrackSize.y=690;return 0;}
 case WM_SIZE:layout();return 0;
 case WM_CLOSE:closed=true;return 0;
 case WM_ERASEBKGND:return 1;
 case WM_PAINT:paint(h);return 0;
 case WM_MOUSEWHEEL:if(screen==3){if((short)HIWORD(a)>0)chatScroll=std::min(23,chatScroll+1);else chatScroll=std::max(0,chatScroll-1);refresh();}return 0;
 case WM_COMMAND:if(HIWORD(a)==BN_CLICKED){int id=LOWORD(a);if(id==BROWSE)browse();else if(id==COPY)copyInvite();else if(id==ADVANCED){advanced=!advanced;layout();}else if(id==MEMBER_TOGGLE){membersOpen=!membersOpen;SetWindowTextW(ctrl[MEMBER_TOGGLE],membersOpen?L"Чат":L"Все");layout();}else if(id>=101)queue(id);}return 0;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{auto dc=(HDC)a;SetTextColor(dc,RGB(240,243,252));SetBkColor(dc,editColor);return (LRESULT)fieldBrush;}
 case WM_DRAWITEM:{
  auto d=(DRAWITEMSTRUCT*)b;if(d->CtlType!=ODT_BUTTON)return FALSE;Graphics g(d->hDC);setupGraphics(g);int id=d->CtlID;int w=d->rcItem.right,h2=d->rcItem.bottom;
  bool disabled=(d->itemState&ODS_DISABLED)!=0,down=(d->itemState&ODS_SELECTED)!=0,hot=hovered==id;
  bool primary=(id==CREATE||id==JOIN||id==HOME_NEW||id==PLAY||id==SEND);
  // fill the corners to match the underlying area before drawing rounded body
  Color under=screen==0?Color(255,46,47,76):screen==3?(id==SEND?Color(255,24,29,43):night):Color(255,27,32,49);
  if(screen==0&&(id==HOME_SAMPLE||id==LOCAL))under=id==LOCAL?Color(255,30,35,56):Color(255,27,33,53);
  if(screen==3&&(id==LEAVE||id==COPY))under=Color(255,20,24,35);
  if(screen!=3&&id==CANCEL)under=Color(255,42,39,72);
  box(g,0,0,(float)w,(float)h2,under);
  Color fill=disabled?Color(255,49,54,72):primary?(down?Color(255,200,202,235):hot?Color(255,228,230,255):Color(255,242,243,253)):(down?Color(255,75,81,118):hot?Color(255,63,73,112):Color(255,49,56,85));
  Color fc=disabled?soft:primary?ink:white;
  if(id==HOME_SAMPLE||id==LOCAL){fill=hot?Color(255,55,66,101):Color(255,40,48,76);}
  rounded(g,RectF(0.5f,0.5f,w-1.f,h2-1.f),id==SEND?20.f:11.f,fill);
  if(!primary&&!disabled)outline(g,RectF(.5f,.5f,w-1.f,h2-1.f),11,Color(255,71,83,121));
  if(d->itemState&ODS_FOCUS)outline(g,RectF(2,2,w-4,h2-4),9,lavender,1.5f);
  auto t=str(id);
  if(id==SEND){icon(g,id,w/2.f,h2/2.f,24,fc);}
  else if(id==HOME_SAMPLE){if(sampleArt&&sampleArt->GetLastStatus()==Ok){g.DrawImage(sampleArt,RectF(9,9,100,56));}else{icon(g,id,58,h2/2.f,34,fc);}text(g,L"Демонстрационный ролик",RectF(122,13,w-170,27),17,white,true);text(g,L"Ночной берег  ·  0:12  ·  Локальное видео",RectF(122,40,w-170,22),13,muted);tri(g,w-25.f,h2/2.f,14,white);}else if(id==MEMBER_TOGGLE){text(g,t,RectF(0,h2/2.f-10,w,25),14,fc,false,1);}else if(id==BACK||id==FWD){icon(g,id,13,h2/2.f,17,fc);text(g,L"10",RectF(23,h2/2.f-10,22,24),14,fc,true);}
  else{float xx=16;icon(g,id,xx,h2/2.f,19,fc);text(g,t,RectF(xx+14,h2/2.f-11,w-xx-20,30),15,fc,primary);}
  return TRUE;}
 }return DefWindowProcW(h,m,a,b);
}
extern "C" long gui_open(int hidden){
 instance=GetModuleHandleW(nullptr);HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);if(FAILED(hr))return hr;com=true;GdiplusStartupInput gs;if(GdiplusStartup(&gdiToken,&gs,nullptr)!=Ok)return E_FAIL;
 INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_BAR_CLASSES|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
 wchar_t modPath[4096];DWORD n=GetModuleFileNameW(nullptr,modPath,4096);if(n>0&&n<4096){std::wstring p(modPath,n);auto a=p.find_last_of(L"\\/");if(a!=std::wstring::npos){p=p.substr(0,a+1)+L"watch-demo.png";sampleArt=Image::FromFile(p.c_str());}}
 font=CreateFontW(-17,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 fieldBrush=CreateSolidBrush(editColor);blackBrush=CreateSolidBrush(RGB(0,0,0));
 WNDCLASSW c{};c.lpfnWndProc=wnd_proc;c.hInstance=instance;c.lpszClassName=L"RaveRustMainV3";c.hCursor=LoadCursor(nullptr,IDC_ARROW);if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=video_proc;c.lpszClassName=L"RaveRustVideoV3";c.hbrBackground=blackBrush;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=slider_proc;c.lpszClassName=L"RaveRustSliderV3";c.hbrBackground=nullptr;if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 wnd=CreateWindowExW(0,L"RaveRustMainV3",L"Rave-Rust",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1120,720,nullptr,nullptr,instance,nullptr);if(!wnd)return HRESULT_FROM_WIN32(GetLastError());
 BOOL yes=TRUE;DwmSetWindowAttribute(wnd,20,&yes,sizeof(yes));COLORREF title=RGB(20,24,35);DwmSetWindowAttribute(wnd,35,&title,sizeof(title));
 edit(NAME,ES_AUTOHSCROLL,24);SetWindowTextW(ctrl[NAME],L"Гость");edit(ADDRESS,ES_AUTOHSCROLL,80);SetWindowTextW(ctrl[ADDRESS],L"127.0.0.1:39652");
 edit(PATH,ES_AUTOHSCROLL,3500,L"Выбрать видео");edit(INVITE,ES_AUTOHSCROLL,14000,L"Вставить приглашение");edit(MESSAGE,ES_AUTOHSCROLL,180,L"Сообщение…");
 // hidden backing controls are kept for the Rust API and tests.
 edit(STATUS,ES_AUTOHSCROLL,2000);edit(MEMBERS,ES_MULTILINE,3000);edit(CHAT,ES_MULTILINE,12000);edit(TIME,ES_AUTOHSCROLL,100);
 btn(BROWSE,L"Выбрать");btn(CREATE,L"Создать комнату");btn(JOIN,L"Войти в комнату");btn(LEAVE,L"Выйти");btn(COPY,L"Пригласить");
 btn(PLAY,L"Играть");btn(BACK,L"");btn(FWD,L"");btn(SEND,L"");
 btn(HOME_NEW,L"Создать");btn(HOME_JOIN,L"Войти");btn(HOME_SAMPLE,L"Демонстрационное видео   ·   12 сек.");btn(LOCAL,L"Локальное видео");btn(ADVANCED,L"Настройки сети");btn(CANCEL,L"Назад");btn(MEMBER_TOGGLE,L"Все");
 video=CreateWindowExW(0,L"RaveRustVideoV3",L"",WS_CHILD,0,0,1,1,wnd,nullptr,instance,nullptr);
 child(L"RaveRustSliderV3",L"Позиция видео",SEEK,WS_TABSTOP);
 for(int id:{LEAVE,PLAY,BACK,FWD,SEEK,SEND})EnableWindow(ctrl[id],FALSE);
 layout();if(!hidden){ShowWindow(wnd,SW_SHOWNORMAL);UpdateWindow(wnd);}return S_OK;
}
extern "C" HWND gui_surface(){return video;}
extern "C" void gui_screen(int page){screen=std::clamp(page,0,3);if(screen==0)advanced=false,membersOpen=false;chatScroll=0;membersOpen=false;SetWindowTextW(ctrl[MEMBER_TOGGLE],L"Все");layout();}
extern "C" int gui_pump(){MSG m;while(PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){if(m.message==WM_QUIT)closed=true;if(wnd&&IsDialogMessageW(wnd,&m))continue;TranslateMessage(&m);DispatchMessageW(&m);}if(closed)return -1;if(events.empty())return 0;int x=events.front();events.pop_front();return x;}
extern "C" void gui_wait(unsigned ms){MsgWaitForMultipleObjectsEx(0,nullptr,ms,QS_ALLINPUT,MWMO_INPUTAVAILABLE);}
extern "C" int gui_read(int id,wchar_t* textOut,int count){if(id<0||id>=150||!ctrl[id])return 0;return GetWindowTextW(ctrl[id],textOut,count);}
extern "C" void gui_write(int id,const wchar_t* t){if(id<0||id>=150||!ctrl[id]||str(id)==t)return;SetWindowTextW(ctrl[id],t);if(id==STATUS||id==TIME||id==PATH||id==MEMBERS||id==CHAT||id==NAME){if(id==CHAT)chatScroll=0;refresh();}}
extern "C" void gui_enable(int id,int yes){if(id>=0&&id<150&&ctrl[id]&&IsWindowEnabled(ctrl[id])!=!!yes)EnableWindow(ctrl[id],yes);}
extern "C" void gui_progress(int v){if(!dragging&&slider!=v){slider=v;if(ctrl[SEEK])InvalidateRect(ctrl[SEEK],nullptr,FALSE);}}
extern "C" int gui_seek(){return slider;}
extern "C" void gui_click(int id){if(id>=0&&id<150&&ctrl[id])SendMessageW(ctrl[id],BM_CLICK,0,0);}
extern "C" void gui_close(){if(wnd)DestroyWindow(wnd);if(font)DeleteObject(font);if(fieldBrush)DeleteObject(fieldBrush);if(blackBrush)DeleteObject(blackBrush);if(sampleArt)delete sampleArt;if(gdiToken)GdiplusShutdown(gdiToken);if(com)CoUninitialize();wnd=nullptr;video=nullptr;}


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
