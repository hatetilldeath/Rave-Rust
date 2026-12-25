use std::path::Path;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
};
pub const PATH: i32 = 10;
pub const NAME: i32 = 11;
pub const ADDRESS: i32 = 12;
pub const INVITE: i32 = 13;
pub const MESSAGE: i32 = 14;
pub const STATUS: i32 = 15;
pub const MEMBERS: i32 = 16;
pub const CHAT: i32 = 17;
pub const TIME: i32 = 18;
pub const BROWSE: i32 = 101;
pub const CREATE: i32 = 102;
pub const JOIN: i32 = 103;
pub const OPEN_OFFICIAL: i32 = 137;
pub const CHAT_VIS: i32 = 142;
pub const HOME_DROP: i32 = 145;
pub const INVITE_CHANGED: i32 = 141;
pub const RECENT: i32 = 20;
pub const ACTIVITY: i32 = 21;
pub const LEAVE: i32 = 104;
pub const COPY: i32 = 105;
pub const PLAY: i32 = 106;
pub const BACK: i32 = 107;
pub const FWD: i32 = 108;
pub const SEND: i32 = 109;
pub const SEEK: i32 = 110;
pub const CHAT_RECOVER: i32 = 111;
pub const HOME_JOIN: i32 = 121;
pub const HOME_SAMPLE: i32 = 122;
pub const HOME_RECENT: i32 = 133;
pub const MUTE: i32 = 127;
pub const LOCAL: i32 = 123;
pub const CANCEL: i32 = 125;
pub const ADVANCED: i32 = 124;
pub const CHAT_TAB: i32 = 140;
pub const MEMBER_TOGGLE: i32 = 126;
pub const AUTH_EMAIL: i32 = 22;
pub const AUTH_INFO: i32 = 23;
pub const AUTH_OPEN: i32 = 146;
pub const AUTH_EMAIL_BTN: i32 = 147;
pub const AUTH_GOOGLE_BTN: i32 = 148;
pub const AUTH_FB_BTN: i32 = 149;
pub const AUTH_CHALLENGE_BTN: i32 = 150;
pub const AUTH_CANCEL_FLOW: i32 = 151;
pub const AUTH_LOGOUT_BTN: i32 = 152;
pub const AUTH_CHECK_BTN: i32 = 153;
pub const RAVE_JOIN_BTN: i32 = 154;
pub const RAVE_LIST_BTN: i32 = 155;
pub const RAVE_ROOM_INPUT: i32 = 24;
extern "C" {
    fn gui_open(hidden: i32) -> i32;
    fn gui_open_official(url: *const u16) -> i32;
    fn gui_screen(page: i32);
    fn gui_page() -> i32;
    fn gui_type_metric(which: i32) -> i32;
    fn gui_focus(id: i32);
    fn gui_ambient_source(path: *const u16, local: i32);
    fn gui_scene_metric(which: i32) -> u64;
    fn gui_confirm_leave() -> i32;
    fn gui_cancel_close();
    fn gui_take_send_draft(out: *mut u16, count: i32, revision: *mut u64) -> i32;
    fn gui_clear_send_draft(revision: u64);
    fn gui_join_mode(mode: i32);
    fn gui_room_status(kind: i32);
    fn gui_room_context(scope: i32, share: i32);
    fn gui_auth_mode(signed_in: i32, pending: i32, challenge: i32);
    fn gui_chat_update(display: *const u16, data: *const u16);
    fn gui_chat_feedback(text: *const u16, recover: i32);
    fn gui_copy_text(text: *const u16) -> i32;
    fn gui_resize(w: i32, h: i32);
    fn gui_chat_metric(which: i32) -> i32;
    fn gui_test_chat_wheel(inside: i32, delta: i32);
    fn gui_browse();
    fn gui_is_full() -> i32;
    fn gui_shown(id: i32) -> i32;
    fn media_toggle_mute() -> i32;
    fn gui_surface() -> *mut std::ffi::c_void;
    fn gui_pump() -> i32;
    fn gui_wait(ms: u32);
    fn gui_read(id: i32, out: *mut u16, n: i32) -> i32;
    fn gui_write(id: i32, text: *const u16);
    fn gui_enable(id: i32, yes: i32);
    fn gui_enabled(id: i32) -> i32;
    fn gui_setup_loading(loading: i32);
    fn gui_seek_intent(value: i32);
    fn gui_test_seek_queue(value: i32);
    fn gui_progress(v: i32, duration: u64);
    fn gui_fit_video();
    fn gui_video_metric(which: i32) -> i32;
    fn gui_test_motion_mode(value: i32);
    fn gui_test_contrast(value: i32);
    fn gui_test_suspend_motion();
    fn gui_test_form_tab(start: i32, backwards: i32) -> i32;
    fn gui_test_hover(id: i32);
    fn gui_motion_active() -> i32;
    fn gui_test_drop(path: *const u16, count: u32) -> i32;
    fn gui_test_seek_hover(permille: i32) -> u64;
    fn gui_test_volume(percent: i32) -> i32;
    fn gui_seek() -> i32;
    fn gui_close();
    #[link_name = "open_url"]
    fn open_url_native(hwnd: *mut std::ffi::c_void, url: *const u16, mute: i32) -> i32;
    fn local_lan_address(out: *mut u16, cap: i32) -> i32;
    fn open_media(hwnd: *mut std::ffi::c_void, path: *const u16, mute: i32) -> i32;
    fn close_media();
    fn media_ready() -> i32;
    fn media_error() -> i32;
    fn media_pos() -> f64;
    fn media_dur() -> f64;
    fn media_playing() -> i32;
    fn media_play(p: i32) -> i32;
    fn media_seek(p: f64) -> i32;
    fn media_frames() -> i64;

    fn media_rate(n: f64) -> i32;
    fn media_rate_value() -> f64;
    fn media_seeking() -> i32;
    fn gui_click(id: i32);
    fn gui_capture(file: *const u16) -> i32;
}
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}
fn hr(x: i32, what: &str) -> Result<(), String> {
    if x < 0 {
        Err(format!("{what}: HRESULT 0x{:08x}", x as u32))
    } else {
        Ok(())
    }
}
pub struct Gui;
impl Gui {
    pub fn new(hidden: bool) -> Result<Self, String> {
        let g = Self;
        hr(unsafe { gui_open(hidden as i32) }, "Window creation")?;
        Ok(g)
    }
    pub fn read(&self, id: i32) -> OsString {
        let mut b = vec![0u16; 14002];
        let n = unsafe { gui_read(id, b.as_mut_ptr(), b.len() as i32) };
        OsString::from_wide(&b[..n.max(0) as usize])
    }
    pub fn write(&self, id: i32, s: impl AsRef<OsStr>) {
        let b = wide(s.as_ref());
        unsafe { gui_write(id, b.as_ptr()) }
    }
    pub fn enable(&self, id: i32, yes: bool) {
        unsafe { gui_enable(id, yes as i32) }
    }
    pub fn progress(&self, p: u64, d: u64) {
        unsafe { gui_progress((p.saturating_mul(1000) / d.max(1)).min(1000) as i32, d) }
    }
    pub fn enabled(&self, id: i32) -> bool {
        unsafe { gui_enabled(id) != 0 }
    }
    pub fn setup_loading(&self, value: bool) {
        unsafe { gui_setup_loading(value as i32) }
    }
    pub fn seek_intent(&self, pos: Option<(u64, u64)>) {
        let value = pos.map_or(-1, |(p, d)| {
            (p.saturating_mul(1000) / d.max(1)).min(1000) as i32
        });
        unsafe { gui_seek_intent(value) }
    }
    pub fn test_seek_queue(&self, value: i32) {
        unsafe { gui_test_seek_queue(value) }
    }
    pub fn seek_value(&self) -> u64 {
        unsafe { gui_seek().max(0) as u64 }
    }
    pub fn pump(&self) -> i32 {
        unsafe { gui_pump() }
    }
    pub fn capture(&self, path: &Path) -> Result<(), String> {
        let p = wide(path.as_os_str());
        hr(unsafe { gui_capture(p.as_ptr()) }, "Capture own window")
    }
    pub fn screen(&self, page: i32) {
        unsafe { gui_screen(page) }
    }
    pub fn chat_update(&self, display: &str, data: &str) {
        let shown = wide(OsStr::new(display));
        let rows = wide(OsStr::new(data));
        unsafe { gui_chat_update(shown.as_ptr(), rows.as_ptr()) }
    }
    pub fn chat_feedback(&self, text: &str, recover: bool) {
        let w = wide(OsStr::new(text));
        unsafe { gui_chat_feedback(w.as_ptr(), recover as i32) }
    }
    pub fn copy_text(&self, text: &str) -> bool {
        let w = wide(OsStr::new(text));
        unsafe { gui_copy_text(w.as_ptr()) != 0 }
    }
    pub fn wait(&self, ms: u32) {
        unsafe { gui_wait(ms) }
    }
}
impl Drop for Gui {
    fn drop(&mut self) {
        unsafe {
            close_media();
            gui_close()
        }
    }
}
pub fn open(path: &Path, hidden: bool) -> Result<(), String> {
    let b = wide(path.as_os_str());
    hr(
        unsafe { open_media(gui_surface(), b.as_ptr(), hidden as i32) },
        "Open video",
    )
}
pub fn close() {
    unsafe { close_media() }
}
pub fn ready() -> bool {
    unsafe { media_ready() != 0 }
}
pub fn check() -> Result<(), String> {
    hr(unsafe { media_error() }, "Playback")
}
fn ms(v: f64) -> u64 {
    if v.is_finite() && v >= 0. {
        (v * 1000.).round() as u64
    } else {
        0
    }
}
pub fn pos() -> u64 {
    ms(unsafe { media_pos() })
}
pub fn dur() -> u64 {
    ms(unsafe { media_dur() })
}
pub fn playing() -> bool {
    unsafe { media_playing() != 0 }
}
pub fn play(p: bool) -> Result<(), String> {
    hr(unsafe { media_play(p as i32) }, "Play/Pause")
}
pub fn seek(p: u64) -> Result<(), String> {
    hr(unsafe { media_seek(p as f64 / 1000.) }, "Seek")
}
pub fn frames() -> i64 {
    unsafe { media_frames() }
}

