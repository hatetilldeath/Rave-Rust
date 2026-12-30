//! Native Win32 + WebView2 1:1 Rave Desktop shell backed by RaveAuthClient, RaveApi and RaveRoomBackend.
use crate::{
    gui,
    rave_api::{
        is_rave_resource_url, parse_mesh_id, DmMessage, FriendSummary, MeshListKind, MeshSummary,
        RaveApi, YouTubeSearchItem,
    },
    rave_auth::{default_store_path, AuthController, AuthStatus},
    rave_backend::RaveRoomBackend,
    rave_picker,
    room::{RoomBackend, RoomRole, RoomStatus},
};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::Path,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::Instant,
};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller,
        ICoreWebView2Controller2, ICoreWebView2Environment, ICoreWebView2_19, ICoreWebView2_3,
        COREWEBVIEW2_COLOR, COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    },
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, WebMessageReceivedEventHandler,
};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{COLORREF, E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
                DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            },
            Gdi::{
                CreateSolidBrush, DeleteObject, GetMonitorInfoW, MonitorFromWindow, HBRUSH,
                MONITORINFO, MONITOR_DEFAULTTONEAREST,
            },
        },
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
        UI::{
            Controls::MARGINS,
            HiDpi::{
                GetDpiForWindow, SetProcessDpiAwarenessContext,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            },
            Input::KeyboardAndMouse::ReleaseCapture,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
                GetWindowRect, IsZoomed, KillTimer, LoadCursorW, LoadIconW, PostQuitMessage, RegisterClassW,
                SendMessageW, SetTimer, ShowWindow, TranslateMessage, CW_USEDEFAULT, HTBOTTOM,
                HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
                HTTOPRIGHT, IDC_ARROW, MINMAXINFO, MSG, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
                SW_SHOW, WM_CLOSE, WM_DESTROY, WM_GETMINMAXINFO, WM_NCHITTEST, WM_NCLBUTTONDOWN,
                WM_SIZE, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
                WS_POPUP, WS_SIZEBOX, WS_SYSMENU, WS_VISIBLE,
            },
        },
    },
};

const INDEX_HTML: &str = include_str!("ui/index.html");
const STYLES_CSS: &str = include_str!("ui/styles.css");
const APP_JS: &str = include_str!("ui/app.js");
const FLAGS_WOFF2: &[u8] = include_bytes!("ui/assets/twemoji-flags.woff2");
const TYPING_WEBP: &[u8] = include_bytes!("ui/assets/typing.webp");
const BOKEH_MP4: &[u8] = include_bytes!("ui/assets/bokeh.mp4");

const TIMER_TICK: usize = 701;
const VIRTUAL_HOST: &str = "rave-rust.local";
const CF_UNICODETEXT_FMT: u32 = 13;
const WM_TRAY_ICON: u32 = 0x8000 + 41;
const WM_COMMAND_MSG: u32 = 0x0111;
const WM_LBUTTONUP_MSG: usize = 0x0202;
const WM_LBUTTONDBLCLK_MSG: usize = 0x0203;
const WM_RBUTTONUP_MSG: usize = 0x0205;
const NIN_BALLOONUSERCLICK_MSG: usize = 0x0405;
const TRAY_ICON_ID: u32 = 1;
const TRAY_CMD_SHOW: usize = 4101;
const TRAY_CMD_EXIT: usize = 4102;
const SW_HIDE_CMD: i32 = 0;

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: isize,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: isize,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: [u8; 16],
    h_balloon_icon: isize,
}

#[repr(C)]
struct PointW {
    x: i32,
    y: i32,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut AccentPolicy,
    cb_data: usize,
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(hmenu: isize, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    fn TrackPopupMenu(hmenu: isize, u_flags: u32, x: i32, y: i32, n_reserved: i32, hwnd: isize, prc: *const RECT) -> i32;
    fn DestroyMenu(hmenu: isize) -> i32;
    fn GetCursorPos(lp_point: *mut PointW) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn SetWindowPos(hwnd: isize, hwnd_insert_after: isize, x: i32, y: i32, cx: i32, cy: i32, u_flags: u32) -> i32;
}

unsafe fn enable_acrylic_composition(hwnd: HWND) -> bool {
    type SetWcaFn = unsafe extern "system" fn(isize, *mut WindowCompositionAttribData) -> i32;
    let Ok(hmod) = GetModuleHandleW(w!("user32.dll")) else {
        return false;
    };
    let Some(proc_ptr) = GetProcAddress(hmod, windows::core::s!("SetWindowCompositionAttribute")) else {
        return false;
    };
    let set_wca: SetWcaFn = std::mem::transmute(proc_ptr);
    let mut policy = AccentPolicy {
        accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
        accent_flags: 2,
        gradient_color: 0x6206_0608, // deep obsidian ~38% tint over live blurred desktop
        animation_id: 0,
    };
    let mut attrib = WindowCompositionAttribData {
        attrib: 19, // WCA_ACCENT_POLICY
        pv_data: &mut policy,
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };
    set_wca(hwnd.0 as isize, &mut attrib) != 0
}

fn set_window_topmost(hwnd: HWND, topmost: bool) {
    let insert_after: isize = if topmost { -1 } else { -2 }; // HWND_TOPMOST / HWND_NOTOPMOST
    unsafe {
        let _ = SetWindowPos(hwnd.0 as isize, insert_after, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); // NOSIZE|NOMOVE|NOACTIVATE
    }
}

fn show_tray_balloon(hwnd: HWND, title: &str, body: &str) {
    let mut tbuf = [0u16; 64];
    for (i, u) in title.encode_utf16().enumerate() {
        if i + 1 < tbuf.len() {
            tbuf[i] = u;
        }
    }
    let mut bbuf = [0u16; 256];
    for (i, u) in body.encode_utf16().enumerate() {
        if i + 1 < bbuf.len() {
            bbuf[i] = u;
        }
    }
    let nid = NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        hwnd: hwnd.0 as isize,
        u_id: TRAY_ICON_ID,
        u_flags: 0x10, // NIF_INFO
        u_callback_message: 0,
        h_icon: 0,
        sz_tip: [0; 128],
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: bbuf,
        u_timeout_or_version: 4000,
        sz_info_title: tbuf,
        dw_info_flags: 0x01, // NIIF_INFO
        guid_item: [0; 16],
        h_balloon_icon: 0,
    };
    unsafe {
        let _ = Shell_NotifyIconW(0x0000_0001, &nid); // NIM_MODIFY
    }
}

fn is_windows_autostart_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    Command::new("reg")
        .args(["query", key, "/v", "Rave-Rust"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let status = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("exe path: {e}"))?;
        let quoted = format!("\"{}\"", exe.display());
        Command::new("reg")
            .args(["add", key, "/v", "Rave-Rust", "/t", "REG_SZ", "/d", &quoted, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("reg add: {e}"))?
    } else {
        Command::new("reg")
            .args(["delete", key, "/v", "Rave-Rust", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("reg delete: {e}"))?
    };
    if status.success() || !enabled {
        Ok(())
    } else {
        Err("Не удалось обновить автозапуск Windows".into())
    }
}

fn add_tray_icon(hwnd: HWND, hicon: isize) {
    let mut tip = [0u16; 128];
    for (i, u) in "Rave-Rust".encode_utf16().enumerate() {
        if i + 1 < tip.len() {
            tip[i] = u;
        }
    }
    let nid = NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        hwnd: hwnd.0 as isize,
        u_id: TRAY_ICON_ID,
        u_flags: 0x01 | 0x02 | 0x04, // NIF_MESSAGE | NIF_ICON | NIF_TIP
        u_callback_message: WM_TRAY_ICON,
        h_icon: hicon,
        sz_tip: tip,
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: [0; 256],
        u_timeout_or_version: 0,
        sz_info_title: [0; 64],
        dw_info_flags: 0,
        guid_item: [0; 16],
        h_balloon_icon: 0,
    };
    unsafe {
        let _ = Shell_NotifyIconW(0x0000_0000, &nid); // NIM_ADD
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        hwnd: hwnd.0 as isize,
        u_id: TRAY_ICON_ID,
        u_flags: 0,
        u_callback_message: 0,
        h_icon: 0,
        sz_tip: [0; 128],
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: [0; 256],
        u_timeout_or_version: 0,
        sz_info_title: [0; 64],
        dw_info_flags: 0,
        guid_item: [0; 16],
        h_balloon_icon: 0,
    };
    unsafe {
        let _ = Shell_NotifyIconW(0x0000_0002, &nid); // NIM_DELETE
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let show_lbl: Vec<u16> = "Показать Rave-Rust".encode_utf16().chain(Some(0)).collect();
        let exit_lbl: Vec<u16> = "Выход".encode_utf16().chain(Some(0)).collect();
        let _ = AppendMenuW(menu, 0x0000, TRAY_CMD_SHOW, show_lbl.as_ptr());
        let _ = AppendMenuW(menu, 0x0800, 0, std::ptr::null()); // MF_SEPARATOR
        let _ = AppendMenuW(menu, 0x0000, TRAY_CMD_EXIT, exit_lbl.as_ptr());
        let mut pt = PointW { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd.0 as isize);
        let _ = TrackPopupMenu(menu, 0x0002 | 0x0000, pt.x, pt.y, 0, hwnd.0 as isize, std::ptr::null());
        let _ = DestroyMenu(menu);
    }
}

fn parse_semver_tuple(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.').take(3);
    let a = parts.next()?.parse().ok()?;
    let b = parts.next().unwrap_or("0").parse().ok()?;
    let c = parts.next().unwrap_or("0").split('-').next()?.parse().ok()?;
    Some((a, b, c))
}

struct RoomMeta {
    mesh_id: String,
    video_title: Option<String>,
    video_url: Option<String>,
    video_provider: Option<String>,
    video_thumbnail: Option<String>,
    video_duration_ms: u64,
    avatars: HashMap<u64, String>,
}

struct AllMeshesResult {
    req_id: u64,
    invited: Vec<MeshSummary>,
    friends: Vec<MeshSummary>,
    local: Vec<MeshSummary>,
    public: Vec<MeshSummary>,
    public_cursor: Option<String>,
    append: bool,
    error: Option<String>,
}

struct FriendsResult {
    friends: Vec<FriendSummary>,
    requests: Vec<FriendSummary>,
    error: Option<String>,
}

struct ActionToastResult {
    text: String,
    kind: &'static str,
    refresh_friends: bool,
}

struct CreateRoomResult {
    mesh: Result<MeshSummary, String>,
}

struct UserSearchResult {
    req_id: u64,
    items: Vec<FriendSummary>,
    error: Option<String>,
}

struct YtSearchResult {
    req_id: u64,
    items: Vec<YouTubeSearchItem>,
    error: Option<String>,
}

struct DmEventResult {
    payload: Value,
}

