// Native user interface, independent from media.cpp and the Rust room protocol.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <objbase.h>
#include <commctrl.h>
#include <commdlg.h>
#include <dwmapi.h>
#include <deque>
#include <vector>
#include <string>
#include <algorithm>
#pragma comment(lib,"comctl32.lib")
extern "C" void fit_media();
static HWND wnd=nullptr,video=nullptr;static HINSTANCE instance=nullptr;static HFONT font=nullptr,brand=nullptr;
static HBRUSH base=nullptr,editbrush=nullptr,black=nullptr;static bool closed=false, com=false;
static std::deque<int> events;
enum ID{PATH=10,NAME=11,ADDRESS=12,INVITE=13,MESSAGE=14,STATUS=15,MEMBERS=16,CHAT=17,TIME=18,
 BROWSE=101,CREATE=102,JOIN=103,LEAVE=104,COPY=105,PLAY=106,BACK=107,FWD=108,SEND=109,SEEK=110};
static HWND controls[150]={};
static const COLORREF bg=RGB(19,22,30),field=RGB(33,38,48),ink=RGB(233,237,247),muted=RGB(154,166,189),accent=RGB(109,152,255);
static void event(int x){if(events.size()<32)events.push_back(x);}
static HWND child(const wchar_t* cls,const wchar_t* text,int id,DWORD style,DWORD ex=0){
 HWND h=CreateWindowExW(ex,cls,text,WS_CHILD|WS_VISIBLE|style,0,0,1,1,wnd,(HMENU)(INT_PTR)id,instance,nullptr);
 if(id>=0&&id<150)controls[id]=h;SendMessageW(h,WM_SETFONT,(WPARAM)font,TRUE);return h;
}
static HWND label(const wchar_t* t,int id){return child(L"STATIC",t,id,SS_LEFT|SS_NOPREFIX);}
static HWND edit(int id,DWORD flags,int limit,const wchar_t* hint=nullptr){auto h=child(L"EDIT",L"",id,WS_TABSTOP|flags,WS_EX_CLIENTEDGE);SendMessageW(h,EM_LIMITTEXT,limit,0);if(hint)SendMessageW(h,EM_SETCUEBANNER,FALSE,(LPARAM)hint);return h;}
static HWND button(int id,const wchar_t* t){return child(L"BUTTON",t,id,WS_TABSTOP|BS_OWNERDRAW);}
static void rect(HWND h,int x,int y,int w,int t){if(h)MoveWindow(h,x,y,std::max(1,w),std::max(1,t),TRUE);}
static void put(int id,int x,int y,int w,int t){rect(controls[id],x,y,w,t);}
static void layout(){if(!controls[PATH])return;RECT r;GetClientRect(wnd,&r);int W=r.right,H=r.bottom,m=20,gap=10,side=292,left=W-2*m-side-gap,rx=m+left+gap;
 put(30,m,12,210,40);put(31,m+216,23,W-2*m-216,23);
 put(32,m,61,80,20);put(NAME,m+86,56,190,31);put(33,m+291,61,112,23);put(ADDRESS,m+401,56,W-m-(m+401),31);
 put(34,m,100,80,20);put(PATH,m+86,94,W-2*m-86-105-gap,33);put(BROWSE,W-m-105,94,105,33);
 put(35,m,137,80,20);put(INVITE,m+86,132,W-2*m-86-100-gap,33);put(COPY,W-m-100,132,100,33);
 put(CREATE,m,176,145,37);put(JOIN,m+155,176,145,37);put(LEAVE,m+310,176,100,37);put(STATUS,m+425,185,W-2*m-425,25);
 rect(video,m,226,left,std::max(120,H-226-89));
 put(SEEK,m+3,H-75,left-6,28);put(BACK,m,H-40,74,32);put(PLAY,m+83,H-40,115,32);put(FWD,m+208,H-40,74,32);put(TIME,m+294,H-32,left-294,23);
 put(36,rx,226,side,26);put(MEMBERS,rx,257,side,111);
 put(37,rx,377,side,23);put(CHAT,rx,402,side,std::max(30,H-402-44));
 put(MESSAGE,rx,H-37,side-67,30);put(SEND,rx+side-60,H-37,60,30);
 fit_media();
}
static void pick(){
 wchar_t path[4096]={};OPENFILENAMEW o{};o.lStructSize=sizeof(o);o.hwndOwner=wnd;o.lpstrFile=path;o.nMaxFile=4096;o.lpstrFilter=L"Video (*.mp4;*.m4v;*.wmv)\0*.mp4;*.m4v;*.wmv\0All files\0*.*\0";o.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
 if(GetOpenFileNameW(&o)){SetWindowTextW(controls[PATH],path);event(BROWSE);}
}
static void copy_invite(){int n=GetWindowTextLengthW(controls[INVITE]);if(n==0||n>14000)return;if(!OpenClipboard(wnd))return;
 HGLOBAL h=GlobalAlloc(GMEM_MOVEABLE,(n+1)*sizeof(wchar_t));if(h){auto p=(wchar_t*)GlobalLock(h);if(p){GetWindowTextW(controls[INVITE],p,n+1);GlobalUnlock(h);EmptyClipboard();if(!SetClipboardData(CF_UNICODETEXT,h))GlobalFree(h);}else GlobalFree(h);}CloseClipboard();}