pub fn fit() {
    unsafe { gui_fit_video() }
}
pub fn actual_rate() -> Option<f64> {
    let actual = unsafe { media_rate_value() };
    (actual.is_finite() && actual > 0.0).then_some(actual)
}
pub fn rate(n: f64) -> Option<f64> {
    if unsafe { media_rate(n) } < 0 {
        return None;
    }
    actual_rate()
}

pub fn seeking() -> bool {
    unsafe { media_seeking() != 0 }
}
pub fn click(id: i32) {
    unsafe { gui_click(id) }
}

pub fn choose() {
    unsafe { gui_browse() }
}
pub fn toggle_mute() -> bool {
    unsafe { media_toggle_mute() != 0 }
}

pub fn is_full() -> bool {
    unsafe { gui_is_full() != 0 }
}
pub fn shown(id: i32) -> bool {
    unsafe { gui_shown(id) != 0 }
}
pub const FULL: i32 = 128;

pub fn open_url(url: &str, hidden: bool) -> Result<(), String> {
    let b = wide(OsStr::new(url));
    hr(
        unsafe { open_url_native(gui_surface(), b.as_ptr(), hidden as i32) },
        "Open HTTPS media",
    )
}
pub fn lan_address() -> Option<OsString> {
    let mut b = [0u16; 64];
    let n = unsafe { local_lan_address(b.as_mut_ptr(), 64) };
    if n > 0 {
        Some(OsString::from_wide(&b[..n as usize]))
    } else {
        None
    }
}
pub const MODE_PC: i32 = 134;
pub const MODE_LAN: i32 = 135;
pub const DIRECT_URL: i32 = 136;