struct ShellState {
    hwnd: HWND,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    wv_env: Option<ICoreWebView2Environment>,
    auth: AuthController,
    auth_seq: u64,
    room: Option<RaveRoomBackend>,
    room_meta: Option<RoomMeta>,
    last_room_ver: u64,
    last_room_active: bool,
    last_time_sec: u64,
    last_time_push: Instant,
    mesh_rx: Option<Receiver<AllMeshesResult>>,
    friends_rx: Option<Receiver<FriendsResult>>,
    user_search_rx: Option<Receiver<UserSearchResult>>,
    user_search_req_id: u64,
    yt_search_rx: Option<Receiver<YtSearchResult>>,
    yt_search_req_id: u64,
    create_room_rx: Option<Receiver<CreateRoomResult>>,
    dm_rx: Vec<Receiver<DmEventResult>>,
    action_rx: Vec<Receiver<ActionToastResult>>,
    mesh_req_id: u64,
    acrylic_enabled: bool,
    minimize_to_tray: bool,
    ipc_rx: Receiver<String>,
    ipc_tx: Sender<String>,
    cmd_buf: Vec<String>,
    pending_mesh_link: Option<String>,
    initialized: bool,
}

thread_local! {
    static SHELL: RefCell<Option<ShellState>> = const { RefCell::new(None) };
}

fn ui_base_dir() -> Result<std::path::PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA not set".to_string())?
        .join("Rave-Rust");
    Ok(base)
}

fn write_if_changed(path: &Path, content: &str) -> Result<(), String> {
    if let Ok(existing) = fs::read_to_string(path) {
        if existing == content {
            return Ok(());
        }
    }
    fs::write(path, content).map_err(|e| format!("write {}: {e}", path.display()))
}

fn write_bytes_if_changed(path: &Path, content: &[u8]) -> Result<(), String> {
    if let Ok(existing) = fs::read(path) {
        if existing == content {
            return Ok(());
        }
    }
    fs::write(path, content).map_err(|e| format!("write {}: {e}", path.display()))
}

fn materialize_ui_assets(base: &Path) -> Result<std::path::PathBuf, String> {
    let ui_dir = base.join("ui");
    let assets_dir = ui_dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("create ui/assets dir: {e}"))?;
    write_if_changed(&ui_dir.join("index.html"), INDEX_HTML)?;
    write_if_changed(&ui_dir.join("styles.css"), STYLES_CSS)?;
    write_if_changed(&ui_dir.join("app.js"), APP_JS)?;
    write_bytes_if_changed(&assets_dir.join("twemoji-flags.woff2"), FLAGS_WOFF2)?;
    write_bytes_if_changed(&assets_dir.join("typing.webp"), TYPING_WEBP)?;
    write_bytes_if_changed(&assets_dir.join("bokeh.mp4"), BOKEH_MP4)?;
    Ok(ui_dir)
}

fn push_event(wv: &ICoreWebView2, evt: &Value) {
    let payload = HSTRING::from(evt.to_string());
    unsafe {
        let _ = wv.PostWebMessageAsJson(PCWSTR(payload.as_ptr()));
    }
}

fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    if text.is_empty() || text.len() > 14_000 {
        return false;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            return false;
        };
        let dst = GlobalLock(mem) as *mut u16;
        if dst.is_null() {
            let _ = windows::Win32::Foundation::GlobalFree(Some(mem));
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        let _ = GlobalUnlock(mem);
        if OpenClipboard(Some(hwnd)).is_err() {
            let _ = windows::Win32::Foundation::GlobalFree(Some(mem));
            return false;
        }
        let ok = EmptyClipboard().is_ok()
            && SetClipboardData(
                CF_UNICODETEXT_FMT,
                Some(windows::Win32::Foundation::HANDLE(mem.0)),
            )
            .is_ok();
        let _ = CloseClipboard();
        if !ok {
            let _ = windows::Win32::Foundation::GlobalFree(Some(mem));
        }
        ok
    }
}

fn auth_event(auth: &AuthController) -> (u64, Value) {
    let snap = auth.snapshot();
    let pending = matches!(
        snap.status,
        AuthStatus::Working(_) | AuthStatus::PendingEmail { .. } | AuthStatus::PendingBrowser { .. }
    );
    let challenge_url = match &snap.status {
        AuthStatus::Challenge(c) => Some(c.url.clone()),
        _ => None,
    };
    let session_json = snap.session.as_ref().map(|s| {
        json!({
            "name": s.name,
            "handle": s.handle,
            "avatar": s.avatar,
            "userId": s.user_id,
            "provider": s.provider,
            "email": s.email,
            "country": s.country,
            "isAgeVerified": s.is_age_verified,
        })
    });
    let evt = json!({
        "type": "auth",
        "signedIn": snap.session.is_some(),
        "pending": pending,
        "notice": snap.notice,
        "challengeUrl": challenge_url,
        "session": session_json,
    });
    (snap.seq, evt)
}

