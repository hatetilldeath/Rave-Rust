//! Built-in native Edge WebView2 browser picker for WEB/Google and provider room creation.
use std::cell::RefCell;
use std::sync::mpsc::{self, Sender};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2Environment,
        COREWEBVIEW2_COLOR,
    },
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler,
};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{COLORREF, E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE,
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            },
            Gdi::{
                CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect,
                RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
                DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
                FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS, PS_SOLID, TRANSPARENT,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::DRAWITEMSTRUCT,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::GetFocus,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowRect,
                GetWindowTextLengthW, GetWindowTextW, LoadCursorW, LoadIconW, MoveWindow,
                RegisterClassW, SetForegroundWindow, SetWindowTextW, ShowWindow, BS_OWNERDRAW,
                ES_AUTOHSCROLL, IDC_ARROW, SW_RESTORE, SW_SHOW, WM_COMMAND,
                WM_CTLCOLOREDIT, WM_DESTROY, WM_DRAWITEM, WM_GETMINMAXINFO, WM_SIZE,
                WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
                MINMAXINFO,
            },
        },
    },
};

const BAR_HEIGHT_PX: i32 = 50;
const CMD_BACK: usize = 2001;
const CMD_FWD: usize = 2002;
const CMD_RELOAD: usize = 2003;
const CMD_GO: usize = 2004;
const CMD_USE: usize = 2005;
const EDIT_URL: usize = 2010;

pub struct PickerSelection {
    pub provider: String,
    pub url: String,
}

struct PickerState {
    hwnd: HWND,
    bar_edit: HWND,
    btn_back: HWND,
    btn_fwd: HWND,
    btn_reload: HWND,
    btn_go: HWND,
    btn_use: HWND,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    provider: String,
    last_url: String,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    font_ui: HFONT,
    font_bold: HFONT,
    on_select: Sender<PickerSelection>,
    on_toast: Sender<(String, String)>,
}

thread_local! {
    static PICKER: RefCell<Option<PickerState>> = const { RefCell::new(None) };
    static CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
}

fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
}

fn normalize_input_to_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "https://www.google.com".to_string();
    }
    if t.starts_with("http://") || t.starts_with("https://") {
        return t.to_string();
    }
    if !t.contains(' ') && t.contains('.') && !t.starts_with('.') {
        return format!("https://{t}");
    }
    let encoded: String = url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
    format!("https://www.google.com/search?q={encoded}")
}

fn read_edit_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn set_edit_text(hwnd: HWND, text: &str) {
    let wide = HSTRING::from(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
    }
}

fn is_search_home_page(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let h = u.host_str().unwrap_or("").to_ascii_lowercase();
    let p = u.path();
    (h.contains("google.") && (p == "/" || p == "/search" || p.starts_with("/webhp")))
        || (h.contains("bing.com") && (p == "/" || p == "/search"))
        || (h.contains("duckduckgo.com") && (p == "/" || u.query().unwrap_or("").contains("q=")))
}

fn layout_picker(st: &PickerState) {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(st.hwnd, &mut rc);
    }
    let w = (rc.right - rc.left).max(320);
    let h = (rc.bottom - rc.top).max(200);
    let s = dpi_scale(st.hwnd);
    let bar_h = (BAR_HEIGHT_PX as f32 * s).round() as i32;
    let pad = (8.0 * s).round() as i32;
    let gap = (6.0 * s).round() as i32;
    let btn_sm = (34.0 * s).round() as i32;
    let btn_go_w = (72.0 * s).round() as i32;
    let btn_use_w = (158.0 * s).round() as i32;
    let bh = (34.0 * s).round() as i32;
    let y = (bar_h - bh) / 2;

    let mut x = pad;
    unsafe {
        let _ = MoveWindow(st.btn_back, x, y, btn_sm, bh, true);
        x += btn_sm + gap;
        let _ = MoveWindow(st.btn_fwd, x, y, btn_sm, bh, true);
        x += btn_sm + gap;
        let _ = MoveWindow(st.btn_reload, x, y, btn_sm, bh, true);
        x += btn_sm + gap * 2;

        let right_reserve = pad + btn_use_w + gap + btn_go_w + gap * 2;
        let edit_w = (w - x - right_reserve).max(120);
        let edit_h = (28.0 * s).round() as i32;
        let _ = MoveWindow(st.bar_edit, x, (bar_h - edit_h) / 2, edit_w, edit_h, true);

        let go_x = x + edit_w + gap * 2;
        let _ = MoveWindow(st.btn_go, go_x, y, btn_go_w, bh, true);
        let use_x = go_x + btn_go_w + gap;
        let _ = MoveWindow(st.btn_use, use_x, y, btn_use_w, bh, true);

        if let Some(ctrl) = &st.controller {
            let _ = ctrl.SetBounds(RECT {
                left: 0,
                top: bar_h,
                right: w,
                bottom: h,
            });
        }
    }
}

