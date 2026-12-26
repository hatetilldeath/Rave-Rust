//! Native Rave 1.19.1 authentication client (MojoAuth Email Magic Link + Google/FB desktop session).
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const PARSE_APP_ID: &str = "83a03c48-0f97-4f01-8a80-f603ea2a2270";
pub const PARSE_CLIENT_VERSION: &str = "js3.4.1";
pub const GOOGLE_CLIENT_ID: &str =
    "357028413082-cmicufeck5hi8qvk2mthh9jinlo510s4.apps.googleusercontent.com";
pub const FACEBOOK_CLIENT_ID: &str = "554984407980755";
pub const MOJO_API_KEY: &str = "45af6a2e-4c1c-45a5-9874-df1eb3a22fe2";
pub const MOJO_REDIRECT_URL: &str = "https://rave.watch/mojoauth";
pub const GATEKEEPER_SECRET: &str =
    "c3ab8ff13720e8ad9047dd39466b3c8974e592c2fa383d4a3960714caef0c4f2";
pub const CLIENT_VERSION: &str = "1.19.1.2.0";
pub const WEMESH_PLATFORM: &str = "Desktop";
pub const WEMESH_API_VERSION: &str = "5.0";
pub const CHALLENGE_SUPPORT: &str = "web/1";

const RAVE_API_BASES: [&str; 2] = ["https://api.red.wemesh.ca/", "https://api1.a-l-p-a.com/"];
const WALLACE_BASES: [&str; 2] = [
    "https://wallace2.red.wemesh.ca/",
    "https://wallace.prod.wemesh.ca.global.prod.fastly.net/",
];
const PARSE_BASES: [&str; 2] = ["https://api.soborol.com/", "https://api5.a-l-p-a.com/"];
const MOJO_BASES: [&str; 2] = ["https://api.mojoauth.com/", "https://auth.a-l-p-a.com/"];

type HttpWriteCb = extern "C" fn(ctx: *mut std::ffi::c_void, data: *const u8, len: u32);

extern "C" {
    fn win_machine_guid(out: *mut u16, cap: i32) -> i32;
    fn win_http_request(
        method: *const u16,
        url: *const u16,
        headers: *const u16,
        body: *const u8,
        body_len: u32,
        timeout_ms: i32,
        status_out: *mut u32,
        date_out: *mut u16,
        date_cap: i32,
        on_data: HttpWriteCb,
        ctx: *mut std::ffi::c_void,
        err_out: *mut u16,
        err_cap: i32,
    ) -> i32;
}

extern "C" fn collect_http_chunk(ctx: *mut std::ffi::c_void, data: *const u8, len: u32) {
    if ctx.is_null() || data.is_null() || len == 0 {
        return;
    }
    let buf = unsafe { &mut *(ctx as *mut Vec<u8>) };
    let slice = unsafe { std::slice::from_raw_parts(data, len as usize) };
    buf.extend_from_slice(slice);
}

fn wide_z(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn from_wide_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    std::ffi::OsString::from_wide(&buf[..end])
        .to_string_lossy()
        .into_owned()
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub date_header: Option<String>,
    pub body: Vec<u8>,
}

pub trait HttpTransport: Send + Sync {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        timeout_ms: i32,
    ) -> Result<HttpResponse, String>;
}

#[derive(Default)]
pub struct WinHttpTransport;

impl HttpTransport for WinHttpTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        timeout_ms: i32,
    ) -> Result<HttpResponse, String> {
        let method_w = wide_z(method);
        let url_w = wide_z(url);
        let mut hdr_str = String::new();
        for (k, v) in headers {
            if k.bytes().chain(v.bytes()).any(|b| b == b'\r' || b == b'\n' || b == 0) {
                return Err("Invalid HTTP header characters".into());
            }
            hdr_str.push_str(k);
            hdr_str.push_str(": ");
            hdr_str.push_str(v);
            hdr_str.push_str("\r\n");
        }
        let hdr_w = wide_z(&hdr_str);
        let mut status: u32 = 0;
        let mut date_buf = [0u16; 128];
        let mut err_buf = [0u16; 256];
        let mut out_body = Vec::<u8>::new();
        let rc = unsafe {
            win_http_request(
                method_w.as_ptr(),
                url_w.as_ptr(),
                hdr_w.as_ptr(),
                if body.is_empty() {
                    std::ptr::null()
                } else {
                    body.as_ptr()
                },
                u32::try_from(body.len()).map_err(|_| "HTTP body too large".to_string())?,
                timeout_ms,
                &mut status,
                date_buf.as_mut_ptr(),
                date_buf.len() as i32,
                collect_http_chunk,
                (&mut out_body as *mut Vec<u8>) as *mut std::ffi::c_void,
                err_buf.as_mut_ptr(),
                err_buf.len() as i32,
            )
        };
        if rc != 0 {
            return Err(from_wide_z(&err_buf));
        }
        let date_str = from_wide_z(&date_buf);
        Ok(HttpResponse {
            status: status as u16,
            date_header: (!date_str.trim().is_empty()).then_some(date_str),
            body: out_body,
        })
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    hex::encode(h.finalize())
}

pub fn ssaid_from_machine_guid(guid: &str) -> String {
    let first = sha256_hex(&guid.trim().to_lowercase());
    sha256_hex(&first)
}

pub fn compute_ssaid(device_id: &str) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { win_machine_guid(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        let guid = from_wide_z(&buf[..n as usize]);
        if !guid.trim().is_empty() {
            return ssaid_from_machine_guid(&guid);
        }
    }
    sha256_hex(device_id)
}