fn handle_ipc(st: &mut ShellState, raw: &str) {
    let Ok(msg) = serde_json::from_str::<Value>(raw) else {
        return;
    };
    let cmd = msg.get("cmd").and_then(|x| x.as_str()).unwrap_or("");
    match cmd {
        "init" => {
            st.initialized = true;
            st.auth_seq = 0;
            if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({
                        "type": "env",
                        "acrylic": st.acrylic_enabled,
                        "autostart": is_windows_autostart_enabled(),
                    }),
                );
            }
            sync_auth(st, true);
            sync_room(st, true);
            // Sync real Rave profile avatar/display fields (replaces initial Google OAuth photo).
            if let Some(session) = st.auth.snapshot().session {
                if let Some(my_uid) = session.user_id {
                    let auth_client = st.auth.client();
                    let (tx, rx) = mpsc::channel();
                    st.dm_rx.push(rx);
                    thread::spawn(move || {
                        if let Ok(profile) = RaveApi::new(auth_client).get_profile(&session, my_uid) {
                            let prof = profile.get("profile").unwrap_or(&profile);
                            let avatar = crate::rave_api::pick_avatar(prof)
                                .or_else(|| crate::rave_api::pick_avatar(&profile))
                                .unwrap_or_default();
                            let name = prof
                                .get("displayName")
                                .or_else(|| prof.get("name"))
                                .or_else(|| profile.get("displayName"))
                                .or_else(|| profile.get("name"))
                                .and_then(|x| x.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("")
                                .to_owned();
                            let handle = prof
                                .get("handle")
                                .or_else(|| profile.get("handle"))
                                .and_then(|x| x.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("")
                                .to_owned();
                            let payload = json!({
                                "type": "selfProfileSynced",
                                "avatar": avatar,
                                "name": name,
                                "handle": handle,
                            });
                            let _ = tx.send(DmEventResult { payload });
                        }
                    });
                }
            }
            if let Some(link) = st.pending_mesh_link.take() {
                if let Some(wv) = &st.webview {
                    push_event(wv, &json!({ "type": "openMeshLink", "link": link }));
                }
            }
        }
        "win_min" => unsafe {
            if st.minimize_to_tray {
                set_webview_memory_low(st.webview.as_ref(), true);
                let _ = ShowWindow(
                    st.hwnd,
                    windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD(SW_HIDE_CMD),
                );
            } else {
                let _ = ShowWindow(st.hwnd, SW_MINIMIZE);
            }
        },
        "set_minimize_tray" => {
            st.minimize_to_tray = msg.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
        }
        "set_topmost" => {
            let on = msg.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
            set_window_topmost(st.hwnd, on);
        }
        "notify_tray" => {
            let title = msg.get("title").and_then(|x| x.as_str()).unwrap_or("Rave-Rust");
            let body = msg.get("body").and_then(|x| x.as_str()).unwrap_or("");
            if !body.is_empty() {
                show_tray_balloon(st.hwnd, title, body);
            }
        }
        "set_autostart" => {
            let enabled = msg.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
            match set_windows_autostart(enabled) {
                Ok(()) => toast(st, if enabled { "Автозапуск с Windows включён" } else { "Автозапуск выключен" }, "ok"),
                Err(e) => toast(st, &e, "err"),
            }
        }
        "download_update" => {
            let url = msg
                .get("url")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if !url.starts_with("https://github.com/hatetilldeath/Rave-Rust/releases/download/") {
                toast(st, "Недопустимая ссылка обновления", "err");
                return;
            }
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                use crate::rave_auth::{HttpTransport, WinHttpTransport};
                use std::io::Write;
                let ua = format!("Rave-Rust/{}", env!("CARGO_PKG_VERSION"));
                let payload = match WinHttpTransport.request("GET", &url, &[("User-Agent", ua.as_str())], &[], 30_000) {
                    Ok(resp) if resp.status >= 200 && resp.status < 300 && resp.body.len() > 100_000 && resp.body.starts_with(b"MZ") => {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let dst = std::env::temp_dir().join(format!("Rave-Rust-Setup-{}-{ts}.exe", std::process::id()));
                        let wrote = fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&dst)
                            .and_then(|mut f| f.write_all(&resp.body));
                        match wrote {
                            Ok(()) => {
                                let _ = std::process::Command::new(&dst).spawn();
                                json!({ "type": "updateDownloaded", "ok": true, "message": "Установщик загружен и запущен" })
                            }
                            Err(e) => {
                                let _ = fs::remove_file(&dst);
                                json!({ "type": "updateDownloaded", "ok": false, "message": format!("Ошибка записи: {e}") })
                            }
                        }
                    }
                    _ => json!({ "type": "updateDownloaded", "ok": false, "message": "Откройте релиз в браузере для скачивания", "fallbackUrl": "https://github.com/hatetilldeath/Rave-Rust/releases" }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "check_updates" => {
            let silent = msg.get("silent").and_then(|x| x.as_bool()).unwrap_or(false);
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                use crate::rave_auth::{HttpTransport, WinHttpTransport};
                let current = env!("CARGO_PKG_VERSION");
                let ua = format!("Rave-Rust/{current}");
                let releases_url = "https://github.com/hatetilldeath/Rave-Rust/releases";
                let payload = match WinHttpTransport.request(
                    "GET",
                    "https://api.github.com/repos/hatetilldeath/Rave-Rust/releases/latest",
                    &[
                        ("User-Agent", ua.as_str()),
                        ("Accept", "application/vnd.github+json"),
                    ],
                    &[],
                    8_000,
                ) {
                    Ok(resp) if resp.status >= 200 && resp.status < 300 => {
                        let parsed = serde_json::from_slice::<Value>(&resp.body).ok();
                        let tag = parsed
                            .as_ref()
                            .and_then(|v| v.get("tag_name"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_owned();
                        let notes: String = parsed
                            .as_ref()
                            .and_then(|v| v.get("body"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .trim()
                            .chars()
                            .take(600)
                            .collect();
                        let html_url = parsed
                            .as_ref()
                            .and_then(|v| v.get("html_url"))
                            .and_then(|x| x.as_str())
                            .unwrap_or(releases_url)
                            .to_owned();
                        let download_url = parsed
                            .as_ref()
                            .and_then(|v| v.get("assets"))
                            .and_then(|x| x.as_array())
                            .and_then(|arr| {
                                arr.iter().find_map(|a| {
                                    let name = a.get("name")?.as_str()?;
                                    if name.eq_ignore_ascii_case("Rave-Rust-Setup.exe") {
                                        a.get("browser_download_url")?.as_str().map(ToOwned::to_owned)
                                    } else {
                                        None
                                    }
                                })
                            })
                            .unwrap_or_default();
                        match (parse_semver_tuple(&tag), parse_semver_tuple(current)) {
                            (Some(latest), Some(cur)) if latest > cur => json!({
                                "type": "updateCheck",
                                "status": "available",
                                "silent": silent,
                                "currentVersion": format!("v{current}"),
                                "latestTag": tag,
                                "notes": notes,
                                "url": html_url,
                                "downloadUrl": download_url,
                                "message": format!("Доступна новая версия {tag}"),
                            }),
                            (Some(_), Some(_)) => json!({
                                "type": "updateCheck",
                                "status": "upToDate",
                                "silent": silent,
                                "currentVersion": format!("v{current}"),
                                "latestTag": tag,
                                "url": html_url,
                                "message": format!("Установлена актуальная версия v{current}"),
                            }),
                            _ => json!({
                                "type": "updateCheck",
                                "status": "error",
                                "silent": silent,
                                "latestTag": "",
                                "url": releases_url,
                                "message": "Не удалось распознать версию релиза",
                            }),
                        }
                    }
                    Ok(resp) if resp.status == 404 => json!({
                        "type": "updateCheck",
                        "status": "private",
                        "silent": silent,
                        "latestTag": "",
                        "url": releases_url,
                        "message": "Репозиторий приватный — откройте GitHub Releases в браузере",
                    }),
                    Ok(resp) => json!({
                        "type": "updateCheck",
                        "status": "error",
                        "silent": silent,
                        "latestTag": "",
                        "url": releases_url,
                        "message": format!("Ошибка GitHub API (HTTP {})", resp.status),
                    }),
                    Err(e) => json!({
                        "type": "updateCheck",
                        "status": "error",
                        "silent": silent,
                        "latestTag": "",
                        "url": releases_url,
                        "message": format!("Сеть недоступна: {e}"),
                    }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "win_max" => unsafe {
            let zoomed = IsZoomed(st.hwnd).as_bool();
            let _ = ShowWindow(st.hwnd, if zoomed { SW_RESTORE } else { SW_MAXIMIZE });
        },
        "win_close" => unsafe {
            let _ = SendMessageW(st.hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
        },
        "win_drag" => unsafe {
            let _ = ReleaseCapture();
            let _ = SendMessageW(
                st.hwnd,
                WM_NCLBUTTONDOWN,
                Some(WPARAM(HTCAPTION as usize)),
                Some(LPARAM(0)),
            );
        },
        "auth_email" => {
            let email = msg.get("email").and_then(|x| x.as_str()).unwrap_or("");
            if let Err(e) = st.auth.start_email_login(email) {
                toast(st, &e, "err");
            }
            sync_auth(st, true);
        }
        "auth_google" => {
            if let Err(e) = st.auth.start_browser_login("google", gui::open_official) {
                toast(st, &e, "err");
            }
            sync_auth(st, true);
        }
        "auth_facebook" => {
            if let Err(e) = st.auth.start_browser_login("facebook", gui::open_official) {
                toast(st, &e, "err");
            }
            sync_auth(st, true);
        }
        "auth_cancel" => {
            st.auth.cancel_pending();
            sync_auth(st, true);
        }
        "auth_check" => {
            st.auth.verify_saved_in_background();
            sync_auth(st, true);
        }
        "auth_open_challenge" => {
            if let Some(url) = msg.get("url").and_then(|x| x.as_str()) {
                if let Err(e) = gui::open_official(url) {
                    toast(st, &e, "err");
                }
            }
        }
        "auth_logout" => {
            st.room = None;
            st.room_meta = None;
            st.mesh_rx = None;
            st.friends_rx = None;
            st.user_search_rx = None;
            st.yt_search_rx = None;
            st.create_room_rx = None;
            st.dm_rx.clear();
            st.action_rx.clear();
            st.auth.clear_dm_cache();
            st.mesh_req_id = st.mesh_req_id.wrapping_add(1);
            st.auth.logout();
            sync_room(st, true);
            sync_auth(st, true);
        }
        "list_all_meshes" | "list_meshes" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            st.mesh_req_id = req_id;
            let Some(session) = st.auth.snapshot().session else {
                st.mesh_rx = None;
                if let Some(wv) = &st.webview {
                    push_event(
                        wv,
                        &json!({
                            "type": "meshesAll",
                            "reqId": req_id,
                            "invited": [],
                            "friends": [],
                            "local": [],
                            "public": [],
                            "error": "Сначала войдите в аккаунт Rave.",
                        }),
                    );
                }
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.mesh_rx = Some(rx);
            thread::spawn(move || {
                let mut invited = vec![];
                let mut friends = vec![];
                let mut local = vec![];
                let mut public = vec![];
                let mut public_cursor = None;
                let mut errs = vec![];

                let h_inv = {
                    let c = auth_client.clone();
                    let s = session.clone();
                    thread::spawn(move || RaveApi::new(c).list_meshes(&s, MeshListKind::Invited, 12))
                };
                let h_fri = {
                    let c = auth_client.clone();
                    let s = session.clone();
                    thread::spawn(move || RaveApi::new(c).list_meshes(&s, MeshListKind::Friends, 12))
                };
                let h_loc = {
                    let c = auth_client.clone();
                    let s = session.clone();
                    thread::spawn(move || RaveApi::new(c).list_meshes(&s, MeshListKind::Local, 12))
                };
                let h_pub = {
                    let c = auth_client;
                    let s = session;
                    thread::spawn(move || {
                        RaveApi::new(c).list_meshes_page(&s, MeshListKind::Public, 24, None)
                    })
                };

                match h_inv.join() {
                    Ok(Ok(v)) => invited = v,
                    Ok(Err(e)) => errs.push(e),
                    Err(_) => {}
                }
                match h_fri.join() {
                    Ok(Ok(v)) => friends = v,
                    Ok(Err(e)) => errs.push(e),
                    Err(_) => {}
                }
                match h_loc.join() {
                    Ok(Ok(v)) => local = v,
                    Ok(Err(e)) => errs.push(e),
                    Err(_) => {}
                }
                match h_pub.join() {
                    Ok(Ok((v, cur))) => {
                        public = v;
                        public_cursor = cur;
                    }
                    Ok(Err(e)) => errs.push(e),
                    Err(_) => {}
                }
                let error = if invited.is_empty()
                    && friends.is_empty()
                    && local.is_empty()
                    && public.is_empty()
                    && !errs.is_empty()
                {
                    Some(errs.join(" · "))
                } else {
                    None
                };
                let _ = tx.send(AllMeshesResult {
                    req_id,
                    invited,
                    friends,
                    local,
                    public,
                    public_cursor,
                    append: false,
                    error,
                });
            });
        }
        "load_more_public" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            let cursor = msg
                .get("cursor")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let Some(cursor) = cursor else { return };
            let Some(session) = st.auth.snapshot().session else {
                return;
            };
            st.mesh_req_id = req_id;
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.mesh_rx = Some(rx);
            thread::spawn(move || {
                let res = match RaveApi::new(auth_client).list_meshes_page(
                    &session,
                    MeshListKind::Public,
                    24,
                    Some(&cursor),
                ) {
                    Ok((items, next)) => AllMeshesResult {
                        req_id,
                        invited: vec![],
                        friends: vec![],
                        local: vec![],
                        public: items,
                        public_cursor: next,
                        append: true,
                        error: None,
                    },
                    Err(e) => AllMeshesResult {
                        req_id,
                        invited: vec![],
                        friends: vec![],
                        local: vec![],
                        public: vec![],
                        public_cursor: None,
                        append: true,
                        error: Some(e),
                    },
                };
                let _ = tx.send(res);
            });
        }
        "search_meshes" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            let query = msg
                .get("query")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if query.is_empty() {
                return;
            }
            let Some(session) = st.auth.snapshot().session else {
                return;
            };
            st.mesh_req_id = req_id;
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.mesh_rx = Some(rx);
            thread::spawn(move || {
                let res = match RaveApi::new(auth_client).search_meshes(&session, &query, 24) {
                    Ok((invited, friends, local, public)) => AllMeshesResult {
                        req_id,
                        invited,
                        friends,
                        local,
                        public,
                        public_cursor: None,
                        append: false,
                        error: None,
                    },
                    Err(e) => AllMeshesResult {
                        req_id,
                        invited: vec![],
                        friends: vec![],
                        local: vec![],
                        public: vec![],
                        public_cursor: None,
                        append: false,
                        error: Some(e),
                    },
                };
                let _ = tx.send(res);
            });
        }
        "typing" => {
            let active = msg.get("active").and_then(|x| x.as_bool()).unwrap_or(false);
            if let Some(room) = &st.room {
                room.send_typing(active);
            }
        }
        "list_friends" => {
            let Some(session) = st.auth.snapshot().session else {
                if let Some(wv) = &st.webview {
                    push_event(
                        wv,
                        &json!({
                            "type": "friends",
                            "items": [],
                            "requests": [],
                            "error": "Сначала войдите в аккаунт Rave.",
                        }),
                    );
                }
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.friends_rx = Some(rx);
            thread::spawn(move || {
                let h_friends = {
                    let c = auth_client.clone();
                    let s = session.clone();
                    thread::spawn(move || RaveApi::new(c).list_friends(&s, 100))
                };
                let h_reqs = {
                    let c = auth_client;
                    let s = session;
                    thread::spawn(move || RaveApi::new(c).list_friend_requests(&s))
                };
                let (friends, error) = match h_friends.join() {
                    Ok(Ok(v)) => (v, None),
                    Ok(Err(e)) => (vec![], Some(e)),
                    Err(_) => (vec![], Some("Ошибка загрузки списка друзей.".into())),
                };
                let requests = match h_reqs.join() {
                    Ok(Ok(v)) => v,
                    _ => vec![],
                };
                let _ = tx.send(FriendsResult {
                    friends,
                    requests,
                    error,
                });
            });
        }
        "friend_action" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            let action = msg.get("action").and_then(|x| x.as_str()).unwrap_or("");
            if user_id == 0 || !matches!(action, "accept" | "decline") {
                return;
            }
            let accept = action == "accept";
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let res = RaveApi::new(auth_client).update_friendship(&session, user_id, accept);
                let out = match res {
                    Ok(()) => ActionToastResult {
                        text: if accept {
                            "Заявка в друзья принята".into()
                        } else {
                            "Заявка отклонена".into()
                        },
                        kind: "ok",
                        refresh_friends: true,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось обновить заявку: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "search_users" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            let query = msg
                .get("query")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            st.user_search_req_id = req_id;
            if query.chars().count() < 2 {
                st.user_search_rx = None;
                if let Some(wv) = &st.webview {
                    push_event(
                        wv,
                        &json!({ "type": "userSearch", "reqId": req_id, "items": [], "error": null }),
                    );
                }
                return;
            }
            let Some(session) = st.auth.snapshot().session else {
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.user_search_rx = Some(rx);
            thread::spawn(move || {
                let res = match RaveApi::new(auth_client).search_users(&session, &query) {
                    Ok(items) => UserSearchResult {
                        req_id,
                        items,
                        error: None,
                    },
                    Err(e) => UserSearchResult {
                        req_id,
                        items: vec![],
                        error: Some(e),
                    },
                };
                let _ = tx.send(res);
            });
        }
        "request_friend" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 {
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let res = RaveApi::new(auth_client).request_friendship(&session, user_id);
                let out = match res {
                    Ok(()) => ActionToastResult {
                        text: "Заявка в друзья отправлена".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось отправить заявку: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "create_youtube_room" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let raw_url = msg
                .get("url")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if raw_url.is_empty() {
                toast(st, "Вставьте ссылку на видео YouTube.", "err");
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.create_room_rx = Some(rx);
            thread::spawn(move || {
                let mesh = RaveApi::new(auth_client).create_youtube_mesh(&session, &raw_url);
                let _ = tx.send(CreateRoomResult { mesh });
            });
        }
        "create_provider_room" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let provider = msg
                .get("provider")
                .and_then(|x| x.as_str())
                .unwrap_or("web")
                .trim()
                .to_owned();
            let raw_url = msg
                .get("url")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if raw_url.is_empty() {
                toast(st, "Вставьте ссылку на видео или откройте поиск.", "err");
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.create_room_rx = Some(rx);
            thread::spawn(move || {
                let mesh =
                    RaveApi::new(auth_client).create_provider_mesh(&session, &provider, &raw_url);
                let _ = tx.send(CreateRoomResult { mesh });
            });
        }
        "open_provider_picker" => {
            let provider = msg
                .get("provider")
                .and_then(|x| x.as_str())
                .unwrap_or("web")
                .trim()
                .to_owned();
            let title = msg
                .get("title")
                .and_then(|x| x.as_str())
                .unwrap_or("Браузер")
                .trim()
                .to_owned();
            let url = msg
                .get("url")
                .and_then(|x| x.as_str())
                .unwrap_or("https://www.google.com")
                .trim()
                .to_owned();
            let Some(env) = st.wv_env.clone() else {
                toast(st, "Браузер ещё инициализируется…", "info");
                return;
            };
            match rave_picker::open_inline(st.hwnd, &env, &provider, &url) {
                Ok(final_url) => {
                    apply_split_bounds(st);
                    if let Some(wv) = &st.webview {
                        push_event(
                            wv,
                            &json!({
                                "type": "pickerOpened",
                                "provider": provider,
                                "title": title,
                                "url": final_url,
                            }),
                        );
                    }
                }
                Err(e) => toast(st, &format!("Не удалось открыть страницу: {e}"), "err"),
            }
        }
        "close_provider_picker" => {
            rave_picker::hide_inline();
            apply_split_bounds(st);
            if let Some(wv) = &st.webview {
                push_event(wv, &json!({ "type": "pickerClosed" }));
            }
        }
        "picker_nav" => {
            let action = msg.get("action").and_then(|x| x.as_str()).unwrap_or("");
            match action {
                "back" => rave_picker::go_back(),
                "fwd" => rave_picker::go_forward(),
                "reload" => rave_picker::reload(),
                "go" => {
                    let target = msg.get("url").and_then(|x| x.as_str()).unwrap_or("");
                    if let Some(final_url) = rave_picker::navigate(target) {
                        if let Some(wv) = &st.webview {
                            push_event(wv, &json!({ "type": "pickerUrl", "url": final_url }));
                        }
                    }
                }
                _ => {}
            }
        }
        "picker_use_current" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let Some((prov, url)) = rave_picker::current_selection() else {
                return;
            };
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                toast(st, "Откройте страницу с видео (http/https).", "err");
                return;
            }
            rave_picker::hide_inline();
            apply_split_bounds(st);
            if let Some(wv) = &st.webview {
                push_event(wv, &json!({ "type": "pickerClosed" }));
            }
            toast(st, "Создаём комнату…", "info");
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.create_room_rx = Some(rx);
            thread::spawn(move || {
                let mesh = RaveApi::new(auth_client).create_provider_mesh(&session, &prov, &url);
                let _ = tx.send(CreateRoomResult { mesh });
            });
        }
        "search_youtube" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            let query = msg
                .get("query")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            st.yt_search_req_id = req_id;
            if query.chars().count() < 2 {
                st.yt_search_rx = None;
                if let Some(wv) = &st.webview {
                    push_event(
                        wv,
                        &json!({ "type": "ytSearch", "reqId": req_id, "items": [], "error": null }),
                    );
                }
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.yt_search_rx = Some(rx);
            thread::spawn(move || {
                let res = match RaveApi::new(auth_client).search_youtube(&query, 8) {
                    Ok(items) => YtSearchResult {
                        req_id,
                        items,
                        error: None,
                    },
                    Err(e) => YtSearchResult {
                        req_id,
                        items: vec![],
                        error: Some(e),
                    },
                };
                let _ = tx.send(res);
            });
        }
        "update_profile" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let name = msg
                .get("name")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let handle = msg
                .get("handle")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().trim_start_matches('@'))
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            if name.is_none() && handle.is_none() {
                toast(st, "Укажите имя или хэндл.", "err");
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let res = RaveApi::new(auth_client).update_display_profile(
                    &session,
                    name.as_deref(),
                    handle.as_deref(),
                );
                let payload = match res {
                    Ok(()) => json!({
                        "type": "profileUpdated",
                        "ok": true,
                        "name": name,
                        "handle": handle,
                    }),
                    Err(e) => json!({
                        "type": "profileUpdated",
                        "ok": false,
                        "error": e,
                    }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "set_hide_mature" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let hide_mature = msg
                .get("hideMature")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let res = RaveApi::new(auth_client).set_hide_mature(&session, hide_mature);
                let payload = match res {
                    Ok(()) => json!({
                        "type": "maturityUpdated",
                        "ok": true,
                        "hideMature": hide_mature,
                    }),
                    Err(e) => json!({
                        "type": "maturityUpdated",
                        "ok": false,
                        "hideMature": hide_mature,
                        "error": e,
                    }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "set_hide_location" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let hide_location = msg
                .get("hideLocation")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).set_hide_location(&session, hide_location) {
                    Ok(()) => ActionToastResult {
                        text: if hide_location {
                            "Местоположение скрыто".into()
                        } else {
                            "Местоположение отображается".into()
                        },
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось изменить настройку: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "delete_history" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let hid = msg.get("id").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if hid.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).delete_history_item(&session, &hid) {
                    Ok(()) => ActionToastResult {
                        text: "Запись удалена из истории".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось удалить из истории: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "clear_history" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let ids: Vec<String> = msg
                .get("ids")
                .and_then(|x| x.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                        .take(100)
                        .collect()
                })
                .unwrap_or_default();
            if ids.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let api = RaveApi::new(auth_client);
                let mut ok_count = 0usize;
                let mut err_count = 0usize;
                for hid in &ids {
                    match api.delete_history_item(&session, hid) {
                        Ok(()) => ok_count += 1,
                        Err(_) => err_count += 1,
                    }
                }
                let out = if err_count == 0 {
                    ActionToastResult {
                        text: format!("История очищена ({ok_count})"),
                        kind: "ok",
                        refresh_friends: false,
                    }
                } else {
                    ActionToastResult {
                        text: format!("Удалено {ok_count}, ошибок {err_count}"),
                        kind: if ok_count > 0 { "info" } else { "err" },
                        refresh_friends: false,
                    }
                };
                let _ = tx.send(out);
            });
        }
        "list_blocked" => {
            let Some(session) = st.auth.snapshot().session else {
                if let Some(wv) = &st.webview {
                    push_event(wv, &json!({ "type": "blocked", "items": [], "error": null }));
                }
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).list_blocked(&session) {
                    Ok(items) => json!({ "type": "blocked", "items": items, "error": null }),
                    Err(e) => json!({ "type": "blocked", "items": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "block_user" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let uid = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if uid == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).block_user(&session, uid) {
                    Ok(()) => ActionToastResult {
                        text: "Пользователь заблокирован".into(),
                        kind: "ok",
                        refresh_friends: true,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось заблокировать: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "upload_avatar" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let mime = msg.get("mime").and_then(|x| x.as_str()).unwrap_or("").to_owned();
            let b64 = msg.get("data").and_then(|x| x.as_str()).unwrap_or("");
            let aspect = msg.get("aspectRatio").and_then(|x| x.as_str()).unwrap_or("1").to_owned();
            use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
            let Ok(bytes) = B64.decode(b64) else {
                toast(st, "Некорректные данные изображения.", "err");
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).upload_avatar(&session, &mime, &bytes, &aspect) {
                    Ok(url) => json!({ "type": "avatarUpdated", "ok": true, "url": url }),
                    Err(e) => json!({ "type": "avatarUpdated", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "get_profile" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let uid = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if uid == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).get_profile(&session, uid) {
                    Ok(profile) => json!({ "type": "profileData", "ok": true, "userId": uid, "profile": profile }),
                    Err(e) => json!({ "type": "profileData", "ok": false, "userId": uid, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "unblock_user" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let uid = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if uid == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).unblock_user(&session, uid) {
                    Ok(()) => json!({ "type": "unblocked", "ok": true, "userId": uid }),
                    Err(e) => json!({ "type": "unblocked", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "like_skip" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(meta) = st.room_meta.as_ref() else { return };
            let mesh_id = meta.mesh_id.clone();
            let url = msg
                .get("url")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| meta.video_url.clone())
                .unwrap_or_default();
            if url.is_empty() { return }
            let like = msg.get("like").and_then(|x| x.as_bool()).unwrap_or(true);
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).send_like_skip(&session, &mesh_id, &url, like) {
                    Ok(()) => ActionToastResult {
                        text: if like { "Видео добавлено в «Нравится»" } else { "Голос за пропуск отправлен" }.into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось отправить оценку: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "switch_room_video" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let raw_url = msg.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if raw_url.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).switch_mesh_youtube(&session, &mesh_id, &raw_url) {
                    Ok((url, title, thumb)) => json!({
                        "type": "roomVideoSwitched",
                        "ok": true,
                        "meshId": mesh_id,
                        "url": url,
                        "title": title,
                        "thumb": thumb,
                    }),
                    Err(e) => json!({ "type": "roomVideoSwitched", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "queue_room_video" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let raw_url = msg.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if raw_url.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).append_youtube_to_queue(&session, &mesh_id, &raw_url) {
                    Ok(title) => ActionToastResult {
                        text: format!("Добавлено в очередь: {title}"),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось добавить в очередь: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "list_history" => {
            let Some(session) = st.auth.snapshot().session else {
                if let Some(wv) = &st.webview {
                    push_event(
                        wv,
                        &json!({ "type": "history", "items": [], "error": "Сначала войдите в аккаунт Rave." }),
                    );
                }
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).list_history(&session) {
                    Ok(items) => json!({ "type": "history", "items": items, "error": null }),
                    Err(e) => json!({ "type": "history", "items": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "check_age_verification" => {
            let Some(session) = st.auth.snapshot().session else {
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).get_age_verification_status(&session) {
                    Ok((verified, status)) => json!({
                        "type": "ageVerification",
                        "verified": verified,
                        "status": status,
                    }),
                    Err(e) => json!({
                        "type": "ageVerification",
                        "verified": false,
                        "status": "",
                        "error": e,
                    }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "unfriend" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 {
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).unfriend_user(&session, user_id) {
                    Ok(()) => ActionToastResult {
                        text: "Пользователь удалён из друзей".into(),
                        kind: "ok",
                        refresh_friends: true,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось удалить из друзей: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "transfer_leadership" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).transfer_leadership(&session, &mesh_id, user_id) {
                    Ok(()) => ActionToastResult {
                        text: "Права лидера переданы".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось передать лидерство: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "kick_user" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).kick_from_mesh(&session, &mesh_id, user_id) {
                    Ok(()) => ActionToastResult {
                        text: "Участник исключён".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось исключить: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "mute_user" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            let mute = msg.get("mute").and_then(|x| x.as_bool()).unwrap_or(true);
            if user_id == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).set_user_muted(&session, &mesh_id, user_id, mute) {
                    Ok(()) => ActionToastResult {
                        text: if mute { "Микрофон участника заглушён" } else { "Микрофон участника включён" }.into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Ошибка модерации: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "cast_vote" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let url = msg.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if url.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).cast_vote(&session, &mesh_id, &url) {
                    Ok(()) => ActionToastResult {
                        text: "Голос отправлен".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Ошибка голосования: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "clear_vote" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).clear_vote(&session, &mesh_id) {
                    Ok(()) => ActionToastResult {
                        text: "Голоса сброшены".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Ошибка сброса голосов: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "report_abuse" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            let reason = msg.get("reason").and_then(|x| x.as_str()).unwrap_or("spam").to_owned();
            if user_id == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).report_abuse(&session, user_id, &reason) {
                    Ok(()) => ActionToastResult {
                        text: "Жалоба отправлена".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось отправить жалобу: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "update_room_settings" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else { return };
            let is_public = msg.get("isPublic").and_then(|x| x.as_bool()).unwrap_or(true);
            let is_friend = msg.get("isFriend").and_then(|x| x.as_bool()).unwrap_or(true);
            let is_local = msg.get("isLocal").and_then(|x| x.as_bool()).unwrap_or(false);
            let play_mode = msg
                .get("playMode")
                .and_then(|x| x.as_str())
                .filter(|s| matches!(*s, "LEADER" | "VOTE" | "AUTOPLAY" | "QUICKPLAY"))
                .unwrap_or("LEADER")
                .to_owned();
            let voip_mode = msg
                .get("voipMode")
                .and_then(|x| x.as_str())
                .filter(|s| matches!(*s, "ALL" | "LEADER"))
                .unwrap_or("ALL")
                .to_owned();
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).update_mesh_settings(
                    &session,
                    &mesh_id,
                    is_public,
                    is_friend,
                    is_local,
                    &play_mode,
                    &voip_mode,
                ) {
                    Ok(()) => ActionToastResult {
                        text: "Настройки комнаты сохранены".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось сохранить настройки: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "list_dm_threads" => {
            let Some(session) = st.auth.snapshot().session else {
                if let Some(wv) = &st.webview {
                    push_event(wv, &json!({ "type": "dmThreads", "items": [], "error": "Сначала войдите в аккаунт." }));
                }
                return;
            };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).list_dm_threads(&session) {
                    Ok(items) => json!({ "type": "dmThreads", "items": items, "error": null }),
                    Err(e) => json!({ "type": "dmThreads", "items": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "open_dm" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let api = RaveApi::new(auth_client);
                let payload = match api.open_dm_thread(&session, user_id) {
                    Ok(thr) => {
                        let msgs: Vec<DmMessage> = api.get_dm_messages(&session, &thr.thread_id).unwrap_or_default();
                        json!({ "type": "dmOpened", "thread": thr, "messages": msgs, "error": null })
                    }
                    Err(e) => json!({ "type": "dmOpened", "thread": null, "messages": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "load_dm_messages" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let tid = msg.get("threadId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if tid.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).get_dm_messages(&session, &tid) {
                    Ok(msgs) => json!({ "type": "dmMessages", "threadId": tid, "messages": msgs, "error": null }),
                    Err(e) => json!({ "type": "dmMessages", "threadId": tid, "messages": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "delete_dm_message" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let tid = msg.get("threadId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let mid = msg.get("messageId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if tid.is_empty() || mid.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).delete_dm_message(&session, &tid, &mid) {
                    Ok(()) => json!({ "type": "dmDeleted", "ok": true, "threadId": tid, "messageId": mid }),
                    Err(e) => json!({ "type": "dmDeleted", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "dm_read_receipt" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let tid = msg.get("threadId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let mid = msg.get("messageId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if tid.is_empty() || mid.is_empty() { return }
            let auth_client = st.auth.client();
            thread::spawn(move || {
                let _ = RaveApi::new(auth_client).send_dm_read_receipt(&session, &tid, &mid);
            });
        }
        "list_likes" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).list_likes(&session) {
                    Ok(items) => json!({ "type": "likes", "items": items, "error": null }),
                    Err(e) => json!({ "type": "likes", "items": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "delete_like" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let lid = msg.get("likeId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if lid.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).delete_like(&session, &lid) {
                    Ok(()) => json!({ "type": "likeDeleted", "ok": true, "likeId": lid }),
                    Err(e) => json!({ "type": "likeDeleted", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "list_recents" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).list_recents(&session) {
                    Ok(items) => json!({ "type": "recents", "items": items, "error": null }),
                    Err(e) => json!({ "type": "recents", "items": [], "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "update_bio" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let bio = msg.get("bio").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).update_profile_bio(&session, &bio) {
                    Ok(()) => ActionToastResult {
                        text: "Описание профиля обновлено".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Ошибка обновления bio: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "update_profile_privacy" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let section = msg.get("section").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let privacy = msg.get("privacy").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if section.is_empty() || privacy.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let out = match RaveApi::new(auth_client).update_profile_privacy(&session, &section, &privacy) {
                    Ok(()) => ActionToastResult {
                        text: "Приватность профиля обновлена".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Ошибка приватности: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "send_dm" => {
            let Some(session) = st.auth.snapshot().session else { return };
            let tid = msg.get("threadId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let text = msg.get("text").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            if tid.is_empty() || text.is_empty() { return }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).send_dm_message(&session, &tid, &text) {
                    Ok(m) => json!({ "type": "dmSent", "threadId": tid, "message": m, "error": null }),
                    Err(e) => json!({ "type": "dmSent", "threadId": tid, "message": null, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "send_dm_image" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let tid = msg.get("threadId").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let text = msg.get("text").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let mime = msg.get("mime").and_then(|x| x.as_str()).unwrap_or("").to_owned();
            let b64 = msg.get("data").and_then(|x| x.as_str()).unwrap_or("");
            if tid.is_empty() { return }
            use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
            let Ok(bytes) = B64.decode(b64) else {
                toast(st, "Некорректные данные изображения.", "err");
                return;
            };
            toast(st, "Загрузка фото в диалог…", "info");
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let api = RaveApi::new(auth_client);
                let payload = match api
                    .upload_dm_image(&session, &mime, &bytes)
                    .and_then(|url| api.send_dm_message_with_media(&session, &tid, &text, Some(&url)))
                {
                    Ok(m) => json!({ "type": "dmSent", "threadId": tid, "message": m, "error": null }),
                    Err(e) => json!({ "type": "dmSent", "threadId": tid, "message": null, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "send_chat_image" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else {
                toast(st, "Вы не в комнате.", "err");
                return;
            };
            let text = msg.get("text").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let reply_id = msg.get("replyId").and_then(|x| x.as_str()).map(ToOwned::to_owned);
            let mime = msg.get("mime").and_then(|x| x.as_str()).unwrap_or("").to_owned();
            let b64 = msg.get("data").and_then(|x| x.as_str()).unwrap_or("");
            use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
            let Ok(bytes) = B64.decode(b64) else {
                toast(st, "Некорректные данные изображения.", "err");
                return;
            };
            toast(st, "Загрузка фото в чат…", "info");
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.dm_rx.push(rx);
            thread::spawn(move || {
                let payload = match RaveApi::new(auth_client).upload_chat_image(&session, &mesh_id, &mime, &bytes) {
                    Ok(url) => json!({
                        "type": "chatImageReady",
                        "ok": true,
                        "meshId": mesh_id,
                        "url": url,
                        "text": text,
                        "replyId": reply_id,
                    }),
                    Err(e) => json!({ "type": "chatImageReady", "ok": false, "error": e }),
                };
                let _ = tx.send(DmEventResult { payload });
            });
        }
        "deliver_chat_image" => {
            let Some(room) = st.room.as_ref() else { return };
            let target_mesh = msg.get("meshId").and_then(|x| x.as_str()).unwrap_or("");
            if !target_mesh.is_empty()
                && st
                    .room_meta
                    .as_ref()
                    .map(|m| m.mesh_id.as_str())
                    .unwrap_or("")
                    != target_mesh
            {
                return;
            }
            let url = msg.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_owned();
            let text = msg.get("text").and_then(|x| x.as_str()).unwrap_or("").to_owned();
            let reply_id = msg.get("replyId").and_then(|x| x.as_str());
            if let Err(e) = room.send_chat_with_media(&text, url, reply_id) {
                toast(st, &format!("Не удалось отправить фото: {e:?}"), "err");
            }
        }
        "invite_friend" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let Some(mesh_id) = st.room_meta.as_ref().map(|m| m.mesh_id.clone()) else {
                toast(st, "Вы не в комнате.", "err");
                return;
            };
            let user_id = msg.get("userId").and_then(|x| x.as_u64()).unwrap_or(0);
            if user_id == 0 {
                return;
            }
            let auth_client = st.auth.client();
            let (tx, rx) = mpsc::channel();
            st.action_rx.push(rx);
            thread::spawn(move || {
                let res = RaveApi::new(auth_client).invite_to_mesh(&session, &mesh_id, &[user_id]);
                let out = match res {
                    Ok(()) => ActionToastResult {
                        text: "Приглашение отправлено".into(),
                        kind: "ok",
                        refresh_friends: false,
                    },
                    Err(e) => ActionToastResult {
                        text: format!("Не удалось пригласить: {e}"),
                        kind: "err",
                        refresh_friends: false,
                    },
                };
                let _ = tx.send(out);
            });
        }
        "join_mesh" => {
            let Some(session) = st.auth.snapshot().session else {
                toast(st, "Сначала войдите в аккаунт Rave.", "err");
                return;
            };
            let raw_id = msg.get("id").and_then(|x| x.as_str()).unwrap_or("");
            let Some(mesh_id) = parse_mesh_id(raw_id) else {
                toast(st, "Некорректный UUID или ссылка rave://mesh/…", "err");
                return;
            };
            let meta_val = msg.get("meta");
            let mut avatars = HashMap::new();
            if let Some(users) = meta_val.and_then(|m| m.get("users")).and_then(|u| u.as_array()) {
                for u in users {
                    if let (Some(id), Some(av)) = (
                        u.get("user_id").and_then(|x| x.as_u64()),
                        u.get("avatar").and_then(|x| x.as_str()),
                    ) {
                        if !av.is_empty() {
                            avatars.insert(id, av.to_owned());
                        }
                    }
                }
            }
            let meta = RoomMeta {
                mesh_id: mesh_id.clone(),
                video_title: meta_val
                    .and_then(|m| m.get("video_title"))
                    .and_then(|x| x.as_str())
                    .map(ToOwned::to_owned),
                video_url: meta_val
                    .and_then(|m| m.get("video_url"))
                    .and_then(|x| x.as_str())
                    .map(ToOwned::to_owned),
                video_provider: meta_val
                    .and_then(|m| m.get("video_provider"))
                    .and_then(|x| x.as_str())
                    .map(ToOwned::to_owned),
                video_thumbnail: meta_val
                    .and_then(|m| m.get("video_thumbnail"))
                    .and_then(|x| x.as_str())
                    .map(ToOwned::to_owned),
                video_duration_ms: meta_val
                    .and_then(|m| m.get("video_duration_s"))
                    .and_then(|x| x.as_f64())
                    .map(|s| (s.max(0.0) * 1000.0).round() as u64)
                    .unwrap_or(0),
                avatars,
            };
            let raw_res_url = meta
                .video_url
                .as_deref()
                .filter(|u| is_rave_resource_url(u))
                .or_else(|| {
                    meta_val
                        .and_then(|m| m.get("url"))
                        .and_then(|x| x.as_str())
                        .filter(|u| is_rave_resource_url(u))
                })
                .map(ToOwned::to_owned);
            let session_for_res = session.clone();
            let mesh_id_for_res = mesh_id.clone();
            match RaveRoomBackend::connect(st.auth.client(), session, mesh_id) {
                Ok(backend) => {
                    if st.room.is_some() {
                        st.room = None;
                        st.room_meta = None;
                        st.last_room_ver = 0;
                        sync_room(st, true);
                    }
                    st.room = Some(backend);
                    st.room_meta = Some(meta);
                    st.last_room_ver = 0;
                    sync_room(st, true);
                    if let Some(res_url) = raw_res_url {
                        let auth_client = st.auth.client();
                        let (tx, rx) = mpsc::channel();
                        st.dm_rx.push(rx);
                        thread::spawn(move || {
                            if let Some(playable) = RaveApi::new(auth_client)
                                .resolve_rave_resource_playback_url(&session_for_res, &res_url)
                            {
                                let _ = tx.send(DmEventResult {
                                    payload: json!({
                                        "type": "roomVideoResolved",
                                        "meshId": mesh_id_for_res,
                                        "url": playable,
                                    }),
                                });
                            }
                        });
                    }
                }
                Err(e) => toast(st, &e, "err"),
            }
        }
        "leave_mesh" => {
            st.room = None;
            st.room_meta = None;
            st.last_room_ver = 0;
            sync_room(st, true);
        }
        "send_chat" => {
            let text = msg
                .get("text")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if text.is_empty() {
                return;
            }
            let reply_id = msg
                .get("replyId")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            if let Some(room) = &st.room {
                if let Err(e) = room.try_send_chat_reply(text, reply_id) {
                    toast(st, &format!("Чат: {e}"), "err");
                }
            }
        }
        "set_playback" => {
            let pos_ms = msg.get("posMs").and_then(|x| x.as_u64()).unwrap_or(0);
            let play = msg.get("play").and_then(|x| x.as_bool()).unwrap_or(false);
            if let Some(room) = &st.room {
                if let Err(e) = room.set_playback(pos_ms, play) {
                    toast(st, &format!("Управление: {e}"), "err");
                }
            }
        }
        "rtc_request" => {
            let req_id = msg.get("reqId").and_then(|x| x.as_u64()).unwrap_or(0);
            let method = msg
                .get("method")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_owned();
            let data = msg.get("data").cloned().unwrap_or_else(|| json!({}));
            if let Some(room) = &st.room {
                if let Err(e) = room.send_rtc_request(req_id, method, data) {
                    if let Some(wv) = &st.webview {
                        push_event(
                            wv,
                            &json!({ "type": "rtcResponse", "reqId": req_id, "ok": false, "data": null, "error": e }),
                        );
                    }
                }
            } else if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({ "type": "rtcResponse", "reqId": req_id, "ok": false, "data": null, "error": "Нет активной комнаты" }),
                );
            }
        }
        "open_external" => {
            if let Some(url) = msg.get("url").and_then(|x| x.as_str()) {
                if url.starts_with("https://") || url.starts_with("rave://") {
                    if let Err(e) = gui::open_official(url) {
                        toast(st, &e, "err");
                    }
                }
            }
        }
        "copy_text" => {
            if let Some(text) = msg.get("text").and_then(|x| x.as_str()) {
                if copy_to_clipboard(st.hwnd, text) {
                    toast(st, "Ссылка комнаты скопирована", "ok");
                } else {
                    toast(st, "Не удалось скопировать в буфер обмена", "err");
                }
            }
        }
        _ => {}
    }
}

fn toast(st: &ShellState, text: &str, kind: &str) {
    if let Some(wv) = &st.webview {
        push_event(wv, &json!({ "type": "toast", "text": text, "kind": kind }));
    }
}

fn sync_auth(st: &mut ShellState, force: bool) {
    if !st.initialized {
        return;
    }
    if !force && st.auth.seq() == st.auth_seq {
        return;
    }
    let Some(wv) = &st.webview else {
        return;
    };
    let (seq, evt) = auth_event(&st.auth);
    st.auth_seq = seq;
    push_event(wv, &evt);
}

fn sync_friends(st: &mut ShellState) {
    let Some(rx) = &st.friends_rx else {
        return;
    };
    match rx.try_recv() {
        Ok(res) => {
            st.friends_rx = None;
            if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({
                        "type": "friends",
                        "items": res.friends,
                        "requests": res.requests,
                        "error": res.error,
                    }),
                );
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            st.friends_rx = None;
        }
    }
}

fn sync_actions(st: &mut ShellState) {
    if st.action_rx.is_empty() {
        return;
    }
    let mut done_events = Vec::new();
    let mut need_refresh = false;
    st.action_rx.retain(|rx| match rx.try_recv() {
        Ok(res) => {
            if res.refresh_friends {
                need_refresh = true;
            }
            done_events.push((res.text, res.kind));
            false
        }
        Err(TryRecvError::Empty) => true,
        Err(TryRecvError::Disconnected) => false,
    });
    for (text, kind) in done_events {
        toast(st, &text, kind);
    }
    if need_refresh {
        if let Some(wv) = &st.webview {
            push_event(wv, &json!({ "type": "friendsRefresh" }));
        }
    }
}

fn sync_user_search(st: &mut ShellState) {
    let Some(rx) = &st.user_search_rx else {
        return;
    };
    match rx.try_recv() {
        Ok(res) => {
            st.user_search_rx = None;
            if res.req_id != st.user_search_req_id {
                return;
            }
            if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({
                        "type": "userSearch",
                        "reqId": res.req_id,
                        "items": res.items,
                        "error": res.error,
                    }),
                );
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            st.user_search_rx = None;
        }
    }
}

fn sync_yt_search(st: &mut ShellState) {
    let Some(rx) = &st.yt_search_rx else {
        return;
    };
    match rx.try_recv() {
        Ok(res) => {
            st.yt_search_rx = None;
            if res.req_id != st.yt_search_req_id {
                return;
            }
            if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({
                        "type": "ytSearch",
                        "reqId": res.req_id,
                        "items": res.items,
                        "error": res.error,
                    }),
                );
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            st.yt_search_rx = None;
        }
    }
}

fn sync_dm_events(st: &mut ShellState) {
    if st.dm_rx.is_empty() {
        return;
    }
    let mut ready = Vec::new();
    st.dm_rx.retain(|rx| match rx.try_recv() {
        Ok(res) => {
            ready.push(res.payload);
            false
        }
        Err(TryRecvError::Empty) => true,
        Err(TryRecvError::Disconnected) => false,
    });
    for payload in ready {
        if payload.get("type").and_then(|x| x.as_str()) == Some("selfProfileSynced") {
            let av = payload.get("avatar").and_then(|x| x.as_str()).unwrap_or("").trim();
            let nm = payload.get("name").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty());
            let hd = payload.get("handle").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty());
            let mut changed = false;
            if !av.is_empty() && st.auth.snapshot().session.as_ref().and_then(|s| s.avatar.as_deref()) != Some(av) {
                st.auth.apply_avatar_update(av);
                changed = true;
            }
            if nm.is_some() || hd.is_some() {
                let cur = st.auth.snapshot().session;
                let cur_name = cur.as_ref().map(|s| s.name.as_str());
                let cur_handle = cur.as_ref().and_then(|s| s.handle.as_deref());
                if (nm.is_some() && nm != cur_name) || (hd.is_some() && hd != cur_handle) {
                    st.auth.apply_profile_update(nm, hd);
                    changed = true;
                }
            }
            if changed {
                sync_auth(st, true);
            }
            continue;
        }
        if payload.get("type").and_then(|x| x.as_str()) == Some("avatarUpdated") {
            if payload.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                if let Some(url) = payload.get("url").and_then(|x| x.as_str()) {
                    st.auth.apply_avatar_update(url);
                    sync_auth(st, true);
                }
                toast(st, "Аватар обновлён", "ok");
            } else {
                let e = payload.get("error").and_then(|x| x.as_str()).unwrap_or("Не удалось обновить аватар");
                toast(st, e, "err");
            }
            continue;
        }
        if payload.get("type").and_then(|x| x.as_str()) == Some("profileUpdated") {
            if payload.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                let name = payload.get("name").and_then(|x| x.as_str());
                let handle = payload.get("handle").and_then(|x| x.as_str());
                st.auth.apply_profile_update(name, handle);
                sync_auth(st, true);
                toast(st, "Профиль обновлён", "ok");
            } else {
                let e = payload.get("error").and_then(|x| x.as_str()).unwrap_or("Ошибка обновления профиля");
                toast(st, e, "err");
            }
            continue;
        }
        if payload.get("type").and_then(|x| x.as_str()) == Some("roomVideoResolved") {
            let target_mesh = payload.get("meshId").and_then(|x| x.as_str());
            if let Some(meta) = st.room_meta.as_mut() {
                if target_mesh == Some(meta.mesh_id.as_str()) {
                    if let Some(u) = payload.get("url").and_then(|x| x.as_str()) {
                        meta.video_url = Some(u.to_owned());
                        sync_room(st, true);
                    }
                }
            }
            continue;
        }
        if payload.get("type").and_then(|x| x.as_str()) == Some("roomVideoSwitched") {
            if payload.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                let target_mesh = payload.get("meshId").and_then(|x| x.as_str());
                if let Some(meta) = st.room_meta.as_mut() {
                    if target_mesh.is_none() || target_mesh == Some(meta.mesh_id.as_str()) {
                        if let Some(u) = payload.get("url").and_then(|x| x.as_str()) {
                            meta.video_url = Some(u.to_owned());
                        }
                        if let Some(t) = payload.get("title").and_then(|x| x.as_str()) {
                            meta.video_title = Some(t.to_owned());
                        }
                        if let Some(th) = payload.get("thumb").and_then(|x| x.as_str()) {
                            meta.video_thumbnail = Some(th.to_owned());
                        }
                        meta.video_provider = Some("youtube".into());
                        meta.video_duration_ms = 0;
                        toast(st, "Видео в комнате переключено", "ok");
                        sync_room(st, true);
                    }
                }
            } else {
                let e = payload.get("error").and_then(|x| x.as_str()).unwrap_or("Не удалось переключить видео");
                toast(st, e, "err");
            }
            continue;
        }
        if payload.get("type").and_then(|x| x.as_str()) == Some("unblocked") {
            if payload.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                toast(st, "Пользователь разблокирован", "ok");
            } else {
                let e = payload.get("error").and_then(|x| x.as_str()).unwrap_or("Ошибка разблокировки");
                toast(st, e, "err");
            }
        }
        if let Some(wv) = &st.webview {
            push_event(wv, &payload);
        }
    }
}

fn sync_create_room(st: &mut ShellState) {
    let Some(rx) = &st.create_room_rx else {
        return;
    };
    match rx.try_recv() {
        Ok(res) => {
            st.create_room_rx = None;
            match res.mesh {
                Ok(mesh) => {
                    if let Some(wv) = &st.webview {
                        push_event(wv, &json!({ "type": "createRoomDone", "ok": true }));
                    }
                    let Some(session) = st.auth.snapshot().session else {
                        return;
                    };
                    let mut avatars = HashMap::new();
                    for u in &mesh.users {
                        if let Some(av) = &u.avatar {
                            avatars.insert(u.user_id, av.clone());
                        }
                    }
                    let meta = RoomMeta {
                        mesh_id: mesh.id.clone(),
                        video_title: mesh.video_title.clone(),
                        video_url: mesh.video_url.clone(),
                        video_provider: mesh.video_provider.clone(),
                        video_thumbnail: mesh.video_thumbnail.clone(),
                        video_duration_ms: (mesh.video_duration_s.max(0.0) * 1000.0).round() as u64,
                        avatars,
                    };
                    match RaveRoomBackend::connect(st.auth.client(), session, mesh.id) {
                        Ok(backend) => {
                            if st.room.is_some() {
                                st.room = None;
                                st.room_meta = None;
                                st.last_room_ver = 0;
                                sync_room(st, true);
                            }
                            st.room = Some(backend);
                            st.room_meta = Some(meta);
                            st.last_room_ver = 0;
                            toast(st, "Комната создана", "ok");
                            sync_room(st, true);
                        }
                        Err(e) => toast(st, &e, "err"),
                    }
                }
                Err(e) => {
                    if let Some(wv) = &st.webview {
                        push_event(
                            wv,
                            &json!({ "type": "createRoomDone", "ok": false, "error": e }),
                        );
                    }
                    toast(st, &e, "err");
                }
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            st.create_room_rx = None;
        }
    }
}

fn sync_meshes(st: &mut ShellState) {
    let Some(rx) = &st.mesh_rx else {
        return;
    };
    match rx.try_recv() {
        Ok(res) => {
            st.mesh_rx = None;
            if res.req_id != st.mesh_req_id {
                return;
            }
            if let Some(wv) = &st.webview {
                push_event(
                    wv,
                    &json!({
                        "type": "meshesAll",
                        "reqId": res.req_id,
                        "invited": res.invited,
                        "friends": res.friends,
                        "local": res.local,
                        "public": res.public,
                        "publicCursor": res.public_cursor,
                        "append": res.append,
                        "error": res.error,
                    }),
                );
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            st.mesh_rx = None;
        }
    }
}

fn sync_room(st: &mut ShellState, force: bool) {
    if !st.initialized {
        return;
    }
    let Some(wv) = &st.webview else {
        return;
    };
    let Some(room) = &st.room else {
        if force || st.last_room_active {
            st.last_room_active = false;
            st.last_room_ver = 0;
            push_event(wv, &json!({ "type": "room", "active": false }));
        }
        return;
    };

    for rtc_ev in room.drain_rtc_events() {
        push_event(wv, &rtc_ev);
    }

    let ver = room.version();
    if !force && ver == st.last_room_ver && st.last_room_active {
        // Lightweight clock tick at most once per second without full room serialization.
        if st.last_time_push.elapsed().as_millis() >= 900 {
            let (v, _, typing_names, _) = room.meta_snapshot();
            if let Some(snap) = v.snapshot.as_ref() {
                let pos_ms = snap.target();
                let sec = pos_ms / 1000;
                if sec != st.last_time_sec || !typing_names.is_empty() {
                    st.last_time_sec = sec;
                    st.last_time_push = Instant::now();
                    let dur_ms = st
                        .room_meta
                        .as_ref()
                        .map(|m| m.video_duration_ms)
                        .filter(|&d| d > 0)
                        .unwrap_or(snap.dur);
                    push_event(
                        wv,
                        &json!({
                            "type": "roomTime",
                            "posMs": pos_ms,
                            "durMs": dur_ms,
                            "play": snap.play,
                            "rtt": snap.rtt,
                            "typing": typing_names,
                        }),
                    );
                }
            }
        }
        return;
    }

    st.last_room_active = true;
    st.last_room_ver = ver;
    let (v, live_video_url, typing_names, chat_meta) = room.meta_snapshot();
    let (rtc_ready, rtc_codec_count) = room.rtc_status();
    let connected = room.is_connected();
    let (status_text, status_kind) = match &v.status {
        RoomStatus::Connected if connected => (
            if v.role == Some(RoomRole::Host) {
                "Лидер · Онлайн"
            } else {
                "Онлайн"
            }
            .to_owned(),
            "connected",
        ),
        RoomStatus::Connecting => ("Подключение…".into(), "connecting"),
        RoomStatus::Reconnecting => ("Переподключение…".into(), "connecting"),
        RoomStatus::Other(s) => (s.clone(), "error"),
        _ => ("Подключение…".into(), "connecting"),
    };
    let snap = v.snapshot.as_ref();
    let pos_ms = snap.map(|s| s.target()).unwrap_or(0);
    st.last_time_sec = pos_ms / 1000;
    st.last_time_push = Instant::now();
    let meta = st.room_meta.as_ref();
    let dur_ms = meta
        .map(|m| m.video_duration_ms)
        .filter(|&d| d > 0)
        .or_else(|| snap.map(|s| s.dur))
        .unwrap_or(0);
    let play = snap.map(|s| s.play).unwrap_or(false);
    let rtt = snap.map(|s| s.rtt).unwrap_or(0);
    // Keep a playable meta URL (e.g. vkvideo.ru/video-...) when live stateMessage sends an opaque Rave resource URL.
    let meta_url = meta.and_then(|m| m.video_url.clone());
    let video_url = match (live_video_url, meta_url) {
        (Some(live), Some(m)) if is_rave_resource_url(&live) && !is_rave_resource_url(&m) => {
            Some(m)
        }
        (Some(live), _) => Some(live),
        (None, m) => m,
    };

    let self_session = st.auth.snapshot().session;
    let members: Vec<Value> = snap
        .map(|s| {
            s.members
                .iter()
                .map(|m| {
                    let is_self = self_session
                        .as_ref()
                        .and_then(|ss| ss.user_id)
                        .map(|uid| uid == m.id)
                        .unwrap_or(false)
                        || (s.members.len() == 1 && m.host && self_session.is_some());
                    let avatar = meta
                        .and_then(|rm| rm.avatars.get(&m.id))
                        .cloned()
                        .or_else(|| {
                            if is_self {
                                self_session.as_ref().and_then(|ss| ss.avatar.clone())
                            } else {
                                None
                            }
                        });
                    let name = if is_self
                        && (m.name.trim().is_empty()
                            || m.name.starts_with("User ")
                            || m.name == "You")
                    {
                        self_session
                            .as_ref()
                            .map(|ss| ss.name.clone())
                            .filter(|n| !n.trim().is_empty())
                            .unwrap_or_else(|| m.name.clone())
                    } else {
                        m.name.clone()
                    };
                    json!({
                        "id": m.id,
                        "name": name,
                        "host": m.host,
                        "avatar": avatar,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let chat: Vec<Value> = snap
        .map(|s| {
            s.chat
                .iter()
                .map(|c| {
                    let avatar = meta.and_then(|rm| rm.avatars.get(&c.from)).cloned();
                    let cm = chat_meta.get(&c.id);
                    json!({
                        "id": c.id,
                        "from": c.from,
                        "name": c.name,
                        "avatar": avatar,
                        "text": c.text,
                        "extId": cm.and_then(|x| x.ext_id.as_deref()),
                        "mediaUrl": cm.and_then(|x| x.media_url.as_deref()),
                        "replyText": cm.and_then(|x| x.reply_text.as_deref()),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    push_event(
        wv,
        &json!({
            "type": "room",
            "active": true,
            "meshId": meta.map(|m| m.mesh_id.as_str()).unwrap_or(""),
            "status": status_text,
            "statusKind": status_kind,
            "role": match v.role {
                Some(RoomRole::Host) => "host",
                Some(RoomRole::Viewer) => "viewer",
                None => "",
            },
            "generation": v.generation,
            "posMs": pos_ms,
            "durMs": dur_ms,
            "play": play,
            "rtt": rtt,
            "videoUrl": video_url,
            "videoTitle": meta.and_then(|m| m.video_title.as_deref()),
            "videoProvider": meta.and_then(|m| m.video_provider.as_deref()),
            "videoThumbnail": meta.and_then(|m| m.video_thumbnail.as_deref()),
            "members": members,
            "chat": chat,
            "typing": typing_names,
            "pendingChat": v.pending_chat,
            "unconfirmedChat": v.unconfirmed_chat,
            "chatAccepting": v.chat_accepting,
            "rtcReady": rtc_ready,
            "rtcCodecCount": rtc_codec_count,
        }),
    );
}

thread_local! {
    static PENDING_RESIZE: std::cell::Cell<Option<HWND>> = const { std::cell::Cell::new(None) };
}

fn tick_shell() {
    SHELL.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(st) = guard.as_mut() {
                let mut cmds = std::mem::take(&mut st.cmd_buf);
                cmds.clear();
                while let Ok(raw) = st.ipc_rx.try_recv() {
                    cmds.push(raw);
                }
                for raw in cmds.drain(..) {
                    handle_ipc(st, &raw);
                }
                st.cmd_buf = cmds;
                sync_auth(st, false);
                sync_meshes(st);
                sync_friends(st);
                sync_user_search(st);
                sync_yt_search(st);
                sync_dm_events(st);
                sync_create_room(st);
                sync_actions(st);
                sync_room(st, false);
                let pev = rave_picker::poll_inline();
                if let Some(u) = pev.url {
                    if let Some(wv) = &st.webview {
                        push_event(wv, &json!({ "type": "pickerUrl", "url": u }));
                    }
                }
                if let Some((prov, url)) = pev.auto_video {
                    apply_split_bounds(st);
                    if let Some(wv) = &st.webview {
                        push_event(wv, &json!({ "type": "pickerClosed" }));
                    }
                    if let Some(session) = st.auth.snapshot().session {
                        if st.create_room_rx.is_some() {
                            toast(st, "Комната уже создаётся…", "info");
                        } else {
                            toast(st, "Открываем видео в комнате…", "info");
                            let auth_client = st.auth.client();
                            let (tx, rx) = mpsc::channel();
                            st.create_room_rx = Some(rx);
                            thread::spawn(move || {
                                let mesh = RaveApi::new(auth_client)
                                    .create_provider_mesh(&session, &prov, &url);
                                let _ = tx.send(CreateRoomResult { mesh });
                            });
                        }
                    } else {
                        if let Some(wv) = &st.webview {
                            push_event(wv, &json!({ "type": "createRoomDone", "ok": false }));
                        }
                        toast(st, "Сначала войдите в аккаунт Rave.", "err");
                    }
                }
            }
        }
    });
    if let Some(hwnd) = PENDING_RESIZE.with(|c| c.take()) {
        resize_webview(hwnd);
    }
}

fn apply_split_bounds(st: &ShellState) {
    if let Some(ctrl) = &st.controller {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(st.hwnd, &mut rc);
            if rave_picker::is_visible() {
                let bar_h = rave_picker::bar_height_px(st.hwnd).min(rc.bottom.max(0));
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: rc.right,
                    bottom: bar_h,
                });
                rave_picker::resize_inline();
            } else {
                let _ = ctrl.SetBounds(rc);
            }
            let _ = ctrl.NotifyParentWindowPositionChanged();
        }
    }
}

fn resize_webview(hwnd: HWND) {
    SHELL.with(|cell| {
        let Ok(guard) = cell.try_borrow() else {
            PENDING_RESIZE.with(|c| c.set(Some(hwnd)));
            return;
        };
        if let Some(st) = guard.as_ref() {
            apply_split_bounds(st);
        }
    });
}

fn set_webview_memory_low(webview: Option<&ICoreWebView2>, low: bool) {
    if let Some(wv) = webview {
        unsafe {
            if let Ok(wv19) = wv.cast::<ICoreWebView2_19>() {
                let level = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = wv19.SetMemoryUsageTargetLevel(level);
            }
        }
    }
    if low {
        unsafe {
            let proc_h = windows::Win32::System::Threading::GetCurrentProcess();
            let _ = windows::Win32::System::Threading::SetProcessWorkingSetSize(
                proc_h,
                usize::MAX,
                usize::MAX,
            );
        }
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            if wparam.0 == 1 {
                SHELL.with(|cell| {
                    if let Ok(guard) = cell.try_borrow() {
                        if let Some(st) = guard.as_ref() {
                            set_webview_memory_low(st.webview.as_ref(), true);
                        }
                    }
                });
            } else if wparam.0 == 0 || wparam.0 == 2 {
                SHELL.with(|cell| {
                    if let Ok(guard) = cell.try_borrow() {
                        if let Some(st) = guard.as_ref() {
                            set_webview_memory_low(st.webview.as_ref(), false);
                        }
                    }
                });
            }
            resize_webview(hwnd);
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = lparam.0 as *mut MINMAXINFO;
            if !info.is_null() {
                unsafe {
                    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                    (*info).ptMinTrackSize.x = (840.0 * dpi).round() as i32;
                    (*info).ptMinTrackSize.y = (560.0 * dpi).round() as i32;
                    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(mon, &mut mi).as_bool() {
                        (*info).ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
                        (*info).ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
                        (*info).ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                        (*info).ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
                    }
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            unsafe {
                if !IsZoomed(hwnd).as_bool() {
                    let mut rc = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut rc);
                    let x = (lparam.0 & 0xffff) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                    let b = (6.0 * dpi).round() as i32;
                    let l = x < rc.left + b;
                    let r = x >= rc.right - b;
                    let t = y < rc.top + b;
                    let bt = y >= rc.bottom - b;
                    if t && l {
                        return LRESULT(HTTOPLEFT as isize);
                    }
                    if t && r {
                        return LRESULT(HTTOPRIGHT as isize);
                    }
                    if bt && l {
                        return LRESULT(HTBOTTOMLEFT as isize);
                    }
                    if bt && r {
                        return LRESULT(HTBOTTOMRIGHT as isize);
                    }
                    if l {
                        return LRESULT(HTLEFT as isize);
                    }
                    if r {
                        return LRESULT(HTRIGHT as isize);
                    }
                    if t {
                        return LRESULT(HTTOP as isize);
                    }
                    if bt {
                        return LRESULT(HTBOTTOM as isize);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_TRAY_ICON => {
            let ev = lparam.0 as usize & 0xFFFF;
            if ev == WM_LBUTTONUP_MSG || ev == WM_LBUTTONDBLCLK_MSG || ev == NIN_BALLOONUSERCLICK_MSG {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd.0 as isize);
                }
            } else if ev == WM_RBUTTONUP_MSG {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND_MSG => {
            let cmd_id = wparam.0 & 0xFFFF;
            if cmd_id == TRAY_CMD_SHOW {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd.0 as isize);
                }
                return LRESULT(0);
            } else if cmd_id == TRAY_CMD_EXIT {
                unsafe {
                    let _ = SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
                }
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TICK {
                tick_shell();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            rave_picker::close_picker();
            remove_tray_icon(hwnd);
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_TICK);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run() -> Result<(), String> {
    run_with_link(None)
}

pub fn run_with_link(initial_link: Option<String>) -> Result<(), String> {
    let base_dir = ui_base_dir()?;
    let ui_dir = materialize_ui_assets(&base_dir)?;
    let data_dir = base_dir.join("webview2");
    fs::create_dir_all(&data_dir).map_err(|e| format!("create webview2 data dir: {e}"))?;

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("CoInitializeEx: {e}"))?;
    }

    let hinst = unsafe {
        GetModuleHandleW(None)
            .map(|h| HINSTANCE(h.0))
            .map_err(|e| e.to_string())?
    };
    let bg_brush: HBRUSH = unsafe { CreateSolidBrush(COLORREF(0x0000_0000)) };
    let class_name = w!("RaveRustWebView2V1");
    let app_icon = unsafe { LoadIconW(Some(hinst), PCWSTR(1 as *const u16)).unwrap_or_default() };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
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

    let style = WS_POPUP
        | WS_SIZEBOX
        | WS_MINIMIZEBOX
        | WS_MAXIMIZEBOX
        | WS_SYSMENU
        | WS_CLIPCHILDREN
        | WS_VISIBLE;
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            w!("Rave-Rust"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1240,
            760,
            None,
            None,
            Some(hinst),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?
    };
    let acrylic_enabled = unsafe {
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
        // Deep dark translucent Acrylic via SetWindowCompositionAttribute (matches Rave Desktop's windows-acrylic)
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        if enable_acrylic_composition(hwnd) {
            true
        } else {
            let backdrop_type: i32 = 3; // fallback: DWMSBT_TRANSIENTWINDOW
            DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(38),
                (&backdrop_type as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            )
            .is_ok()
        }
    };

    // Keep WebView2 disk cache, JS heap, and background services lean BEFORE spawning auth background threads.
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disk-cache-size=25165824 --media-cache-size=16777216 --renderer-process-limit=1 --js-flags=--max-old-space-size=128 --disable-background-networking --disable-component-update --disable-breakpad --disable-extensions --disable-sync --no-first-run --disable-default-apps --disable-client-side-phishing-detection --disable-domain-reliability --disable-speech-api --disable-component-extensions-with-background-pages --disable-features=msSmartScreenProtection,msEdgeSync,Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,InterestFeedContentSuggestions",
        );
    }

    let (ipc_tx, ipc_rx) = mpsc::channel::<String>();
    add_tray_icon(hwnd, app_icon.0 as isize);
    let auth = AuthController::new(default_store_path());
    SHELL.with(|cell| {
        *cell.borrow_mut() = Some(ShellState {
            hwnd,
            controller: None,
            webview: None,
            wv_env: None,
            auth,
            auth_seq: 0,
            room: None,
            room_meta: None,
            last_room_ver: 0,
            last_room_active: false,
            last_time_sec: 0,
            last_time_push: Instant::now(),
            mesh_rx: None,
            friends_rx: None,
            user_search_rx: None,
            user_search_req_id: 0,
            yt_search_rx: None,
            yt_search_req_id: 0,
            create_room_rx: None,
            dm_rx: Vec::new(),
            action_rx: Vec::new(),
            mesh_req_id: 0,
            acrylic_enabled,
            minimize_to_tray: false,
            ipc_rx,
            ipc_tx,
            cmd_buf: Vec::with_capacity(8),
            pending_mesh_link: initial_link,
            initialized: false,
        });
    });
    let cache_dir = data_dir.join("EBWebView").join("Default").join("Cache");
    let cache_data = cache_dir.join("Cache_Data");
    let mut total_bytes: u64 = 0;
    for dir in [&cache_dir, &cache_data] {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        total_bytes = total_bytes.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    if total_bytes > 48 * 1024 * 1024 {
        let _ = fs::remove_dir_all(&cache_dir);
    }

    let env = {
        let (tx, rx) = mpsc::channel();
        let data_w = HSTRING::from(data_dir.as_os_str());
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    PCWSTR(data_w.as_ptr()),
                    None,
                    &handler,
                )
                .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, env| {
                hr?;
                let _ = tx.send(env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )
        .map_err(|e| format!("WebView2 env: {e}"))?;
        rx.recv()
            .map_err(|_| "WebView2 env channel closed".to_string())?
            .map_err(|e| format!("WebView2 env init: {e}"))?
    };

    let env_for_picker = env.clone();
    let controller = {
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                env.CreateCoreWebView2Controller(hwnd, &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, ctrl| {
                hr?;
                let _ = tx.send(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )
        .map_err(|e| format!("WebView2 controller: {e}"))?;
        rx.recv()
            .map_err(|_| "WebView2 controller channel closed".to_string())?
            .map_err(|e| format!("WebView2 controller init: {e}"))?
    };

    unsafe {
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            let color = if acrylic_enabled {
                COREWEBVIEW2_COLOR {
                    A: 0,
                    R: 0,
                    G: 0,
                    B: 0,
                }
            } else {
                COREWEBVIEW2_COLOR {
                    A: 255,
                    R: 22,
                    G: 20,
                    B: 30,
                }
            };
            let _ = c2.SetDefaultBackgroundColor(color);
        }
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let _ = controller.SetBounds(rc);
        let _ = controller.SetIsVisible(true);
    }

    let webview = unsafe { controller.CoreWebView2().map_err(|e| e.to_string())? };
    unsafe {
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(false);
            let _ = settings.SetIsZoomControlEnabled(false);
        }
        if let Ok(wv3) = webview.cast::<ICoreWebView2_3>() {
            let host_w = HSTRING::from(VIRTUAL_HOST);
            let dir_w = HSTRING::from(ui_dir.as_os_str());
            wv3.SetVirtualHostNameToFolderMapping(
                PCWSTR(host_w.as_ptr()),
                PCWSTR(dir_w.as_ptr()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
            )
            .map_err(|e| format!("SetVirtualHostNameToFolderMapping: {e}"))?;
        }
        let tx = SHELL
            .with(|c| c.borrow().as_ref().map(|s| s.ipc_tx.clone()))
            .ok_or_else(|| "Shell state not initialized".to_string())?;
        let mut token = 0i64;
        webview
            .add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_wv, args| {
                    if let Some(args) = args {
                        let mut ptr = PWSTR(std::ptr::null_mut());
                        if args.WebMessageAsJson(&mut ptr).is_ok() {
                            let s = CoTaskMemPWSTR::from(ptr).to_string();
                            let _ = tx.send(s);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|e| format!("add_WebMessageReceived: {e}"))?;

        let start_url = HSTRING::from(format!("https://{VIRTUAL_HOST}/index.html"));
        webview
            .Navigate(PCWSTR(start_url.as_ptr()))
            .map_err(|e| format!("Navigate: {e}"))?;
        let _ = SetTimer(Some(hwnd), TIMER_TICK, 100, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    SHELL.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.controller = Some(controller);
            st.webview = Some(webview);
            st.wv_env = Some(env_for_picker);
        }
    });

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    SHELL.with(|cell| {
        if let Some(mut st) = cell.borrow_mut().take() {
            st.room = None;
            st.webview = None;
            if let Some(ctrl) = st.controller.take() {
                unsafe {
                    let _ = ctrl.Close();
                }
            }
        }
    });

    unsafe {
        let _ = DeleteObject(bg_brush.into());
        CoUninitialize();
    }
    Ok(())
}
