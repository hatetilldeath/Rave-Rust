//! Official Rave 1.19.1 REST room API built on top of RaveAuthClient's Gatekeeper signer.
use crate::rave_auth::{now_ms, ApiError, RaveAuthClient, RaveSession};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshListKind {
    Invited,
    Friends,
    Local,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MeshUser {
    pub user_id: u64,
    pub name: String,
    pub handle: Option<String>,
    pub avatar: Option<String>,
    pub country: Option<String>,
    pub is_leader: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeshSummary {
    pub id: String,
    pub server: Option<String>,
    pub url: Option<String>,
    pub video_url: Option<String>,
    pub video_title: Option<String>,
    pub video_author: Option<String>,
    pub video_thumbnail: Option<String>,
    pub video_provider: Option<String>,
    pub video_duration_s: f64,
    pub share_link: Option<String>,
    pub category: Option<String>,
    pub created_at: Option<String>,
    pub originator: Option<u64>,
    pub status: String,
    pub position_s: f64,
    pub time_s: f64,
    pub playback_speed: f64,
    pub is_public: bool,
    pub is_friend: bool,
    pub is_local: bool,
    pub is_live: bool,
    pub privacy_mode: Option<String>,
    pub users: Vec<MeshUser>,
}

impl MeshSummary {
    pub fn short_label(&self) -> String {
        let count = self.users.len();
        let src = self
            .video_title
            .as_deref()
            .or(self.video_url.as_deref())
            .or(self.url.as_deref())
            .unwrap_or("—");
        let short_src: String = src.chars().take(48).collect();
        format!(
            "{} · {} чел. · {} · {}",
            self.id,
            count,
            self.status.to_ascii_uppercase(),
            short_src
        )
    }
}

pub fn is_uuid_v4_shape(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, &b) in bytes.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// Extract a canonical lowercase room UUID from `rave://mesh/<uuid>` or a bare UUID.
pub fn parse_mesh_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if let Some(rest) = trimmed
        .strip_prefix("rave://mesh/")
        .or_else(|| trimmed.strip_prefix("RAVE://mesh/"))
    {
        rest.split(['?', '#', '/']).next().unwrap_or("")
    } else {
        trimmed.split(['?', '#']).next().unwrap_or("")
    };
    is_uuid_v4_shape(candidate).then(|| candidate.to_ascii_lowercase())
}

/// Extract a canonical YouTube video ID from common YouTube URLs.
pub fn parse_youtube_video_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = url::Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let candidate = if host == "youtu.be" {
        parsed.path().trim_start_matches('/').split('/').next()?
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
            return valid_yt_id(v.as_ref()).then(|| v.into_owned());
        }
        let segs: Vec<&str> = parsed.path().trim_start_matches('/').split('/').collect();
        if segs.len() >= 2 && matches!(segs[0], "embed" | "shorts" | "live") {
            segs[1]
        } else {
            return None;
        }
    } else {
        return None;
    };
    valid_yt_id(candidate).then(|| candidate.to_owned())
}

fn valid_yt_id(s: &str) -> bool {
    (6..=20).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn non_empty_str(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(|x| x.as_str()) {
            let t = s.trim();
            if !t.is_empty() {
                return Some(t.to_owned());
            }
        }
    }
    None
}

fn pick_thumbnail(mesh: &Value) -> Option<String> {
    if let Some(s) = non_empty_str(mesh, &["videoThumbnail", "video_thumbnail"]) {
        return Some(s);
    }
    if let Some(thumbs) = mesh.get("thumbnails").and_then(|x| x.as_object()) {
        for key in ["maxres", "high", "medium", "standard", "default", "large", "small"] {
            if let Some(url) = thumbs.get(key).and_then(|x| {
                x.as_str()
                    .or_else(|| x.get("url").and_then(|u| u.as_str()))
            }) {
                let t = url.trim();
                if !t.is_empty() {
                    return Some(t.to_owned());
                }
            }
        }
    }
    None
}