pub fn generate_uuid_v4() -> String {
    let mut b = [0u8; 16];
    let rng = SystemRandom::new();
    if rng.fill(&mut b).is_err() {
        let now = now_ms() as u64;
        for (i, byte) in b.iter_mut().enumerate() {
            *byte = ((now >> ((i % 8) * 8)) ^ (i as u64 * 73)) as u8;
        }
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn build_request_hash(ts_ms: i64, bearer_token: Option<&str>, body_len: usize) -> String {
    let msg = format!("{}:{}:{}", ts_ms, bearer_token.unwrap_or("null"), body_len);
    let key = hmac::Key::new(hmac::HMAC_SHA256, GATEKEEPER_SECRET.as_bytes());
    let sig = hmac::sign(&key, msg.as_bytes());
    B64.encode(sig.as_ref())
}

/// Parse RFC 1123 / IMF-fixdate ("Fri, 25 Dec 2026 17:15:00 GMT") to Unix ms.
pub fn parse_http_date_ms(header: &str) -> Option<i64> {
    let trimmed = header.trim();
    let after_comma = trimmed.split_once(',').map(|(_, r)| r).unwrap_or(trimmed).trim();
    let parts: Vec<&str> = after_comma.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let day: i64 = parts[0].parse().ok()?;
    let month: i64 = match parts[1].to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };
    let year: i64 = parts[2].parse().ok()?;
    let hms: Vec<&str> = parts[3].split(':').collect();
    if hms.len() != 3 {
        return None;
    }
    let hour: i64 = hms[0].parse().ok()?;
    let min: i64 = hms[1].parse().ok()?;
    let sec: i64 = hms[2].parse().ok()?;
    if !(1..=31).contains(&day) || !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=60).contains(&sec) {
        return None;
    }
    // Howard Hinnant days_from_civil algorithm.
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + hour * 3600 + min * 60 + sec;
    Some(secs * 1000)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaveSession {
    pub provider: String,
    pub parse_object_id: String,
    pub parse_session_token: String,
    pub user_id: Option<u64>,
    pub name: String,
    pub handle: Option<String>,
    pub email: Option<String>,
    pub avatar: Option<String>,
    pub country: Option<String>,
    pub is_age_verified: bool,
    pub device_id: String,
    pub machine_id: String,
    pub saved_at_unix: u64,
}

impl RaveSession {
    pub fn bearer_token(&self) -> &str {
        self.parse_session_token
            .strip_prefix("r:")
            .unwrap_or(&self.parse_session_token)
    }

    pub fn display_label(&self) -> String {
        if let Some(h) = &self.handle {
            let clean = h.trim();
            if !clean.is_empty() {
                return format!("@{}", clean.trim_start_matches('@'));
            }
        }
        if !self.name.trim().is_empty() {
            return self.name.trim().to_owned();
        }
        if let Some(e) = &self.email {
            if !e.trim().is_empty() {
                return e.trim().to_owned();
            }
        }
        "Rave".into()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredAuthFile {
    device_id: String,
    session: Option<RaveSession>,
}

pub fn default_store_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Rave-Rust").join("rave_auth.json"))
}

#[cfg(windows)]
mod dpapi {
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    extern "system" {
        fn CryptProtectData(
            data_in: *const DataBlob,
            sz_data_descr: *const u16,
            optional_entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt_struct: *mut c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            data_in: *const DataBlob,
            sz_data_descr: *mut *mut u16,
            optional_entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt_struct: *mut c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const PREFIX: &str = "dpapi:";

    pub fn protect(plain: &str) -> String {
        if plain.is_empty() || plain.starts_with(PREFIX) {
            return plain.to_owned();
        }
        let mut bytes = plain.as_bytes().to_vec();
        let in_blob = DataBlob {
            cb_data: bytes.len() as u32,
            pb_data: bytes.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok != 0 && !out_blob.pb_data.is_null() && out_blob.cb_data > 0 {
            let enc = unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) };
            let out = format!("{PREFIX}{}", B64.encode(enc));
            unsafe {
                let _ = LocalFree(out_blob.pb_data.cast());
            }
            out
        } else {
            plain.to_owned()
        }
    }

    pub fn unprotect(stored: &str) -> String {
        let Some(b64) = stored.strip_prefix(PREFIX) else {
            return stored.to_owned();
        };
        let Ok(mut raw) = B64.decode(b64) else {
            return String::new();
        };
        let in_blob = DataBlob {
            cb_data: raw.len() as u32,
            pb_data: raw.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok != 0 && !out_blob.pb_data.is_null() && out_blob.cb_data > 0 {
            let dec = unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) };
            let out = String::from_utf8_lossy(dec).into_owned();
            unsafe {
                let _ = LocalFree(out_blob.pb_data.cast());
            }
            out
        } else {
            String::new()
        }
    }
}

#[cfg(not(windows))]
mod dpapi {
    pub fn protect(plain: &str) -> String {
        plain.to_owned()
    }
    pub fn unprotect(stored: &str) -> String {
        stored.to_owned()
    }
}

fn load_or_create_store(path: Option<&Path>) -> StoredAuthFile {
    if let Some(p) = path {
        if let Ok(raw) = fs::read_to_string(p) {
            if let Ok(mut parsed) = serde_json::from_str::<StoredAuthFile>(&raw) {
                let mut migrated_plain = false;
                if let Some(sess) = parsed.session.as_mut() {
                    if sess.parse_session_token.starts_with("dpapi:") {
                        sess.parse_session_token = dpapi::unprotect(&sess.parse_session_token);
                        if sess.parse_session_token.is_empty() {
                            parsed.session = None;
                        }
                    } else if !sess.parse_session_token.is_empty() {
                        migrated_plain = true;
                    }
                }
                if parsed.device_id.starts_with("ravedesktop-") && parsed.device_id.len() >= 20 {
                    if migrated_plain {
                        let _ = save_store(path, &parsed);
                    }
                    return parsed;
                }
                parsed.device_id = format!("ravedesktop-{}", generate_uuid_v4());
                let _ = save_store(path, &parsed);
                return parsed;
            }
        }
    }
    let fresh = StoredAuthFile {
        device_id: format!("ravedesktop-{}", generate_uuid_v4()),
        session: None,
    };
    let _ = save_store(path, &fresh);
    fresh
}

fn save_store(path: Option<&Path>, data: &StoredAuthFile) -> Result<(), String> {
    use std::sync::{Mutex, OnceLock};
    static STORE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let Some(p) = path else {
        return Ok(());
    };
    let _guard = STORE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut to_save = data.clone();
    if let Some(sess) = to_save.session.as_mut() {
        sess.parse_session_token = dpapi::protect(&sess.parse_session_token);
    }
    let json = serde_json::to_string_pretty(&to_save).map_err(|e| e.to_string())?;
    let tmp = p.with_extension(format!("json.tmp.{}", std::process::id()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&tmp, p) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengeInfo {
    pub id: String,
    pub url: String,
    pub provider: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthStatus {
    SignedOut,
    PendingEmail {
        email: String,
        state_id: String,
    },
    PendingBrowser {
        provider: String,
        session_id: String,
        url: String,
    },
    Working(String),
    Challenge(ChallengeInfo),
    SignedIn(RaveSession),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct AuthSnapshot {
    pub seq: u64,
    pub status: AuthStatus,
    pub session: Option<RaveSession>,
    pub notice: String,
}

#[derive(Debug)]
pub(crate) enum ApiError {
    Challenge(ChallengeInfo),
    Banned(String),
    Http(u16, String),
    Other(String),
}

impl ApiError {
    pub(crate) fn into_message(self) -> String {
        match self {
            Self::Challenge(c) => format!(
                "Требуется проверка ({}) — откройте ссылку проверки или повторите позже.",
                c.provider
            ),
            Self::Banned(msg) => format!("Аккаунт ограничен: {msg}"),
            Self::Http(code, msg) => format!("HTTP {code}: {msg}"),
            Self::Other(msg) => msg,
        }
    }
}

pub struct RaveAuthClient {
    http: Arc<dyn HttpTransport>,
    store_path: Option<PathBuf>,
    clock_offset_ms: Mutex<i64>,
    rave_idx: Mutex<usize>,
    wallace_idx: Mutex<usize>,
    dm_jwt_cache: Mutex<Option<(String, i64)>>,
    parse_idx: Mutex<usize>,
    mojo_idx: Mutex<usize>,
    device_id: String,
    ssaid: String,
}

impl RaveAuthClient {
    pub fn new(http: Arc<dyn HttpTransport>, store_path: Option<PathBuf>) -> Self {
        let stored = load_or_create_store(store_path.as_deref());
        let ssaid = compute_ssaid(&stored.device_id);
        Self {
            http,
            store_path,
            clock_offset_ms: Mutex::new(0),
            rave_idx: Mutex::new(0),
            wallace_idx: Mutex::new(0),
            dm_jwt_cache: Mutex::new(None),
            parse_idx: Mutex::new(0),
            mojo_idx: Mutex::new(0),
            device_id: stored.device_id,
            ssaid,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn clock_offset_secs(&self) -> f64 {
        *self.clock_offset_ms.lock().unwrap() as f64 / 1000.0
    }

    pub(crate) fn http_get_json(&self, url: &str, timeout_ms: i32) -> Option<serde_json::Value> {
        let resp = self
            .http
            .request(
                "GET",
                url,
                &[("Accept", "application/json")],
                &[],
                timeout_ms,
            )
            .ok()?;
        if !(200..300).contains(&resp.status) {
            return None;
        }
        serde_json::from_slice(&resp.body).ok()
    }

    pub(crate) fn http_post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
        timeout_ms: i32,
    ) -> Option<serde_json::Value> {
        let bytes = serde_json::to_vec(body).ok()?;
        let resp = self
            .http
            .request(
                "POST",
                url,
                &[
                    ("Content-Type", "application/json"),
                    ("Accept", "application/json"),
                ],
                &bytes,
                timeout_ms,
            )
            .ok()?;
        if !(200..300).contains(&resp.status) {
            return None;
        }
        serde_json::from_slice(&resp.body).ok()
    }

    pub(crate) fn http_put_bytes(
        &self,
        url: &str,
        content_type: &str,
        bytes: &[u8],
        timeout_ms: i32,
    ) -> Result<u16, String> {
        let resp = self.http.request(
            "PUT",
            url,
            &[("Content-Type", content_type)],
            bytes,
            timeout_ms,
        )?;
        Ok(resp.status)
    }

    pub(crate) fn clear_dm_jwt_cache(&self) {
        *self.dm_jwt_cache.lock().unwrap() = None;
    }

    pub(crate) fn fetch_dm_jwt(&self, session: &RaveSession) -> Result<String, ApiError> {
        let now = now_ms();
        {
            let guard = self.dm_jwt_cache.lock().unwrap();
            if let Some((tok, exp_ms)) = guard.as_ref() {
                if now < *exp_ms {
                    return Ok(tok.clone());
                }
            }
        }
        let dev: String =
            url::form_urlencoded::byte_serialize(session.device_id.as_bytes()).collect();
        let path = format!("users/self/validateMe?deviceId={dev}");
        let resp =
            self.gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 12_000)?;
        let json: serde_json::Value =
            serde_json::from_slice(&resp.body).map_err(|e| ApiError::Other(e.to_string()))?;
        let jwt = json
            .get("data")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::Other("validateMe не вернул JWT для DM.".into()))?
            .to_owned();
        // Cache for 50 minutes (official client caches 55 min)
        *self.dm_jwt_cache.lock().unwrap() = Some((jwt.clone(), now + 50 * 60 * 1000));
        Ok(jwt)
    }

    pub(crate) fn persist_profile_update(
        &self,
        name: Option<&str>,
        handle: Option<&str>,
    ) -> Result<Option<RaveSession>, String> {
        let mut s = self.saved_session();
        if let Some(sess) = s.as_mut() {
            if let Some(n) = name.map(str::trim).filter(|x| !x.is_empty()) {
                sess.name = n.to_owned();
            }
            if let Some(h) = handle.map(|x| x.trim().trim_start_matches('@')).filter(|x| !x.is_empty()) {
                sess.handle = Some(h.to_owned());
            }
            self.persist_session(Some(sess.clone()))?;
        }
        Ok(s)
    }

    pub fn installation_id(&self) -> &str {
        self.device_id
            .get(12..)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.device_id)
    }

    #[allow(dead_code)]
    pub fn ssaid(&self) -> &str {
        &self.ssaid
    }

    pub fn saved_session(&self) -> Option<RaveSession> {
        load_or_create_store(self.store_path.as_deref()).session
    }

    fn persist_session(&self, session: Option<RaveSession>) -> Result<(), String> {
        let data = StoredAuthFile {
            device_id: self.device_id.clone(),
            session,
        };
        save_store(self.store_path.as_deref(), &data)
    }

    pub(crate) fn gatekeeper_request(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&serde_json::Value>,
        timeout_ms: i32,
    ) -> Result<HttpResponse, ApiError> {
        self.gatekeeper_request_bases(
            &RAVE_API_BASES,
            &self.rave_idx,
            method,
            path,
            token,
            body,
            timeout_ms,
        )
    }

    pub(crate) fn wallace_request(
        &self,
        method: &str,
        path: &str,
        dm_jwt: &str,
        body: Option<&serde_json::Value>,
        timeout_ms: i32,
    ) -> Result<HttpResponse, ApiError> {
        self.gatekeeper_request_bases(
            &WALLACE_BASES,
            &self.wallace_idx,
            method,
            path,
            Some(dm_jwt),
            body,
            timeout_ms,
        )
    }

    fn gatekeeper_request_bases(
        &self,
        bases: &[&str],
        idx_slot: &Mutex<usize>,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&serde_json::Value>,
        timeout_ms: i32,
    ) -> Result<HttpResponse, ApiError> {
        let body_bytes = match body {
            Some(v) => serde_json::to_vec(v).map_err(|e| ApiError::Other(e.to_string()))?,
            None => Vec::new(),
        };
        for clock_retry in 0..2 {
            let start_idx = *idx_slot.lock().unwrap();
            let mut last_err = None;
            let mut resp_opt = None;
            for step in 0..bases.len() {
                let idx = (start_idx + step) % bases.len();
                let url = format!("{}{}", bases[idx], path.trim_start_matches('/'));
                let offset = *self.clock_offset_ms.lock().unwrap();
                let ts = now_ms() + offset;
                let ts_s = ts.to_string();
                let hash = build_request_hash(ts, token, body_bytes.len());
                let mut hdrs: Vec<(&str, String)> = vec![
                    ("Content-Type", "application/json".into()),
                    ("WeMesh-Platform", WEMESH_PLATFORM.into()),
                    ("Client-Version", CLIENT_VERSION.into()),
                    ("Wemesh-Api-Version", WEMESH_API_VERSION.into()),
                    ("X-Challenge-Support", CHALLENGE_SUPPORT.into()),
                    ("request-ts", ts_s),
                    ("ssaid", self.ssaid.clone()),
                    ("request-hash", hash),
                ];
                if let Some(tok) = token {
                    hdrs.push(("authorization", format!("bearer {tok}")));
                }
                let hdr_refs: Vec<(&str, &str)> =
                    hdrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                match self
                    .http
                    .request(method, &url, &hdr_refs, &body_bytes, timeout_ms)
                {
                    Ok(r) => {
                        *idx_slot.lock().unwrap() = idx;
                        resp_opt = Some(r);
                        break;
                    }
                    Err(e) => last_err = Some(e),
                }
            }
            let resp = resp_opt
                .ok_or_else(|| ApiError::Other(last_err.unwrap_or_else(|| "Network error".into())))?;

            if resp.status == 401 && clock_retry == 0 {
                if let Some(date_hdr) = &resp.date_header {
                    if let Some(server_ms) = parse_http_date_ms(date_hdr) {
                        let new_offset = (server_ms + 500) - now_ms();
                        *self.clock_offset_ms.lock().unwrap() = new_offset;
                        continue;
                    }
                }
            }

            if (200..300).contains(&resp.status) {
                return Ok(resp);
            }

            let text = String::from_utf8_lossy(&resp.body).into_owned();
            if resp.status == 428 {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if v.pointer("/error/code").and_then(|c| c.as_i64()) == Some(-3) {
                        if let Some(ch) = v.pointer("/error/challenge") {
                            let id = ch.get("id").and_then(|x| x.as_str()).unwrap_or("").to_owned();
                            let url = ch.get("url").and_then(|x| x.as_str()).unwrap_or("").to_owned();
                            let provider = ch
                                .get("provider")
                                .and_then(|x| x.as_str())
                                .unwrap_or("challenge")
                                .to_owned();
                            if !url.is_empty() {
                                return Err(ApiError::Challenge(ChallengeInfo { id, url, provider }));
                            }
                        }
                    }
                }
            }
            if resp.status == 403 {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(ban) = v.pointer("/error/banInfo") {
                        let ban_type = ban
                            .get("banType")
                            .and_then(|x| x.as_str())
                            .unwrap_or("restricted");
                        return Err(ApiError::Banned(ban_type.to_owned()));
                    }
                }
            }
            return Err(ApiError::Http(resp.status, summarize_error_body(&text)));
        }
        Err(ApiError::Other("Gatekeeper retry exhausted".into()))
    }

    fn parse_request(&self, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, ApiError> {
        let bytes = serde_json::to_vec(body).map_err(|e| ApiError::Other(e.to_string()))?;
        let start_idx = *self.parse_idx.lock().unwrap();
        let mut last_err = None;
        for step in 0..PARSE_BASES.len() {
            let idx = (start_idx + step) % PARSE_BASES.len();
            let url = format!("{}{}", PARSE_BASES[idx], path.trim_start_matches('/'));
            let hdrs = [("Content-Type", "application/json")];
            match self.http.request("POST", &url, &hdrs, &bytes, 15_000) {
                Ok(resp) => {
                    *self.parse_idx.lock().unwrap() = idx;
                    let text = String::from_utf8_lossy(&resp.body).into_owned();
                    if !(200..300).contains(&resp.status) {
                        return Err(ApiError::Http(resp.status, summarize_error_body(&text)));
                    }
                    return serde_json::from_str(&text)
                        .map_err(|e| ApiError::Other(format!("Parse JSON error: {e}")));
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(ApiError::Other(
            last_err.unwrap_or_else(|| "Parse server unreachable".into()),
        ))
    }

    fn mojo_request(
        &self,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, ApiError> {
        let bytes = match body {
            Some(v) => serde_json::to_vec(v).map_err(|e| ApiError::Other(e.to_string()))?,
            None => Vec::new(),
        };
        let start_idx = *self.mojo_idx.lock().unwrap();
        let mut last_err = None;
        for step in 0..MOJO_BASES.len() {
            let idx = (start_idx + step) % MOJO_BASES.len();
            let url = format!("{}{}", MOJO_BASES[idx], path.trim_start_matches('/'));
            let hdrs = [
                ("X-API-Key", MOJO_API_KEY),
                ("Content-Type", "application/json"),
            ];
            match self.http.request(method, &url, &hdrs, &bytes, 15_000) {
                Ok(resp) => {
                    *self.mojo_idx.lock().unwrap() = idx;
                    let text = String::from_utf8_lossy(&resp.body).into_owned();
                    if !(200..300).contains(&resp.status) {
                        return Err(ApiError::Http(resp.status, summarize_error_body(&text)));
                    }
                    return serde_json::from_str(&text)
                        .map_err(|e| ApiError::Other(format!("MojoAuth JSON error: {e}")));
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(ApiError::Other(
            last_err.unwrap_or_else(|| "MojoAuth unreachable".into()),
        ))
    }

    pub fn send_mojo_magiclink(&self, email: &str, lang: &str) -> Result<String, String> {
        let path = format!(
            "users/magiclink?language={}&redirect_url={}",
            url::form_urlencoded::byte_serialize(lang.as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(MOJO_REDIRECT_URL.as_bytes()).collect::<String>()
        );
        let body = serde_json::json!({ "email": email });
        let data = self
            .mojo_request("POST", &path, Some(&body))
            .map_err(ApiError::into_message)?;
        data.get("state_id")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .ok_or_else(|| "MojoAuth не вернул state_id".into())
    }

    pub fn poll_mojo_status(
        &self,
        state_id: &str,
    ) -> Result<Option<(serde_json::Value, UserInfo)>, String> {
        let path = format!(
            "users/status?state_id={}",
            url::form_urlencoded::byte_serialize(state_id.as_bytes()).collect::<String>()
        );
        let data = self
            .mojo_request("GET", &path, None)
            .map_err(ApiError::into_message)?;
        if data.get("authenticated").and_then(|x| x.as_bool()) != Some(true) {
            return Ok(None);
        }
        let identifier = data
            .pointer("/user/identifier")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_owned();
        let id_token = data
            .pointer("/oauth/id_token")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_owned();
        if identifier.is_empty() || id_token.is_empty() {
            return Err("MojoAuth подтверждён, но отсутствуют identifier или id_token".into());
        }
        let name = identifier
            .split('@')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Rave User")
            .to_owned();
        Ok(Some((
            serde_json::json!({
                "id": identifier,
                "id_token": id_token,
            }),
            UserInfo {
                name,
                avatar: String::new(),
                email: identifier,
            },
        )))
    }

    pub fn browser_login_url(provider: &str, session_id: &str) -> Result<String, String> {
        let app_id = match provider {
            "google" => GOOGLE_CLIENT_ID,
            "facebook" => FACEBOOK_CLIENT_ID,
            _ => return Err("Неподдерживаемый браузерный провайдер".into()),
        };
        Ok(format!(
            "https://rave.io/login.html?provider={provider}&appId={app_id}&si={session_id}"
        ))
    }

    pub fn poll_desktop_session(
        &self,
        provider: &str,
        session_id: &str,
    ) -> Result<Option<(serde_json::Value, UserInfo)>, String> {
        let path = format!("desktop/session/{session_id}");
        match self.gatekeeper_request("GET", &path, None, None, 10_000) {
            Ok(resp) => {
                let data: serde_json::Value = serde_json::from_slice(&resp.body)
                    .map_err(|e| format!("Некорректный JSON от desktop/session: {e}"))?;
                let access_token = data
                    .pointer("/authData/accessToken")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned();
                if access_token.is_empty() {
                    return Err("Вход отменён в браузере.".into());
                }
                let id = data
                    .pointer("/authData/id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned();
                if id.is_empty() {
                    return Err("В ответе провайдера отсутствует authData.id.".into());
                }
                let auth_data = if provider == "google" {
                    serde_json::json!({
                        "id_token": access_token,
                        "id": id,
                    })
                } else {
                    serde_json::json!({
                        "access_token": access_token,
                        "id": id,
                    })
                };
                let name = data
                    .pointer("/userInfo/name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("User Name")
                    .to_owned();
                let avatar = data
                    .pointer("/userInfo/avatar")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned();
                let email = data
                    .pointer("/userInfo/email")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned();
                Ok(Some((
                    auth_data,
                    UserInfo {
                        name,
                        avatar,
                        email,
                    },
                )))
            }
            Err(ApiError::Http(404, _)) => Ok(None),
            Err(e) => Err(e.into_message()),
        }
    }

    pub fn complete_social_login(
        &self,
        provider: &str,
        auth_data: &serde_json::Value,
        user_info: &UserInfo,
        lang: &str,
    ) -> Result<RaveSession, AuthFailure> {
        // Step 1: auth2/{provider}/prelink (best-effort like Rave's v(): tolerates 429 or network timeout).
        if matches!(provider, "google" | "mojo" | "facebook") {
            let prelink_body = serde_json::json!({
                "authData": auth_data,
                "deviceId": self.device_id,
            });
            match self.gatekeeper_request(
                "POST",
                &format!("auth2/{provider}/prelink"),
                None,
                Some(&prelink_body),
                10_000,
            ) {
                Ok(_) | Err(ApiError::Http(429, _)) | Err(ApiError::Other(_)) => {}
                Err(ApiError::Challenge(c)) => return Err(AuthFailure::Challenge(c)),
                Err(e) => return Err(AuthFailure::Message(e.into_message())),
            }
        }

        // Step 2: Parse Server socialLogin -> objectId + sessionToken.
        let parse_body = serde_json::json!({
            "authData": {
                provider: auth_data
            },
            "_ApplicationId": PARSE_APP_ID,
            "_ClientVersion": PARSE_CLIENT_VERSION,
            "_InstallationId": self.installation_id(),
        });
        let parse_res = self
            .parse_request("parse/users", &parse_body)
            .map_err(|e| AuthFailure::Message(e.into_message()))?;
        let parse_object_id = parse_res
            .get("objectId")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AuthFailure::Message("Parse не вернул objectId".into()))?
            .to_owned();
        let parse_session_token = parse_res
            .get("sessionToken")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AuthFailure::Message("Parse не вернул sessionToken".into()))?
            .to_owned();
        let bearer = parse_session_token
            .strip_prefix("r:")
            .unwrap_or(&parse_session_token)
            .to_owned();

        // Step 3: auth2/{provider}/login.
        let plat_id = auth_data
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let platform_body = serde_json::json!({
            "deviceId": self.device_id,
            "platform": provider,
            "lang": lang,
            "parseId": parse_object_id,
            "parseToken": bearer,
            "platId": plat_id,
            "name": user_info.name,
            "avatar": user_info.avatar,
            "email": user_info.email,
        });
        let plat_resp = self
            .gatekeeper_request(
                "POST",
                &format!("auth2/{provider}/login"),
                Some(&bearer),
                Some(&platform_body),
                20_000,
            )
            .map_err(|e| match e {
                ApiError::Challenge(c) => AuthFailure::Challenge(c),
                other => AuthFailure::Message(other.into_message()),
            })?;
        let plat_json = serde_json::from_slice::<serde_json::Value>(&plat_resp.body).ok();

        // Step 4: auth/login (quickLogin) to establish full Rave user session.
        let mut session = RaveSession {
            provider: provider.to_owned(),
            parse_object_id,
            parse_session_token,
            user_id: None,
            name: user_info.name.clone(),
            handle: None,
            email: (!user_info.email.is_empty()).then(|| user_info.email.clone()),
            avatar: (!user_info.avatar.is_empty()).then(|| user_info.avatar.clone()),
            country: None,
            is_age_verified: false,
            device_id: self.device_id.clone(),
            machine_id: self.ssaid.clone(),
            saved_at_unix: (now_ms() / 1000).max(0) as u64,
        };
        if let Some(ref pjson) = plat_json {
            apply_login_fields(&mut session, pjson);
        }
        let quick = self.quick_login_with_session(&mut session, lang)?;
        self.persist_session(Some(quick.clone()))
            .map_err(AuthFailure::Message)?;
        Ok(quick)
    }

    pub fn quick_login_with_session(
        &self,
        session: &mut RaveSession,
        lang: &str,
    ) -> Result<RaveSession, AuthFailure> {
        let body = serde_json::json!({
            "deviceId": self.device_id,
            "machineId": self.ssaid,
            "lang": lang,
        });
        let bearer = session.bearer_token().to_owned();
        let resp = self
            .gatekeeper_request("POST", "auth/login", Some(&bearer), Some(&body), 20_000)
            .map_err(|e| match e {
                ApiError::Challenge(c) => AuthFailure::Challenge(c),
                other => AuthFailure::Message(other.into_message()),
            })?;
        let json: serde_json::Value = serde_json::from_slice(&resp.body)
            .map_err(|e| AuthFailure::Message(format!("auth/login JSON error: {e}")))?;
        apply_login_fields(session, &json);
        session.saved_at_unix = (now_ms() / 1000).max(0) as u64;
        self.persist_session(Some(session.clone()))
            .map_err(AuthFailure::Message)?;
        Ok(session.clone())
    }

    pub fn validate_jwt(&self, session: &RaveSession) -> Result<String, String> {
        let path = format!(
            "users/self/validateMe?deviceId={}",
            url::form_urlencoded::byte_serialize(self.device_id.as_bytes()).collect::<String>()
        );
        let resp = self
            .gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 15_000)
            .map_err(ApiError::into_message)?;
        let raw = String::from_utf8_lossy(&resp.body).trim().to_owned();
        if raw.is_empty() {
            return Err("Пустой ответ от users/self/validateMe".into());
        }
        Ok(raw.trim_matches('"').to_owned())
    }

    pub fn logout(&self, session: Option<&RaveSession>) -> Result<(), String> {
        if let Some(s) = session {
            let path = format!(
                "auth/logout?deviceId={}",
                url::form_urlencoded::byte_serialize(self.device_id.as_bytes()).collect::<String>()
            );
            let _ = self.gatekeeper_request("DELETE", &path, Some(s.bearer_token()), None, 8_000);
            let parse_body = serde_json::json!({
                "_SessionToken": s.parse_session_token,
                "_ApplicationId": PARSE_APP_ID,
                "_ClientVersion": PARSE_CLIENT_VERSION,
                "_InstallationId": self.installation_id(),
            });
            let _ = self.parse_request("parse/logout", &parse_body);
        }
        self.persist_session(None)
    }

    pub(crate) fn persist_avatar_update(
        &self,
        avatar_url: &str,
    ) -> Result<Option<RaveSession>, String> {
        let mut s = self.saved_session();
        if let Some(sess) = s.as_mut() {
            let clean = avatar_url.trim();
            if !clean.is_empty() {
                sess.avatar = Some(clean.to_owned());
            }
            self.persist_session(Some(sess.clone()))?;
        }
        Ok(s)
    }
}

#[derive(Debug, Clone)]
pub struct UserInfo {
    pub name: String,
    pub avatar: String,
    pub email: String,
}

#[derive(Debug)]
pub enum AuthFailure {
    Challenge(ChallengeInfo),
    Message(String),
}

fn apply_login_fields(session: &mut RaveSession, v: &serde_json::Value) {
    let root = v.get("data").unwrap_or(v);
    if let Some(id) = root.get("id").and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok()))
    }) {
        session.user_id = Some(id);
    }
    if let Some(name) = root.get("name").and_then(|x| x.as_str()) {
        if !name.trim().is_empty() {
            session.name = name.trim().to_owned();
        }
    }
    if let Some(handle) = root.get("handle").and_then(|x| x.as_str()) {
        if !handle.trim().is_empty() {
            session.handle = Some(handle.trim().to_owned());
        }
    }
    if let Some(email) = root.get("email").and_then(|x| x.as_str()) {
        if !email.trim().is_empty() {
            session.email = Some(email.trim().to_owned());
        }
    }
    if let Some(country) = root.get("country").and_then(|x| x.as_str()) {
        if !country.trim().is_empty() {
            session.country = Some(country.trim().to_owned());
        }
    }
    if let Some(verified) = root.get("isAgeVerified").and_then(|x| x.as_bool()) {
        session.is_age_verified = verified;
    }
    if let Some(av) = root
        .get("displayAvatar")
        .or_else(|| root.get("display_avatar"))
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        session.avatar = Some(av.to_owned());
    } else if let Some(avs) = root.get("avatars").and_then(|x| x.as_object()) {
        for key in ["large", "medium", "small", "original", "default"] {
            if let Some(url) = avs.get(key).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                session.avatar = Some(url.to_owned());
                break;
            }
        }
    } else if let Some(av) = root
        .get("avatar")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        session.avatar = Some(av.to_owned());
    }
}

fn summarize_error_body(text: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        if let Some(msg) = v
            .pointer("/error/message")
            .or_else(|| v.get("error"))
            .or_else(|| v.get("message"))
            .and_then(|x| x.as_str())
        {
            return msg.chars().take(160).collect();
        }
    }
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(140)
        .collect();
    if clean.is_empty() {
        "пустой ответ сервера".into()
    } else {
        clean
    }
}

pub struct AuthController {
    client: Arc<RaveAuthClient>,
    state: Arc<Mutex<AuthSnapshot>>,
    seq: Arc<AtomicU64>,
    active_attempt: Arc<AtomicU64>,
    cancel_flag: Arc<Mutex<Arc<AtomicBool>>>,
}

impl AuthController {
    pub fn new(store_path: Option<PathBuf>) -> Self {
        let client = Arc::new(RaveAuthClient::new(Arc::new(WinHttpTransport), store_path));
        let saved = client.saved_session();
        let initial = match saved.clone() {
            Some(s) => AuthSnapshot {
                seq: 1,
                status: AuthStatus::SignedIn(s.clone()),
                session: Some(s),
                notice: "Сохранённая сессия Rave загружена.".into(),
            },
            None => AuthSnapshot {
                seq: 1,
                status: AuthStatus::SignedOut,
                session: None,
                notice: "Войдите через Google, Facebook или Email (Magic Link).".into(),
            },
        };
        let controller = Self {
            client,
            state: Arc::new(Mutex::new(initial)),
            seq: Arc::new(AtomicU64::new(1)),
            active_attempt: Arc::new(AtomicU64::new(0)),
            cancel_flag: Arc::new(Mutex::new(Arc::new(AtomicBool::new(false)))),
        };
        if saved.is_some() {
            controller.verify_saved_in_background();
        }
        controller
    }

    pub fn client(&self) -> Arc<RaveAuthClient> {
        self.client.clone()
    }

    pub fn snapshot(&self) -> AuthSnapshot {
        self.state.lock().unwrap().clone()
    }

    pub fn seq(&self) -> u64 {
        self.seq.load(Ordering::Relaxed)
    }

    pub fn apply_avatar_update(&self, avatar_url: &str) {
        let is_signed_in = matches!(self.snapshot().status, AuthStatus::SignedIn(_));
        if !is_signed_in {
            return;
        }
        if let Ok(Some(updated)) = self.client.persist_avatar_update(avatar_url) {
            self.set_state(
                AuthStatus::SignedIn(updated.clone()),
                Some(updated),
                "Аватар обновлён.",
            );
        }
    }

    pub fn apply_profile_update(&self, name: Option<&str>, handle: Option<&str>) {
        let is_signed_in = matches!(self.snapshot().status, AuthStatus::SignedIn(_));
        if !is_signed_in {
            return;
        }
        if let Ok(Some(updated)) = self.client.persist_profile_update(name, handle) {
            self.set_state(
                AuthStatus::SignedIn(updated.clone()),
                Some(updated),
                "Профиль обновлён.",
            );
        }
    }

    pub fn clear_dm_cache(&self) {
        self.client.clear_dm_jwt_cache();
    }

    fn set_state(&self, status: AuthStatus, session: Option<RaveSession>, notice: impl Into<String>) {
        let next_seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        *self.state.lock().unwrap() = AuthSnapshot {
            seq: next_seq,
            status,
            session,
            notice: notice.into(),
        };
    }

    fn begin_attempt(&self) -> (u64, Arc<AtomicBool>) {
        let prev = self.cancel_flag.lock().unwrap().clone();
        prev.store(true, Ordering::Release);
        let flag = Arc::new(AtomicBool::new(false));
        *self.cancel_flag.lock().unwrap() = flag.clone();
        let attempt = self.active_attempt.fetch_add(1, Ordering::AcqRel) + 1;
        (attempt, flag)
    }

    pub fn cancel_pending(&self) {
        let (_, _) = self.begin_attempt();
        let saved = self.client.saved_session();
        if let Some(s) = saved {
            self.set_state(AuthStatus::SignedIn(s.clone()), Some(s), "Ожидание отменено.");
        } else {
            self.set_state(AuthStatus::SignedOut, None, "Вход отменён.");
        }
    }

    pub fn verify_saved_in_background(&self) {
        let Some(mut saved) = self.client.saved_session() else {
            self.set_state(AuthStatus::SignedOut, None, "Нет сохранённой сессии.");
            return;
        };
        let (attempt, cancel) = self.begin_attempt();
        let client = self.client.clone();
        let state = self.state.clone();
        let seq = self.seq.clone();
        let active_attempt = self.active_attempt.clone();
        self.set_state(
            AuthStatus::Working("Проверяем сессию Rave…".into()),
            Some(saved.clone()),
            "Проверяем сессию Rave…",
        );
        thread::spawn(move || {
            let res = client.quick_login_with_session(&mut saved, "ru");
            if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                return;
            }
            let next_seq = seq.fetch_add(1, Ordering::Relaxed) + 1;
            let mut st = state.lock().unwrap();
            match res {
                Ok(verified) => {
                    let jwt_ok = client.validate_jwt(&verified).is_ok();
                    let note = format!(
                        "Вход активен: {} (ID {}{})",
                        verified.display_label(),
                        verified
                            .user_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "—".into()),
                        if jwt_ok { ", JWT OK" } else { "" }
                    );
                    *st = AuthSnapshot {
                        seq: next_seq,
                        status: AuthStatus::SignedIn(verified.clone()),
                        session: Some(verified),
                        notice: note,
                    };
                }
                Err(AuthFailure::Challenge(ch)) => {
                    *st = AuthSnapshot {
                        seq: next_seq,
                        status: AuthStatus::Challenge(ch),
                        session: Some(saved),
                        notice: "Сервер запросил проверку (428 Challenge). Откройте ссылку проверки."
                            .into(),
                    };
                }
                Err(AuthFailure::Message(msg)) => {
                    let expired = msg.contains("401")
                        || msg.contains("403")
                        || msg.to_ascii_lowercase().contains("invalid session token");
                    if expired {
                        let _ = client.persist_session(None);
                        *st = AuthSnapshot {
                            seq: next_seq,
                            status: AuthStatus::SignedOut,
                            session: None,
                            notice: "Сессия истекла — войдите снова.".into(),
                        };
                    } else {
                        *st = AuthSnapshot {
                            seq: next_seq,
                            status: AuthStatus::Error(msg.clone()),
                            session: Some(saved),
                            notice: format!("Не удалось подтвердить сессию: {msg}"),
                        };
                    }
                }
            }
        });
    }

    pub fn start_email_login(&self, raw_email: &str) -> Result<(), String> {
        let email = raw_email.trim().to_owned();
        if email.len() < 5 || !email.contains('@') || !email.contains('.') || email.chars().any(|c| c.is_whitespace()) {
            return Err("Укажите корректный email для Magic Link.".into());
        }
        let (attempt, cancel) = self.begin_attempt();
        let client = self.client.clone();
        let state = self.state.clone();
        let seq = self.seq.clone();
        let active_attempt = self.active_attempt.clone();
        self.set_state(
            AuthStatus::Working(format!("Отправляем письмо на {email}…")),
            self.snapshot().session,
            format!("Отправляем Magic Link на {email}…"),
        );

        thread::spawn(move || {
            let update = |status: AuthStatus, session: Option<RaveSession>, notice: String| {
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                let next_seq = seq.fetch_add(1, Ordering::Relaxed) + 1;
                *state.lock().unwrap() = AuthSnapshot {
                    seq: next_seq,
                    status,
                    session,
                    notice,
                };
            };

            let state_id = match client.send_mojo_magiclink(&email, "ru") {
                Ok(id) => id,
                Err(e) => {
                    update(AuthStatus::Error(e.clone()), None, format!("Ошибка MojoAuth: {e}"));
                    return;
                }
            };

            update(
                AuthStatus::PendingEmail {
                    email: email.clone(),
                    state_id: state_id.clone(),
                },
                None,
                format!("Письмо отправлено на {email}. Перейдите по ссылке из письма…"),
            );

            for _ in 0..600 {
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                thread::sleep(Duration::from_secs(1));
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                match client.poll_mojo_status(&state_id) {
                    Ok(None) => continue,
                    Ok(Some((auth_data, user_info))) => {
                        update(
                            AuthStatus::Working("Подключаем аккаунт Rave…".into()),
                            None,
                            "Email подтверждён! Завершаем вход в Rave…".into(),
                        );
                        finish_social(&client, "mojo", &auth_data, &user_info, &update);
                        return;
                    }
                    Err(e) => {
                        update(AuthStatus::Error(e.clone()), None, format!("Ошибка подтверждения email: {e}"));
                        return;
                    }
                }
            }
            update(
                AuthStatus::Error("Время ожидания письма истекло.".into()),
                None,
                "Время ожидания Magic Link (10 мин) истекло.".into(),
            );
        });
        Ok(())
    }

    pub fn start_browser_login(
        &self,
        provider: &str,
        open_browser: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let session_id = generate_uuid_v4();
        let url = RaveAuthClient::browser_login_url(provider, &session_id)?;
        open_browser(&url)?;

        let (attempt, cancel) = self.begin_attempt();
        let client = self.client.clone();
        let state = self.state.clone();
        let seq = self.seq.clone();
        let active_attempt = self.active_attempt.clone();
        let prov = provider.to_owned();
        let label = if provider == "google" { "Google" } else { "Facebook" };

        self.set_state(
            AuthStatus::PendingBrowser {
                provider: prov.clone(),
                session_id: session_id.clone(),
                url,
            },
            self.snapshot().session,
            format!("Открыт браузер ({label}). Завершите вход во вкладке…"),
        );

        thread::spawn(move || {
            let update = |status: AuthStatus, session: Option<RaveSession>, notice: String| {
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                let next_seq = seq.fetch_add(1, Ordering::Relaxed) + 1;
                *state.lock().unwrap() = AuthSnapshot {
                    seq: next_seq,
                    status,
                    session,
                    notice,
                };
            };

            for _ in 0..300 {
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                thread::sleep(Duration::from_secs(1));
                if cancel.load(Ordering::Acquire) || active_attempt.load(Ordering::Acquire) != attempt {
                    return;
                }
                match client.poll_desktop_session(&prov, &session_id) {
                    Ok(None) => continue,
                    Ok(Some((auth_data, user_info))) => {
                        update(
                            AuthStatus::Working("Завершаем вход в Rave…".into()),
                            None,
                            "Ответ браузера получен. Создаём сессию Rave…".into(),
                        );
                        finish_social(&client, &prov, &auth_data, &user_info, &update);
                        return;
                    }
                    Err(e) => {
                        update(AuthStatus::Error(e.clone()), None, format!("Ошибка входа ({label}): {e}"));
                        return;
                    }
                }
            }
            update(
                AuthStatus::Error("Время ожидания входа в браузере истекло.".into()),
                None,
                "Время ожидания входа (5 мин) истекло.".into(),
            );
        });
        Ok(())
    }

    pub fn logout(&self) {
        let (_, _) = self.begin_attempt();
        let current = self.snapshot().session;
        let client = self.client.clone();
        // Clear local session & transition UI immediately (no Win32 UI freeze).
        let _ = client.persist_session(None);
        client.clear_dm_jwt_cache();
        self.set_state(AuthStatus::SignedOut, None, "Вы вышли из аккаунта Rave.");
        if let Some(s) = current {
            thread::spawn(move || {
                let _ = client.logout(Some(&s));
            });
        }
    }
}

