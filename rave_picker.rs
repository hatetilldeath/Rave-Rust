//! Inline Edge WebView2 browser pane docked inside the main Rave-Rust window.
//! Supports opening YouTube, VK Видео, Rutube, Google/WEB, Twitch, SoundCloud, etc.,
//! and auto-detects when the user clicks a video page to create & start a room automatically.
use std::cell::RefCell;
use std::sync::mpsc;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2Environment,
        COREWEBVIEW2_COLOR,
    },
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler,
};
use windows::{
    core::{Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HWND, RECT},
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
    },
};

pub const BROWSE_BAR_HEIGHT_DP: f32 = 56.0;

pub struct PickerPollEvent {
    pub url: Option<String>,
    pub auto_video: Option<(String, String)>,
}

struct InlineBrowser {
    parent: HWND,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    visible: bool,
    provider: String,
    last_url: String,
    initial_url: String,
    auto_fired_for: String,
}

thread_local! {
    static BROWSER: RefCell<Option<InlineBrowser>> = const { RefCell::new(None) };
}

pub fn bar_height_px(hwnd: HWND) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 };
    (BROWSE_BAR_HEIGHT_DP * dpi).round() as i32
}

pub fn normalize_input_to_url(raw: &str) -> String {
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

fn is_valid_vk_video_pair(id: &str) -> bool {
    let Some((oid, vid)) = id.split_once('_') else {
        return false;
    };
    let oid_digits = oid.strip_prefix('-').unwrap_or(oid);
    !oid_digits.is_empty()
        && oid_digits.len() <= 16
        && oid_digits.bytes().all(|b| b.is_ascii_digit())
        && !vid.is_empty()
        && vid.len() <= 16
        && vid.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_yt_id(id: &str) -> bool {
    (6..=20).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Returns Some(canonical_video_url) when the URL points to a playable video page
/// rather than a homepage, feed, channel, or search results page.
pub fn extract_auto_video_url(raw: &str) -> Option<String> {
    let u = url::Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?.to_ascii_lowercase();
    let path = u.path();
    let path_low = path.to_ascii_lowercase();

    // YouTube
    if host == "youtu.be" {
        let seg = path.trim_matches('/').split('/').next().unwrap_or("");
        if is_valid_yt_id(seg) {
            return Some(format!("https://www.youtube.com/watch?v={seg}"));
        }
        return None;
    }
    if host == "youtube.com" || host.ends_with(".youtube.com") {
        if path_low == "/watch" {
            if let Some((_, v)) = u.query_pairs().find(|(k, _)| k == "v") {
                if is_valid_yt_id(v.as_ref()) {
                    return Some(format!("https://www.youtube.com/watch?v={v}"));
                }
            }
        }
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        if segs.len() >= 2 && matches!(segs[0], "shorts" | "live") && is_valid_yt_id(segs[1]) {
            return Some(format!("https://www.youtube.com/watch?v={}", segs[1]));
        }
        return None;
    }

    // VK Видео / VK
    if host.ends_with("vkvideo.ru") || host.ends_with("vk.com") || host.ends_with("vk.ru") {
        if let Some((_, z)) = u.query_pairs().find(|(k, _)| k == "z") {
            let z_clean = z.split('/').next().unwrap_or("");
            if let Some(id) = z_clean.strip_prefix("video") {
                if is_valid_vk_video_pair(id) {
                    return Some(format!("https://vkvideo.ru/video{id}"));
                }
            }
        }
        if let Some(rest) = path_low.strip_prefix("/video") {
            let id = rest.trim_matches('/').split('/').next().unwrap_or("");
            if is_valid_vk_video_pair(id) {
                return Some(format!("https://vkvideo.ru/video{id}"));
            }
        }
        return None;
    }

    // Rutube (videos & shorts)
    if host.ends_with("rutube.ru") {
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        if segs.len() >= 2 && matches!(segs[0], "video" | "shorts") && segs[1].len() >= 10 {
            return Some(format!("https://rutube.ru/video/{}/", segs[1]));
        }
        return None;
    }

    // X (Twitter) status with video
    if host == "x.com" || host.ends_with("twitter.com") {
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        if segs.len() >= 3
            && segs[1] == "status"
            && segs[2].len() >= 8
            && segs[2].bytes().all(|b| b.is_ascii_digit())
        {
            return Some(u.as_str().to_owned());
        }
        return None;
    }

    // rave.dj mix
    if host.ends_with("rave.dj") {
        let seg = path.trim_matches('/');
        if seg.len() >= 6 && !seg.contains('/') && !matches!(seg, "create" | "about" | "privacy") {
            return Some(u.as_str().to_owned());
        }
        return None;
    }

    // Twitch VOD
    if host.ends_with("twitch.tv") {
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        if segs.len() >= 2
            && segs[0] == "videos"
            && segs[1].chars().all(|c| c.is_ascii_digit())
            && segs[1].len() >= 5
        {
            return Some(format!("https://www.twitch.tv/videos/{}", segs[1]));
        }
        return None;
    }

    // SoundCloud track
    if host.ends_with("soundcloud.com") {
        let segs: Vec<&str> = path
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        if segs.len() == 2
            && !matches!(
                segs[0].to_ascii_lowercase().as_str(),
                "discover" | "search" | "feed" | "you" | "stream" | "charts" | "upload" | "pages"
            )
            && !matches!(
                segs[1].to_ascii_lowercase().as_str(),
                "sets" | "likes" | "reposts" | "tracks" | "albums" | "followers" | "following"
            )
        {
            return Some(u.as_str().to_owned());
        }
        return None;
    }

    // Vimeo
    if host == "vimeo.com" || host == "www.vimeo.com" {
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        if segs.len() == 1 && segs[0].len() >= 5 && segs[0].chars().all(|c| c.is_ascii_digit()) {
            return Some(u.as_str().to_owned());
        }
        return None;
    }

    // Netflix / Crunchyroll / Tubi
    if host.ends_with("netflix.com") && path_low.starts_with("/watch/") {
        return Some(u.as_str().to_owned());
    }
    if host.ends_with("crunchyroll.com") && path_low.contains("/watch/") {
        return Some(u.as_str().to_owned());
    }
    if host.ends_with("tubitv.com")
        && (path_low.starts_with("/movies/") || path_low.starts_with("/tv-shows/"))
    {
        return Some(u.as_str().to_owned());
    }

    None
}

fn current_webview_url(wv: &ICoreWebView2) -> Option<String> {
    let mut ptr = PWSTR(std::ptr::null_mut());
    unsafe {
        wv.Source(&mut ptr).ok()?;
    }
    let s = CoTaskMemPWSTR::from(ptr).to_string();
    (!s.is_empty()).then_some(s)
}

fn apply_bounds(b: &InlineBrowser) {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(b.parent, &mut rc);
        let top = bar_height_px(b.parent).min(rc.bottom.max(0));
        let _ = b.controller.SetBounds(RECT {
            left: 0,
            top,
            right: rc.right,
            bottom: rc.bottom,
        });
        let _ = b.controller.NotifyParentWindowPositionChanged();
    }
}

pub fn open_inline(
    parent: HWND,
    env: &ICoreWebView2Environment,
    provider: &str,
    initial_url: &str,
) -> Result<String, String> {
    let url = normalize_input_to_url(initial_url);

    let reused = BROWSER.with(|cell| {
        if let Some(b) = cell.borrow_mut().as_mut() {
            b.parent = parent;
            b.provider = provider.to_owned();
            b.initial_url = url.clone();
            b.last_url = url.clone();
            b.auto_fired_for.clear();
            b.visible = true;
            apply_bounds(b);
            unsafe {
                let wide = HSTRING::from(url.as_str());
                let _ = b.webview.Navigate(PCWSTR(wide.as_ptr()));
                let _ = b.controller.SetIsVisible(true);
            }
            return true;
        }
        false
    });
    if reused {
        return Ok(url);
    }

    let env_clone = env.clone();
    let controller = {
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                env_clone
                    .CreateCoreWebView2Controller(parent, &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, ctrl| {
                hr?;
                let _ = tx.send(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )
        .map_err(|e| format!("Inline browser ctrl: {e}"))?;
        rx.recv()
            .map_err(|_| "Inline browser channel closed".to_string())?
            .map_err(|e| format!("Inline browser init: {e}"))?
    };

    unsafe {
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: 15,
                G: 15,
                B: 18,
            });
        }
    }
    let webview = unsafe { controller.CoreWebView2().map_err(|e| e.to_string())? };
    unsafe {
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(true);
        }
        let wide = HSTRING::from(url.as_str());
        let _ = webview.Navigate(PCWSTR(wide.as_ptr()));
        let _ = controller.SetIsVisible(true);
    }

    BROWSER.with(|cell| {
        let b = InlineBrowser {
            parent,
            controller,
            webview,
            visible: true,
            provider: provider.to_owned(),
            last_url: url.clone(),
            initial_url: url.clone(),
            auto_fired_for: String::new(),
        };
        apply_bounds(&b);
        *cell.borrow_mut() = Some(b);
    });
    Ok(url)
}