fn pick_avatar(u: &Value) -> Option<String> {
    if let Some(s) = non_empty_str(u, &["avatar"]) {
        return Some(s);
    }
    if let Some(av) = u.get("avatars").and_then(|x| x.as_object()) {
        for key in ["medium", "small", "large", "original", "default"] {
            if let Some(url) = av.get(key).and_then(|x| x.as_str()) {
                let t = url.trim();
                if !t.is_empty() {
                    return Some(t.to_owned());
                }
            }
        }
    }
    None
}

pub fn parse_mesh_user(v: &Value) -> Option<MeshUser> {
    let user_id = v
        .get("user_id")
        .or_else(|| v.get("id"))
        .and_then(|x| {
            x.as_u64()
                .or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok()))
        })?;
    let handle = non_empty_str(v, &["handle"]);
    let name = non_empty_str(v, &["name", "displayName", "display_name"])
        .or_else(|| handle.as_ref().map(|h| format!("@{}", h.trim_start_matches('@'))))
        .unwrap_or_else(|| format!("User {user_id}"));
    let is_leader = v
        .get("is_leader")
        .or_else(|| v.get("isLeader"))
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    Some(MeshUser {
        user_id,
        name,
        handle,
        avatar: pick_avatar(v),
        country: non_empty_str(v, &["country"]),
        is_leader,
    })
}

pub fn parse_mesh_summary(container: &Value) -> Option<MeshSummary> {
    let mesh = container.get("mesh").unwrap_or(container);
    let id = non_empty_str(mesh, &["id"])?;
    let originator = mesh.get("originator").and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok()))
    });
    let users_val = container
        .get("users")
        .or_else(|| mesh.get("users"))
        .and_then(|x| x.as_array());
    let mut users: Vec<MeshUser> = users_val
        .map(|arr| arr.iter().filter_map(parse_mesh_user).collect())
        .unwrap_or_default();
    if let Some(orig) = originator {
        let has_leader = users.iter().any(|u| u.is_leader);
        if !has_leader {
            for u in &mut users {
                if u.user_id == orig {
                    u.is_leader = true;
                }
            }
        }
    }
    let status = non_empty_str(mesh, &["currentState", "current_state", "status"])
        .unwrap_or_else(|| "UNKNOWN".into());
    let position_s = mesh
        .get("position")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(0.0);
    let time_s = mesh
        .get("time")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite())
        .unwrap_or(0.0);
    let playback_speed = mesh
        .get("playback_speed")
        .or_else(|| mesh.get("playbackSpeed"))
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x > 0.0)
        .unwrap_or(1.0);
    let video_duration_s = mesh
        .get("videoDuration")
        .or_else(|| mesh.get("video_duration"))
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(0.0);
    let is_public = mesh.get("isPublic").and_then(|x| x.as_bool()).unwrap_or(false);
    let is_friend = mesh.get("isFriend").and_then(|x| x.as_bool()).unwrap_or(false);
    let is_local = mesh.get("isLocal").and_then(|x| x.as_bool()).unwrap_or(false);
    let is_live = mesh.get("isLive").and_then(|x| x.as_bool()).unwrap_or(false);
    Some(MeshSummary {
        id,
        server: non_empty_str(mesh, &["server"]),
        url: non_empty_str(mesh, &["url", "mediaUrl", "media_url"]),
        video_url: non_empty_str(mesh, &["videoUrl", "video_url"]),
        video_title: non_empty_str(mesh, &["videoTitle", "video_title"]),
        video_author: non_empty_str(mesh, &["videoAuthor", "video_author"]),
        video_thumbnail: pick_thumbnail(mesh),
        video_provider: non_empty_str(mesh, &["videoProvider", "video_provider"]),
        video_duration_s,
        share_link: non_empty_str(mesh, &["shareLink", "share_link"]),
        category: non_empty_str(mesh, &["category"]),
        created_at: non_empty_str(mesh, &["createdAt", "created_at"]),
        originator,
        status,
        position_s,
        time_s,
        playback_speed,
        is_public,
        is_friend,
        is_local,
        is_live,
        privacy_mode: non_empty_str(mesh, &["privacy_mode", "privacyMode"]),
        users,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FriendSummary {
    pub id: u64,
    pub name: String,
    pub handle: Option<String>,
    pub avatar: Option<String>,
    pub country: Option<String>,
    pub is_online: bool,
    pub in_rave: bool,
    pub state: Option<String>,
}

pub fn parse_friend_user(v: &Value) -> Option<FriendSummary> {
    let id = v.get("id").and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok()))
    })?;
    let handle = non_empty_str(v, &["handle"]);
    let name = non_empty_str(v, &["displayName", "display_name", "name"])
        .or_else(|| handle.as_ref().map(|h| format!("@{}", h.trim_start_matches('@'))))
        .unwrap_or_else(|| format!("User {id}"));
    Some(FriendSummary {
        id,
        name,
        handle,
        avatar: pick_avatar(v),
        country: non_empty_str(v, &["country"]),
        is_online: v.get("isOnline").and_then(|x| x.as_bool()).unwrap_or(false),
        in_rave: v.get("inRave").and_then(|x| x.as_bool()).unwrap_or(false),
        state: non_empty_str(v, &["state"]),
    })
}