fn draw_owner_button(dis: &DRAWITEMSTRUCT, label: &str, primary: bool, font: HFONT) {
    let hdc: HDC = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState.0 & 0x0001) != 0; // ODS_SELECTED
    let bg_color = if primary {
        if pressed { 0x00C2_6A2B } else { 0x00E5_843D } // BGR warm accent blue
    } else if pressed {
        0x003A_3A44
    } else {
        0x0026_262E
    };
    let border_color = if primary { 0x00EE_9955 } else { 0x003E_3E4A };
    unsafe {
        let bg_outer = CreateSolidBrush(COLORREF(0x0018_1414));
        FillRect(hdc, &rc, bg_outer);
        let _ = DeleteObject(bg_outer.into());

        let brush = CreateSolidBrush(COLORREF(bg_color));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(border_color));
        let old_b = SelectObject(hdc, brush.into());
        let old_p = SelectObject(hdc, pen.into());
        let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, 10, 10);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());

        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00FF_FFFF));
        let old_f = SelectObject(hdc, font.into());
        let mut wide: Vec<u16> = label.encode_utf16().collect();
        let mut tr = rc;
        DrawTextW(hdc, &mut wide, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, old_f);
    }
}

fn current_webview_url(wv: &ICoreWebView2) -> Option<String> {
    let mut ptr = PWSTR(std::ptr::null_mut());
    unsafe {
        wv.Source(&mut ptr).ok()?;
    }
    let s = CoTaskMemPWSTR::from(ptr).to_string();
    (!s.is_empty()).then_some(s)
}

pub fn handle_enter_key(wparam: WPARAM) -> bool {
    if wparam.0 != 0x0D {
        return false;
    }
    let focused = unsafe { GetFocus() };
    PICKER.with(|cell| {
        let Ok(guard) = cell.try_borrow() else {
            return false;
        };
        let Some(st) = guard.as_ref() else {
            return false;
        };
        if focused == st.bar_edit {
            let target = normalize_input_to_url(&read_edit_text(st.bar_edit));
            if let Some(wv) = &st.webview {
                let wide = HSTRING::from(target.as_str());
                unsafe {
                    let _ = wv.Navigate(PCWSTR(wide.as_ptr()));
                }
            }
            return true;
        }
        false
    })
}

pub fn sync_address_bar() {
    PICKER.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return;
        };
        let Some(st) = guard.as_mut() else {
            return;
        };
        let focused = unsafe { GetFocus() };
        if focused == st.bar_edit {
            return;
        }
        if let Some(wv) = &st.webview {
            if let Some(url) = current_webview_url(wv) {
                if url != st.last_url {
                    st.last_url = url.clone();
                    set_edit_text(st.bar_edit, &url);
                }
            }
        }
    });
}