fn finish_social(
    client: &RaveAuthClient,
    provider: &str,
    auth_data: &serde_json::Value,
    user_info: &UserInfo,
    update: &dyn Fn(AuthStatus, Option<RaveSession>, String),
) {
    match client.complete_social_login(provider, auth_data, user_info, "ru") {
        Ok(session) => {
            let note = format!(
                "Вход выполнен: {} (ID {})",
                session.display_label(),
                session
                    .user_id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "—".into())
            );
            update(AuthStatus::SignedIn(session.clone()), Some(session), note);
        }
        Err(AuthFailure::Challenge(ch)) => {
            let note = format!(
                "Требуется проверка {} (HTTP 428). Нажмите «Открыть проверку».",
                ch.provider
            );
            update(AuthStatus::Challenge(ch), None, note);
        }
        Err(AuthFailure::Message(msg)) => {
            update(AuthStatus::Error(msg.clone()), None, format!("Ошибка авторизации: {msg}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockHttp {
        log: Mutex<Vec<(String, String, Vec<(String, String)>, String)>>,
        replies: Mutex<VecDeque<Result<HttpResponse, String>>>,
    }

    impl MockHttp {
        fn new(replies: Vec<Result<HttpResponse, String>>) -> Self {
            Self {
                log: Mutex::new(Vec::new()),
                replies: Mutex::new(replies.into()),
            }
        }
    }

    impl HttpTransport for MockHttp {
        fn request(
            &self,
            method: &str,
            url: &str,
            headers: &[(&str, &str)],
            body: &[u8],
            _timeout_ms: i32,
        ) -> Result<HttpResponse, String> {
            self.log.lock().unwrap().push((
                method.to_owned(),
                url.to_owned(),
                headers
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                String::from_utf8_lossy(body).into_owned(),
            ));
            self.replies
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err("no mock reply".into()))
        }
    }

    #[test]
    fn request_hash_matches_rave_node_vectors() {
        assert_eq!(
            build_request_hash(1_766_680_000_000, None, 0),
            "xlkLOED/QaFN0m4jtJFQAREkLNmd83q+8ayZ17gGm/o="
        );
        assert_eq!(
            build_request_hash(1_766_680_000_000, Some("tok123"), 42),
            "yzDUc1cIdUsT6WTKZ1V96UGPP4Rho8FoIMxZV+CDrP8="
        );
    }

    #[test]
    fn ssaid_double_sha256_matches_node_vector() {
        assert_eq!(
            ssaid_from_machine_guid("TEST-GUID-123 "),
            "463872d8a633742895984369b0fc47c62ad3b107e12a641c1993339d7ff26490"
        );
    }

    #[test]
    fn parses_imf_fixdate() {
        let ms = parse_http_date_ms("Fri, 25 Dec 2026 17:15:00 GMT").unwrap();
        assert_eq!(ms, 1_798_218_900_000);
    }

    #[test]
    fn full_mojo_social_login_flow_with_clock_skew_and_persistence() {
        let temp_path = std::env::temp_dir().join(format!("rave_auth_test_{}.json", generate_uuid_v4()));
        let mock = Arc::new(MockHttp::new(vec![
            // 1. auth2/mojo/prelink -> 200
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: b"{}".to_vec(),
            }),
            // 2. parse/users -> returns objectId & sessionToken
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: br#"{"objectId":"parseObj1","sessionToken":"r:tokSecret123"}"#.to_vec(),
            }),
            // 3. auth2/mojo/login -> 401 with Date header triggers clock skew retry!
            Ok(HttpResponse {
                status: 401,
                date_header: Some("Fri, 25 Dec 2026 17:15:00 GMT".into()),
                body: br#"{"error":"unauthorized"}"#.to_vec(),
            }),
            // 4. auth2/mojo/login retry -> 200
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: br#"{"id":777888,"handle":"tester"}"#.to_vec(),
            }),
            // 5. auth/login -> 200 full profile
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: br#"{"id":777888,"name":"Rave Tester","handle":"tester","country":"RU","isAgeVerified":true}"#.to_vec(),
            }),
        ]));

        let client = RaveAuthClient::new(mock.clone(), Some(temp_path.clone()));
        let auth_data = serde_json::json!({ "id": "user@example.com", "id_token": "mojo.jwt.token" });
        let user_info = UserInfo {
            name: "user".into(),
            avatar: String::new(),
            email: "user@example.com".into(),
        };

        let session = client
            .complete_social_login("mojo", &auth_data, &user_info, "ru")
            .unwrap();
        assert_eq!(session.user_id, Some(777888));
        assert_eq!(session.handle.as_deref(), Some("tester"));
        assert_eq!(session.bearer_token(), "tokSecret123");
        assert!(session.is_age_verified);

        let saved = client.saved_session().unwrap();
        assert_eq!(saved.parse_object_id, "parseObj1");
        assert_eq!(saved.device_id, client.device_id());

        let log = mock.log.lock().unwrap();
        assert_eq!(log.len(), 5);
        assert!(log[0].1.ends_with("auth2/mojo/prelink"));
        assert!(log[1].1.ends_with("parse/users"));
        assert!(log[1].3.contains("\"js3.4.1\""));
        assert!(log[2].1.ends_with("auth2/mojo/login"));
        assert!(log[4].1.ends_with("auth/login"));
        assert!(log[4]
            .2
            .iter()
            .any(|(k, v)| k == "authorization" && v == "bearer tokSecret123"));

        let _ = fs::remove_file(&temp_path);
    }

    #[test]
    fn handles_428_challenge_required() {
        let mock = Arc::new(MockHttp::new(vec![
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: b"{}".to_vec(),
            }),
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: br#"{"objectId":"p1","sessionToken":"r:tok"}"#.to_vec(),
            }),
            Ok(HttpResponse {
                status: 200,
                date_header: None,
                body: b"{}".to_vec(),
            }),
            Ok(HttpResponse {
                status: 428,
                date_header: None,
                body: br#"{"error":{"code":-3,"challenge":{"id":"ch9","url":"https://api.red.wemesh.ca/challenges/ch9","provider":"turnstile"}}}"#.to_vec(),
            }),
        ]));
        let client = RaveAuthClient::new(mock, None);
        let err = client
            .complete_social_login(
                "google",
                &serde_json::json!({"id":"g1","id_token":"jwt"}),
                &UserInfo {
                    name: "G".into(),
                    avatar: String::new(),
                    email: "g@example.com".into(),
                },
                "ru",
            )
            .unwrap_err();
        match err {
            AuthFailure::Challenge(ch) => {
                assert_eq!(ch.id, "ch9");
                assert_eq!(ch.provider, "turnstile");
            }
            other => panic!("Expected Challenge, got {other:?}"),
        }
    }

    #[test]
    fn dpapi_roundtrip_and_plaintext_compat() {
        let plain = "r:test-session-token-12345";
        assert_eq!(dpapi::unprotect(plain), plain);
        let enc = dpapi::protect(plain);
        #[cfg(windows)]
        assert!(enc.starts_with("dpapi:"));
        assert_eq!(dpapi::unprotect(&enc), plain);
        assert_eq!(dpapi::protect(&enc), enc);
    }
}