pub fn hide_inline() {
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow_mut().as_mut() {
            b.visible = false;
            b.auto_fired_for.clear();
            unsafe {
                let _ = b.controller.SetIsVisible(false);
            }
        }
    });
}

pub fn close_picker() {
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow_mut().take() {
            unsafe {
                let _ = b.controller.Close();
            }
        }
    });
}

pub fn resize_inline() {
    BROWSER.with(|cell| {
        if let Ok(guard) = cell.try_borrow() {
            if let Some(b) = guard.as_ref() {
                if b.visible {
                    apply_bounds(b);
                }
            }
        }
    });
}

pub fn go_back() {
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow().as_ref() {
            unsafe {
                let _ = b.webview.GoBack();
            }
        }
    });
}

pub fn go_forward() {
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow().as_ref() {
            unsafe {
                let _ = b.webview.GoForward();
            }
        }
    });
}

pub fn reload() {
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow().as_ref() {
            unsafe {
                let _ = b.webview.Reload();
            }
        }
    });
}

pub fn navigate(raw: &str) -> Option<String> {
    let url = normalize_input_to_url(raw);
    BROWSER.with(|cell| {
        if let Some(b) = cell.borrow_mut().as_mut() {
            b.last_url = url.clone();
            b.auto_fired_for.clear();
            unsafe {
                let wide = HSTRING::from(url.as_str());
                let _ = b.webview.Navigate(PCWSTR(wide.as_ptr()));
            }
            return Some(url);
        }
        None
    })
}