pub struct RaveApi {
    auth: Arc<RaveAuthClient>,
}

impl RaveApi {
    pub fn new(auth: Arc<RaveAuthClient>) -> Self {
        Self { auth }
    }

    pub fn auth(&self) -> &Arc<RaveAuthClient> {
        &self.auth
    }

    pub fn list_meshes(
        &self,
        session: &RaveSession,
        kind: MeshListKind,
        limit: usize,
    ) -> Result<Vec<MeshSummary>, String> {
        self.list_meshes_page(session, kind, limit, None)
            .map(|(items, _)| items)
    }

    pub fn list_meshes_page(
        &self,
        session: &RaveSession,
        kind: MeshListKind,
        limit: usize,
        cursor: Option<&str>,
    ) -> Result<(Vec<MeshSummary>, Option<String>), String> {
        let dev = url::form_urlencoded::byte_serialize(session.device_id.as_bytes())
            .collect::<String>();
        let mut path = format!(
            "meshes/self?deviceId={dev}&public={}&friends={}&local={}&invited={}&limit={}&lang=en",
            kind == MeshListKind::Public,
            kind == MeshListKind::Friends,
            kind == MeshListKind::Local,
            kind == MeshListKind::Invited,
            limit.clamp(1, 50)
        );
        if let Some(c) = cursor.filter(|s| !s.trim().is_empty()) {
            let enc: String = url::form_urlencoded::byte_serialize(c.as_bytes()).collect();
            path.push_str("&cursor=");
            path.push_str(&enc);
        }
        let resp = self
            .auth
            .gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 15_000)
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("meshes/self JSON error: {e}"))?;
        let items = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_mesh_summary).collect())
            .unwrap_or_default();
        let next = json
            .pointer("/paging/next")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        Ok((items, next))
    }

    pub fn get_mesh(&self, session: &RaveSession, mesh_id: &str) -> Result<MeshSummary, String> {
        let clean = parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                &format!("meshes/{clean}"),
                Some(session.bearer_token()),
                None,
                15_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("GET meshes/{{id}} JSON error: {e}"))?;
        let data = json.get("data").unwrap_or(&json);
        parse_mesh_summary(data).ok_or_else(|| "Ответ meshes/{id} не содержит данных комнаты.".into())
    }

    pub fn update_mesh_state(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        play: bool,
        position_s: f64,
        playback_speed: f64,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let state = if play { "PLAY" } else { "PAUS" };
        let time_s = (now_ms() as f64 / 1000.0) + self.auth.clock_offset_secs();
        let pos_rounded = (position_s.max(0.0) * 100.0).round() / 100.0;
        let time_rounded = (time_s * 100.0).round() / 100.0;
        let body = serde_json::json!({
            "state": state,
            "position": pos_rounded,
            "time": time_rounded,
            "playbackSpeed": playback_speed.clamp(0.25, 4.0),
            "autoPitchCorrected": true,
        });
        self.auth
            .gatekeeper_request(
                "PUT",
                &format!("meshes/{clean}/state"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn leave_mesh(&self, session: &RaveSession, mesh_id: &str) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let dev = url::form_urlencoded::byte_serialize(session.device_id.as_bytes())
            .collect::<String>();
        self.auth
            .gatekeeper_request(
                "DELETE",
                &format!("meshes/{clean}/devices/{dev}/leave"),
                Some(session.bearer_token()),
                None,
                2_500,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn search_meshes(
        &self,
        session: &RaveSession,
        query: &str,
        limit: usize,
    ) -> Result<(Vec<MeshSummary>, Vec<MeshSummary>, Vec<MeshSummary>, Vec<MeshSummary>), String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok((vec![], vec![], vec![], vec![]));
        }
        let body = serde_json::json!({
            "searchQuery": q,
            "limit": limit.clamp(1, 50),
            "deviceId": session.device_id,
            "lang": "en",
        });
        let resp = self
            .auth
            .gatekeeper_request(
                "POST",
                "meshes/search",
                Some(session.bearer_token()),
                Some(&body),
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("meshes/search JSON error: {e}"))?;
        let data = json.get("data").unwrap_or(&json);
        let extract = |k: &str| -> Vec<MeshSummary> {
            data.get(k)
                .and_then(|x| x.as_array())
                .map(|arr| arr.iter().filter_map(parse_mesh_summary).collect())
                .unwrap_or_default()
        };
        Ok((
            extract("invited"),
            extract("friends"),
            extract("local"),
            extract("public"),
        ))
    }

    pub fn list_friends(
        &self,
        session: &RaveSession,
        limit: usize,
    ) -> Result<Vec<FriendSummary>, String> {
        let path = format!("friendships?limit={}", limit.clamp(1, 200));
        let resp = self
            .auth
            .gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 12_000)
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("friendships JSON error: {e}"))?;
        let mut items: Vec<FriendSummary> = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_friend_user).collect())
            .unwrap_or_default();
        // Sort: in-Rave first, then online, then alphabetical.
        items.sort_by(|a, b| {
            b.in_rave
                .cmp(&a.in_rave)
                .then_with(|| b.is_online.cmp(&a.is_online))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(items)
    }

    pub fn list_friend_requests(
        &self,
        session: &RaveSession,
    ) -> Result<Vec<FriendSummary>, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "friendships/requests?state=pendingactionable",
                Some(session.bearer_token()),
                None,
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("friendships/requests JSON error: {e}"))?;
        let items = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_friend_user).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub fn update_friendship(
        &self,
        session: &RaveSession,
        target_user_id: u64,
        accept: bool,
    ) -> Result<(), String> {
        let state = if accept { "friends" } else { "notfriends" };
        let body = serde_json::json!({
            "state": state,
            "id": target_user_id,
        });
        self.auth
            .gatekeeper_request(
                "PUT",
                "friendships",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn invite_to_mesh(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        user_ids: &[u64],
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        if user_ids.is_empty() {
            return Err("Не выбран пользователь для приглашения.".into());
        }
        let body = serde_json::json!({
            "ids": user_ids,
            "deviceId": session.device_id,
        });
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/invites"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn search_users(
        &self,
        session: &RaveSession,
        query: &str,
    ) -> Result<Vec<FriendSummary>, String> {
        let q = query.trim();
        if q.chars().count() < 2 {
            return Ok(vec![]);
        }
        let enc: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
        let path = format!("users/search?q={enc}&friends=false&recents=false&all=true");
        let resp = self
            .auth
            .gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 10_000)
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("users/search JSON error: {e}"))?;
        let items = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_friend_user).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub fn request_friendship(
        &self,
        session: &RaveSession,
        target_user_id: u64,
    ) -> Result<(), String> {
        let body = serde_json::json!({ "id": target_user_id });
        self.auth
            .gatekeeper_request(
                "POST",
                "friendships",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn create_youtube_mesh(
        &self,
        session: &RaveSession,
        raw_url: &str,
    ) -> Result<MeshSummary, String> {
        let yt_id = parse_youtube_video_id(raw_url)
            .ok_or_else(|| "Вставьте корректную ссылку YouTube.".to_string())?;
        let canonical_url = format!("https://www.youtube.com/watch?v={yt_id}");
        let oembed_url = format!(
            "https://www.youtube.com/oembed?url={}&format=json",
            url::form_urlencoded::byte_serialize(canonical_url.as_bytes()).collect::<String>()
        );
        let oembed = self.auth.http_get_json(&oembed_url, 4_000);
        let title = oembed
            .as_ref()
            .and_then(|j| j.get("title").and_then(|x| x.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("YouTube Video")
            .to_owned();
        let author = oembed
            .as_ref()
            .and_then(|j| j.get("author_name").and_then(|x| x.as_str()))
            .map(str::trim)
            .unwrap_or("")
            .to_owned();
        let thumb_hq = format!("https://i.ytimg.com/vi/{yt_id}/hqdefault.jpg");
        let thumb_mq = format!("https://i.ytimg.com/vi/{yt_id}/mqdefault.jpg");
        let thumb_def = format!("https://i.ytimg.com/vi/{yt_id}/default.jpg");
        let thumb_sd = format!("https://i.ytimg.com/vi/{yt_id}/sddefault.jpg");
        let thumb_max = format!("https://i.ytimg.com/vi/{yt_id}/maxresdefault.jpg");

        let res_body = serde_json::json!({
            "author": author,
            "duration": "PT0M0S",
            "isLive": false,
            "providerId": yt_id,
            "title": title,
            "url": canonical_url,
            "thumbnail": thumb_hq,
            "thumbnails": {
                "animated": "",
                "channel": "",
                "default": thumb_def,
                "high": thumb_hq,
                "maxres": thumb_max,
                "medium": thumb_mq,
                "standard": thumb_sd,
            }
        });
        let res_resp = self
            .auth
            .gatekeeper_request(
                "POST",
                "videos/youtube",
                Some(session.bearer_token()),
                Some(&res_body),
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let res_json: Value = serde_json::from_slice(&res_resp.body)
            .map_err(|e| format!("videos/youtube JSON error: {e}"))?;
        let resource_id = res_json
            .pointer("/data/id")
            .or_else(|| res_json.get("id"))
            .and_then(|x| {
                x.as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| x.as_u64().map(|n| n.to_string()))
            })
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Сервер Rave не вернул ID ресурса YouTube.".to_string())?;

        let resource_url = format!("https://api.red.wemesh.ca/videos/youtube/{resource_id}");
        let time_s = (now_ms() as f64 / 1000.0) + self.auth.clock_offset_secs();
        let mesh_body = serde_json::json!({
            "url": resource_url,
            "time": (time_s * 100.0).round() / 100.0,
            "deviceId": session.device_id,
        });
        let mesh_resp = self
            .auth
            .gatekeeper_request(
                "POST",
                "meshes",
                Some(session.bearer_token()),
                Some(&mesh_body),
                15_000,
            )
            .map_err(ApiError::into_message)?;
        let mesh_json: Value = serde_json::from_slice(&mesh_resp.body)
            .map_err(|e| format!("POST meshes JSON error: {e}"))?;
        let data = mesh_json.get("data").unwrap_or(&mesh_json);
        let mut summary = parse_mesh_summary(data).or_else(|| {
            data.get("id")
                .and_then(|x| x.as_str())
                .and_then(|id| self.get_mesh(session, id).ok())
        }).ok_or_else(|| "Сервер Rave не вернул данные новой комнаты.".to_string())?;
        if summary.video_title.is_none() {
            summary.video_title = Some(title);
        }
        if summary.video_url.is_none() {
            summary.video_url = Some(canonical_url);
        }
        if summary.video_thumbnail.is_none() {
            summary.video_thumbnail = Some(thumb_hq);
        }
        if summary.video_provider.is_none() {
            summary.video_provider = Some("youtube".into());
        }
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mesh_ids_from_bare_and_deep_link() {
        let id = "123e4567-e89b-12d3-a456-426614174000";
        assert_eq!(parse_mesh_id(id).as_deref(), Some(id));
        assert_eq!(
            parse_mesh_id(&format!("rave://mesh/{id}?ref=friend")).as_deref(),
            Some(id)
        );
        assert_eq!(parse_mesh_id("https://rave.watch/abc123"), None);
        assert_eq!(parse_mesh_id("not-a-uuid"), None);
    }

    #[test]
    fn parses_mesh_list_container_and_live_fields() {
        let list_item = serde_json::json!({
            "mesh": {
                "id": "123e4567-e89b-12d3-a456-426614174000",
                "server": "m1.rave.test",
                "currentState": "play",
                "originator": 42,
                "position": 12.34,
                "time": 1798218900.5,
                "mediaUrl": "https://api.red.wemesh.ca/videos/youtube/abc",
                "videoUrl": "https://www.youtube.com/watch?v=abc123",
                "videoTitle": "Cool Music Video",
                "videoAuthor": "Channel",
                "videoProvider": "youtube",
                "videoDuration": 240.0,
                "videoThumbnail": "https://i.ytimg.com/vi/abc123/hqdefault.jpg",
                "isPublic": true,
                "playbackSpeed": 1.25
            },
            "users": [
                { "id": 42, "name": "", "handle": "alice", "avatar": "https://cdn.example/a.jpg", "country": "US" },
                { "user_id": "99", "displayName": "Bob" }
            ]
        });
        let s = parse_mesh_summary(&list_item).unwrap();
        assert_eq!(s.id, "123e4567-e89b-12d3-a456-426614174000");
        assert_eq!(s.server.as_deref(), Some("m1.rave.test"));
        assert_eq!(s.status, "play");
        assert_eq!(s.video_title.as_deref(), Some("Cool Music Video"));
        assert_eq!(s.video_provider.as_deref(), Some("youtube"));
        assert_eq!(s.video_thumbnail.as_deref(), Some("https://i.ytimg.com/vi/abc123/hqdefault.jpg"));
        assert!(s.is_public);
        assert!((s.position_s - 12.34).abs() < 1e-6);
        assert!((s.playback_speed - 1.25).abs() < 1e-6);
        assert_eq!(s.users.len(), 2);
        assert!(s.users[0].is_leader);
        assert_eq!(s.users[0].name, "@alice");
        assert_eq!(s.users[0].avatar.as_deref(), Some("https://cdn.example/a.jpg"));
        assert_eq!(s.users[1].user_id, 99);
        assert_eq!(s.users[1].name, "Bob");
    }

    #[test]
    fn parses_friend_summary_with_status_flags() {
        let f = serde_json::json!({
            "id": 777,
            "displayName": "Alex",
            "handle": "alex_ok",
            "avatar": "https://cdn.example/alex.jpg",
            "country": "RU",
            "isOnline": true,
            "inRave": true,
            "state": "WATCHING"
        });
        let parsed = parse_friend_user(&f).unwrap();
        assert_eq!(parsed.id, 777);
        assert_eq!(parsed.name, "Alex");
        assert_eq!(parsed.handle.as_deref(), Some("alex_ok"));
        assert_eq!(parsed.country.as_deref(), Some("RU"));
        assert!(parsed.is_online);
        assert!(parsed.in_rave);
        assert_eq!(parsed.state.as_deref(), Some("WATCHING"));
    }

    #[test]
    fn parses_youtube_video_ids_from_supported_urls() {
        assert_eq!(
            parse_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            parse_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            parse_youtube_video_id("https://youtube.com/shorts/abcDEF12345").as_deref(),
            Some("abcDEF12345")
        );
        assert_eq!(parse_youtube_video_id("https://example.com/watch?v=abc"), None);
        assert_eq!(parse_youtube_video_id("not-a-url"), None);
    }
}