pub fn close_picker() {
    let hwnd = PICKER.with(|cell| cell.borrow().as_ref().map(|s| s.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

extern "system" fn picker_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            PICKER.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(st) = guard.as_ref() {
                        layout_picker(st);
                    }
                }
            });
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = lparam.0 as *mut MINMAXINFO;
            if !info.is_null() {
                unsafe {
                    let s = dpi_scale(hwnd);
                    (*info).ptMinTrackSize.x = (680.0 * s).round() as i32;
                    (*info).ptMinTrackSize.y = (440.0 * s).round() as i32;
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut _);
            PICKER.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(st) = guard.as_ref() {
                        unsafe {
                            SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                            SetBkColor(hdc, COLORREF(0x0026_2222));
                        }
                        return LRESULT(st.edit_brush.0 as isize);
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            })
        }
        WM_DRAWITEM => {
            let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            PICKER.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(st) = guard.as_ref() {
                        match dis.CtlID as usize {
                            CMD_BACK => draw_owner_button(dis, "←", false, st.font_ui),
                            CMD_FWD => draw_owner_button(dis, "→", false, st.font_ui),
                            CMD_RELOAD => draw_owner_button(dis, "↻", false, st.font_ui),
                            CMD_GO => draw_owner_button(dis, "Открыть", false, st.font_ui),
                            CMD_USE => draw_owner_button(dis, "Создать комнату", true, st.font_bold),
                            _ => {}
                        }
                    }
                }
            });
            LRESULT(1)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let mut close_after = false;
            PICKER.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(st) = guard.as_ref() {
                        if let Some(wv) = &st.webview {
                            unsafe {
                                match id {
                                    CMD_BACK => {
                                        let _ = wv.GoBack();
                                    }
                                    CMD_FWD => {
                                        let _ = wv.GoForward();
                                    }
                                    CMD_RELOAD => {
                                        let _ = wv.Reload();
                                    }
                                    CMD_GO => {
                                        let target = normalize_input_to_url(&read_edit_text(st.bar_edit));
                                        let wide = HSTRING::from(target.as_str());
                                        let _ = wv.Navigate(PCWSTR(wide.as_ptr()));
                                    }
                                    CMD_USE => {
                                        let url = current_webview_url(wv)
                                            .unwrap_or_else(|| read_edit_text(st.bar_edit));
                                        if !(url.starts_with("http://") || url.starts_with("https://")) {
                                            let _ = st.on_toast.send((
                                                "Откройте страницу с видео (http/https).".into(),
                                                "err".into(),
                                            ));
                                        } else if is_search_home_page(&url) {
                                            let _ = st.on_toast.send((
                                                "Сначала откройте сайт или видео из результатов поиска, затем нажмите «Создать комнату».".into(),
                                                "info".into(),
                                            ));
                                        } else {
                                            let _ = st.on_select.send(PickerSelection {
                                                provider: st.provider.clone(),
                                                url,
                                            });
                                            close_after = true;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            });
            if close_after {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PICKER.with(|cell| {
                if let Some(mut st) = cell.borrow_mut().take() {
                    st.webview = None;
                    if let Some(ctrl) = st.controller.take() {
                        unsafe {
                            let _ = ctrl.Close();
                        }
                    }
                    unsafe {
                        let _ = DeleteObject(st.bg_brush.into());
                        let _ = DeleteObject(st.edit_brush.into());
                        let _ = DeleteObject(st.font_ui.into());
                        let _ = DeleteObject(st.font_bold.into());
                    }
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn open_picker(
    parent: HWND,
    env: &ICoreWebView2Environment,
    provider: &str,
    title: &str,
    initial_url: &str,
    on_select: Sender<PickerSelection>,
    on_toast: Sender<(String, String)>,
) -> Result<(), String> {
    let url = normalize_input_to_url(initial_url);
    let existing = PICKER.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.provider = provider.to_string();
            st.last_url = url.clone();
            let title_w = HSTRING::from(format!("Rave-Rust — {title}"));
            unsafe {
                let _ = SetWindowTextW(st.hwnd, PCWSTR(title_w.as_ptr()));
                let _ = ShowWindow(st.hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(st.hwnd);
            }
            set_edit_text(st.bar_edit, &url);
            if let Some(wv) = &st.webview {
                let wide = HSTRING::from(url.as_str());
                unsafe {
                    let _ = wv.Navigate(PCWSTR(wide.as_ptr()));
                }
            }
            return true;
        }
        false
    });
    if existing {
        return Ok(());
    }

    let hinst = unsafe {
        GetModuleHandleW(None)
            .map(|h| HINSTANCE(h.0))
            .map_err(|e| e.to_string())?
    };
    let bg_brush = unsafe { CreateSolidBrush(COLORREF(0x0018_1414)) };
    let edit_brush = unsafe { CreateSolidBrush(COLORREF(0x0026_2222)) };
    let class_name = w!("RaveRustPickerV1");
    CLASS_REGISTERED.with(|reg| {
        if !*reg.borrow() {
            let app_icon =
                unsafe { LoadIconW(Some(hinst), PCWSTR(1 as *const u16)).unwrap_or_default() };
            let wc = WNDCLASSW {
                lpfnWndProc: Some(picker_wnd_proc),
                hInstance: hinst,
                hIcon: app_icon,
                hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
                hbrBackground: bg_brush,
                lpszClassName: class_name,
                ..Default::default()
            };
            unsafe {
                RegisterClassW(&wc);
            }
            *reg.borrow_mut() = true;
        }
    });

    let mut prc = RECT::default();
    let (px, py, pw, ph) = unsafe {
        if GetWindowRect(parent, &mut prc).is_ok() {
            let w = 1120;
            let h = 700;
            let cx = prc.left + ((prc.right - prc.left) - w) / 2;
            let cy = prc.top + ((prc.bottom - prc.top) - h) / 2;
            (cx.max(40), cy.max(40), w, h)
        } else {
            (120, 80, 1120, 700)
        }
    };
    let title_w = HSTRING::from(format!("Rave-Rust — {title}"));
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            PCWSTR(title_w.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            px,
            py,
            pw,
            ph,
            Some(parent),
            None,
            Some(hinst),
            None,
        )
        .map_err(|e| format!("Picker CreateWindowExW: {e}"))?
    };

    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }

    let s = dpi_scale(hwnd);
    let font_h = -(14.0 * s).round() as i32;
    let font_ui = unsafe {
        CreateFontW(
            font_h,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        )
    };
    let font_bold = unsafe {
        CreateFontW(
            font_h,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        )
    };

    let make_btn = |id: usize| unsafe {
        CreateWindowExW(
            Default::default(),
            w!("BUTTON"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
            0,
            0,
            34,
            34,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut _)),
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    let btn_back = make_btn(CMD_BACK);
    let btn_fwd = make_btn(CMD_FWD);
    let btn_reload = make_btn(CMD_RELOAD);
    let btn_go = make_btn(CMD_GO);
    let btn_use = make_btn(CMD_USE);
    let bar_edit = unsafe {
        let e = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            PCWSTR(HSTRING::from(url.as_str()).as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            200,
            28,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(EDIT_URL as *mut _)),
            Some(hinst),
            None,
        )
        .unwrap_or_default();
        let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            e,
            0x0030, // WM_SETFONT
            Some(WPARAM(font_ui.0 as usize)),
            Some(LPARAM(1)),
        );
        e
    };

    PICKER.with(|cell| {
        *cell.borrow_mut() = Some(PickerState {
            hwnd,
            bar_edit,
            btn_back,
            btn_fwd,
            btn_reload,
            btn_go,
            btn_use,
            controller: None,
            webview: None,
            provider: provider.to_string(),
            last_url: url.clone(),
            bg_brush,
            edit_brush,
            font_ui,
            font_bold,
            on_select,
            on_toast,
        });
    });

    PICKER.with(|cell| {
        if let Some(st) = cell.borrow().as_ref() {
            layout_picker(st);
        }
    });
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }

    let env_clone = env.clone();
    let controller = {
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                env_clone
                    .CreateCoreWebView2Controller(hwnd, &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, ctrl| {
                hr?;
                let _ = tx.send(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )
        .map_err(|e| format!("Picker WebView2 ctrl: {e}"))?;
        rx.recv()
            .map_err(|_| "Picker ctrl channel closed".to_string())?
            .map_err(|e| format!("Picker ctrl init: {e}"))?
    };

    unsafe {
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: 20,
                G: 20,
                B: 24,
            });
        }
        let _ = controller.SetIsVisible(true);
    }
    let webview = unsafe { controller.CoreWebView2().map_err(|e| e.to_string())? };
    unsafe {
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(true);
        }
        let wide = HSTRING::from(url.as_str());
        let _ = webview.Navigate(PCWSTR(wide.as_ptr()));
    }

    PICKER.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.controller = Some(controller);
            st.webview = Some(webview);
            layout_picker(st);
        }
    });
    Ok(())
}