pub fn current_selection() -> Option<(String, String)> {
    BROWSER.with(|cell| {
        let guard = cell.borrow();
        let b = guard.as_ref()?;
        let url = current_webview_url(&b.webview).unwrap_or_else(|| b.last_url.clone());
        let normalized = extract_auto_video_url(&url).unwrap_or(url);
        Some((b.provider.clone(), normalized))
    })
}

pub fn is_visible() -> bool {
    BROWSER.with(|cell| cell.borrow().as_ref().map(|b| b.visible).unwrap_or(false))
}

pub fn poll_inline() -> PickerPollEvent {
    let mut out = PickerPollEvent {
        url: None,
        auto_video: None,
    };
    BROWSER.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return;
        };
        let Some(b) = guard.as_mut() else {
            return;
        };
        if !b.visible {
            return;
        }
        let Some(url) = current_webview_url(&b.webview) else {
            return;
        };
        if url != b.last_url {
            b.last_url = url.clone();
            out.url = Some(url.clone());
        }
        if url != b.initial_url && url != b.auto_fired_for {
            if let Some(video_url) = extract_auto_video_url(&url) {
                b.auto_fired_for = url;
                b.visible = false;
                unsafe {
                    let _ = b.controller.SetIsVisible(false);
                }
                out.auto_video = Some((b.provider.clone(), video_url));
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_auto_video_urls_and_skips_browse_pages() {
        assert_eq!(extract_auto_video_url("https://www.youtube.com/"), None);
        assert_eq!(
            extract_auto_video_url("https://www.youtube.com/results?search_query=cat"),
            None
        );
        assert_eq!(
            extract_auto_video_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_auto_video_url("https://www.youtube.com/shorts/abcdef12345").as_deref(),
            Some("https://www.youtube.com/watch?v=abcdef12345")
        );
        assert_eq!(extract_auto_video_url("https://vkvideo.ru/"), None);
        assert_eq!(
            extract_auto_video_url("https://vkvideo.ru/video-123456_789012").as_deref(),
            Some("https://vkvideo.ru/video-123456_789012")
        );
        assert_eq!(
            extract_auto_video_url("https://vk.com/feed?z=video-123456_789012%2Fclub123").as_deref(),
            Some("https://vkvideo.ru/video-123456_789012")
        );
        assert_eq!(extract_auto_video_url("https://rutube.ru/"), None);
        assert_eq!(
            extract_auto_video_url("https://rutube.ru/video/a1b2c3d4e5f6g7h8/").as_deref(),
            Some("https://rutube.ru/video/a1b2c3d4e5f6g7h8/")
        );
        assert_eq!(extract_auto_video_url("https://soundcloud.com/discover"), None);
        assert_eq!(
            extract_auto_video_url("https://soundcloud.com/artist/song-name").as_deref(),
            Some("https://soundcloud.com/artist/song-name")
        );
        assert_eq!(extract_auto_video_url("https://www.google.com/search?q=movie"), None);
        assert_eq!(
            extract_auto_video_url("https://www.twitch.tv/videos/2345678901").as_deref(),
            Some("https://www.twitch.tv/videos/2345678901")
        );
        assert_eq!(extract_auto_video_url("https://vkvideo.ru/video_not_digits"), None);
        assert_eq!(extract_auto_video_url("https://www.youtube.com/watch?v=bad!id"), None);
        assert_eq!(
            extract_auto_video_url("https://youtu.be/dQw4w9WgXcQ?t=10").as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_auto_video_url("https://rutube.ru/shorts/a1b2c3d4e5f6g7h8/").as_deref(),
            Some("https://rutube.ru/video/a1b2c3d4e5f6g7h8/")
        );
        assert_eq!(
            extract_auto_video_url("https://x.com/user/status/187654321098765").as_deref(),
            Some("https://x.com/user/status/187654321098765")
        );
        assert_eq!(extract_auto_video_url("https://x.com/explore"), None);
        assert_eq!(
            extract_auto_video_url("https://rave.dj/abc123XYZ").as_deref(),
            Some("https://rave.dj/abc123XYZ")
        );
        assert_eq!(extract_auto_video_url("https://rave.dj/create"), None);
    }
}