/// Invoke the standard Windows URL handler, not cmd.exe or our media engine.
/// The caller must pass an already validated, explicitly requested URL.
pub fn open_official(url: &str) -> Result<(), String> {
    let url = wide(OsStr::new(url));
    if unsafe { gui_open_official(url.as_ptr()) } == 0 {
        Ok(())
    } else {
        Err("Не удалось передать ссылку системному обработчику.".into())
    }
}

pub fn confirm_leave() -> bool {
    unsafe { gui_confirm_leave() != 0 }
}
pub fn cancel_close() {
    unsafe { gui_cancel_close() }
}
pub fn ambient_source(source: &crate::source::Source) {
    match source {
        crate::source::Source::Local(p) => {
            let path = wide(p.as_os_str());
            unsafe { gui_ambient_source(path.as_ptr(), 1) };
        }
        crate::source::Source::Direct(_) => unsafe { gui_ambient_source(std::ptr::null(), 0) },
    }
}
pub fn scene_metric(which: i32) -> u64 {
    unsafe { gui_scene_metric(which) }
}
pub fn focus(id: i32) {
    unsafe { gui_focus(id) }
}
pub fn take_send_draft() -> Option<(OsString, u64)> {
    let mut out = [0u16; 181];
    let mut revision = 0;
    let n = unsafe { gui_take_send_draft(out.as_mut_ptr(), out.len() as i32, &mut revision) };
    (n >= 0).then(|| (OsString::from_wide(&out[..n as usize]), revision))
}
pub fn clear_send_draft(revision: u64) {
    unsafe { gui_clear_send_draft(revision) }
}