static LRESULT CALLBACK video_proc(HWND h,UINT m,WPARAM a,LPARAM b){if(m==WM_SIZE){fit_media();return 0;}if(m==WM_PAINT){PAINTSTRUCT ps;BeginPaint(h,&ps);fit_media();EndPaint(h,&ps);return 0;}return DefWindowProcW(h,m,a,b);}
static LRESULT CALLBACK wnd_proc(HWND h,UINT m,WPARAM a,LPARAM b){
 switch(m){
 case WM_GETMINMAXINFO:{auto p=(MINMAXINFO*)b;p->ptMinTrackSize.x=940;p->ptMinTrackSize.y=650;return 0;}
 case WM_SIZE:layout();return 0;
 case WM_CLOSE:closed=true;return 0;
 case WM_COMMAND:if(HIWORD(a)==BN_CLICKED){int id=LOWORD(a);if(id==BROWSE)pick();else if(id==COPY)copy_invite();else if(id>=CREATE&&id<=SEND)event(id);}return 0;
 case WM_HSCROLL:if((HWND)b==controls[SEEK]&&(LOWORD(a)==TB_ENDTRACK||LOWORD(a)==TB_THUMBPOSITION))event(SEEK);return 0;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLOREDIT:{auto dc=(HDC)a;HWND x=(HWND)b;bool boxed=(x==controls[CHAT]||x==controls[MEMBERS]||x==controls[INVITE]||x==controls[PATH]||x==controls[ADDRESS]||x==controls[NAME]||x==controls[MESSAGE]);SetTextColor(dc,boxed?ink:muted);SetBkColor(dc,boxed?field:bg);return (LRESULT)(boxed?editbrush:base);}
 case WM_DRAWITEM:{
  auto d=(DRAWITEMSTRUCT*)b;if(d->CtlType!=ODT_BUTTON)return FALSE;RECT r=d->rcItem;bool dark=(d->itemState&ODS_DISABLED)!=0;bool primary=(d->CtlID==CREATE||d->CtlID==PLAY||d->CtlID==SEND);bool down=(d->itemState&ODS_SELECTED)!=0;
  COLORREF fill=dark?RGB(43,48,59):primary?(down?RGB(82,117,220):accent):(down?RGB(65,73,92):field);
  auto brush=CreateSolidBrush(fill);FillRect(d->hDC,&r,brush);DeleteObject(brush);
  wchar_t t[150];GetWindowTextW(d->hwndItem,t,150);SetTextColor(d->hDC,dark?muted:primary?RGB(14,24,46):ink);SetBkMode(d->hDC,TRANSPARENT);SelectObject(d->hDC,font);DrawTextW(d->hDC,t,-1,&r,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
  if(d->itemState&ODS_FOCUS){InflateRect(&r,-3,-3);DrawFocusRect(d->hDC,&r);}return TRUE;}
 }
 return DefWindowProcW(h,m,a,b);
}
extern "C" long gui_open(int hidden){
 instance=GetModuleHandleW(nullptr);HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);if(FAILED(hr))return hr;com=true;
 INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_BAR_CLASSES|ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);
 font=CreateFontW(-16,0,0,0,FW_NORMAL,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 brand=CreateFontW(-32,0,0,0,FW_SEMIBOLD,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 base=CreateSolidBrush(bg);editbrush=CreateSolidBrush(field);black=CreateSolidBrush(RGB(0,0,0));
 WNDCLASSW c{};c.lpfnWndProc=wnd_proc;c.hInstance=instance;c.lpszClassName=L"RaveRustMainV2";c.hCursor=LoadCursor(nullptr,IDC_ARROW);c.hbrBackground=base;
 if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 c.lpfnWndProc=video_proc;c.lpszClassName=L"RaveRustVideoV2";c.hbrBackground=black;
 if(!RegisterClassW(&c))return HRESULT_FROM_WIN32(GetLastError());
 wnd=CreateWindowExW(0,L"RaveRustMainV2",L"Rave-Rust  ·  Watch together",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1100,720,nullptr,nullptr,instance,nullptr);
 if(!wnd)return HRESULT_FROM_WIN32(GetLastError());
 BOOL yes=TRUE;DwmSetWindowAttribute(wnd,20,&yes,sizeof(yes));
 label(L"Rave-Rust",30);SendMessageW(controls[30],WM_SETFONT,(WPARAM)brand,TRUE);
 label(L"Native watch rooms  •  Independent project",31);
 label(L"Your name",32);edit(NAME,ES_AUTOHSCROLL,24);SetWindowTextW(controls[NAME],L"Viewer");
 label(L"Listen IP:port",33);edit(ADDRESS,ES_AUTOHSCROLL,80);SetWindowTextW(controls[ADDRESS],L"127.0.0.1:39652");
 label(L"Video",34);edit(PATH,ES_AUTOHSCROLL,3500,L"Choose the same local video on both computers");button(BROWSE,L"Browse");
 label(L"Invitation",35);edit(INVITE,ES_AUTOHSCROLL,14000,L"Paste the invitation here to join");button(COPY,L"Copy");
 button(CREATE,L"Create room");button(JOIN,L"Join room");button(LEAVE,L"Leave");label(L"Not connected",STATUS);
 video=CreateWindowExW(0,L"RaveRustVideoV2",L"",WS_CHILD|WS_VISIBLE,0,0,1,1,wnd,nullptr,instance,nullptr);
 child(TRACKBAR_CLASSW,L"",SEEK,WS_TABSTOP|TBS_HORZ|TBS_NOTICKS);SendMessageW(controls[SEEK],TBM_SETRANGE,TRUE,MAKELPARAM(0,1000));
 button(BACK,L"-10 sec");button(PLAY,L"Play");button(FWD,L"+10 sec");label(L"00:00 / 00:00",TIME);
 label(L"IN THE ROOM",36);edit(MEMBERS,ES_MULTILINE|ES_READONLY|ES_AUTOVSCROLL|WS_VSCROLL,3000);
 label(L"CHAT",37);edit(CHAT,ES_MULTILINE|ES_READONLY|ES_AUTOVSCROLL|WS_VSCROLL,12000);
 edit(MESSAGE,ES_AUTOHSCROLL,180,L"Write a message");button(SEND,L"Send");
 for(int id:{LEAVE,PLAY,BACK,FWD,SEEK,SEND})EnableWindow(controls[id],FALSE);
 layout();if(!hidden){ShowWindow(wnd,SW_SHOWNORMAL);UpdateWindow(wnd);}return S_OK;
}
extern "C" HWND gui_surface(){return video;}
extern "C" int gui_pump(){MSG m;while(PeekMessageW(&m,nullptr,0,0,PM_REMOVE)){if(m.message==WM_QUIT)closed=true;TranslateMessage(&m);DispatchMessageW(&m);}if(closed)return -1;if(events.empty())return 0;int n=events.front();events.pop_front();return n;}
extern "C" void gui_wait(unsigned ms){MsgWaitForMultipleObjectsEx(0,nullptr,ms,QS_ALLINPUT,MWMO_INPUTAVAILABLE);}
extern "C" int gui_read(int id,wchar_t* text,int count){if(id<0||id>=150||!controls[id])return 0;return GetWindowTextW(controls[id],text,count);}
extern "C" void gui_write(int id,const wchar_t* text){if(id<0||id>=150||!controls[id])return;int n=GetWindowTextLengthW(controls[id]);std::vector<wchar_t> old(n+1);GetWindowTextW(controls[id],old.data(),n+1);if(wcscmp(old.data(),text)==0)return;SetWindowTextW(controls[id],text);if(id==CHAT){SendMessageW(controls[id],EM_SETSEL,-1,-1);SendMessageW(controls[id],EM_SCROLLCARET,0,0);}}
extern "C" void gui_enable(int id,int yes){if(id>=0&&id<150&&controls[id]&&IsWindowEnabled(controls[id])!=!!yes)EnableWindow(controls[id],yes);}
extern "C" void gui_progress(int v){if(controls[SEEK]&&GetCapture()!=controls[SEEK])SendMessageW(controls[SEEK],TBM_SETPOS,TRUE,v);}
extern "C" int gui_seek(){return controls[SEEK]?(int)SendMessageW(controls[SEEK],TBM_GETPOS,0,0):0;}
extern "C" void gui_close(){if(wnd)DestroyWindow(wnd);if(font)DeleteObject(font);if(brand)DeleteObject(brand);if(base)DeleteObject(base);if(editbrush)DeleteObject(editbrush);if(black)DeleteObject(black);if(com)CoUninitialize();wnd=nullptr;video=nullptr;}

extern "C" void gui_click(int id){if(id>=0&&id<150&&controls[id])SendMessageW(controls[id],BM_CLICK,0,0);}