pub fn page() -> i32 {
    unsafe { gui_page() }
}
pub fn join_mode(kind: crate::invitation::Kind) {
    unsafe { gui_join_mode(kind as i32) }
}
pub fn room_context(scope: i32, share: bool) {
    unsafe { gui_room_context(scope, share.into()) }
}
pub fn room_status(kind: i32) {
    unsafe { gui_room_status(kind) }
}
pub fn auth_mode(signed_in: bool, pending: bool, challenge: bool) {
    unsafe { gui_auth_mode(signed_in as i32, pending as i32, challenge as i32) }
}
pub fn resize(w: i32, h: i32) {
    unsafe { gui_resize(w, h) }
}
pub fn chat_metric(which: i32) -> i32 {
    unsafe { gui_chat_metric(which) }
}
pub fn test_chat_wheel(inside: bool, delta: i32) {
    unsafe { gui_test_chat_wheel(inside as i32, delta) }
}

pub fn video_metric(which: i32) -> i32 {
    unsafe { gui_video_metric(which) }
}
pub fn test_seek_hover(permille: i32) -> u64 {
    unsafe { gui_test_seek_hover(permille) }
}
pub fn test_volume(percent: i32) -> i32 {
    unsafe { gui_test_volume(percent) }
}

pub fn type_metric(which: i32) -> i32 {
    unsafe { gui_type_metric(which) }
}

pub fn test_motion_mode(value: i32) {
    unsafe { gui_test_motion_mode(value) }
}
pub fn test_contrast(value: i32) {
    unsafe { gui_test_contrast(value) }
}
pub fn test_suspend_motion() {
    unsafe { gui_test_suspend_motion() }
}
pub fn test_form_tab(start: i32, backwards: bool) -> i32 {
    unsafe { gui_test_form_tab(start, backwards.into()) }
}
pub fn test_hover(id: i32) {
    unsafe { gui_test_hover(id) }
}
pub fn motion_active() -> bool {
    unsafe { gui_motion_active() != 0 }
}
pub fn test_drop(path: &Path, count: u32) -> bool {
    let w = wide(path.as_os_str());
    unsafe { gui_test_drop(w.as_ptr(), count) != 0 }
}
