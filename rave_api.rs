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

fn extract_resource_id(json: &Value) -> Option<String> {
    json.pointer("/data/id")
        .or_else(|| json.get("id"))
        .and_then(|x| {
            x.as_str()
                .map(ToOwned::to_owned)
                .or_else(|| x.as_u64().map(|n| n.to_string()))
        })
        .filter(|s| !s.is_empty())
}

pub fn detect_provider_from_host(host: &str) -> &'static str {
    let h = host.to_ascii_lowercase();
    if h == "youtu.be" || h.ends_with("youtube.com") {
        "youtube"
    } else if h.ends_with("vkvideo.ru") || h.ends_with("vk.com") || h.ends_with("vk.ru") {
        "vk"
    } else if h.ends_with("rutube.ru") {
        "rutube"
    } else if h.ends_with("twitch.tv") {
        "twitch"
    } else if h.ends_with("soundcloud.com") {
        "soundcloud"
    } else if h.ends_with("vimeo.com") {
        "vimeo"
    } else if h == "x.com" || h.ends_with("twitter.com") {
        "x"
    } else if h.ends_with("netflix.com") {
        "netflix"
    } else if h.ends_with("primevideo.com") || h.ends_with("amazon.com") {
        "prime"
    } else if h.ends_with("max.com") || h.ends_with("hbomax.com") {
        "hbo"
    } else if h.ends_with("crunchyroll.com") {
        "crunchyroll"
    } else if h.ends_with("tubitv.com") {
        "tubi"
    } else if h == "drive.google.com" {
        "drive"
    } else if h.ends_with("rave.dj") {
        "rave-dj"
    } else {
        "web"
    }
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
    if let Some(s) = non_empty_str(
        mesh,
        &[
            "videoThumbnail",
            "video_thumbnail",
            "thumbnail",
            "thumb",
            "poster",
            "image",
            "preview",
            "thumbnailUrl",
        ],
    ) {
        return Some(s);
    }
    for field in ["thumbnails", "videoThumbnails", "images"] {
        if let Some(thumbs) = mesh.get(field).and_then(|x| x.as_object()) {
            for key in [
                "maxres",
                "high",
                "medium",
                "standard",
                "default",
                "large",
                "small",
                "url",
            ] {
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
        if let Some(arr) = mesh.get(field).and_then(|x| x.as_array()) {
            for item in arr.iter().rev() {
                let maybe = item
                    .as_str()
                    .or_else(|| item.get("url").and_then(|u| u.as_str()));
                if let Some(url) = maybe.map(str::trim).filter(|s| !s.is_empty()) {
                    return Some(url.to_owned());
                }
            }
        }
    }
    None
}

pub fn pick_avatar(u: &Value) -> Option<String> {
    if let Some(s) = non_empty_str(u, &["displayAvatar", "display_avatar"]) {
        return Some(s);
    }
    if let Some(av) = u.get("avatars").and_then(|x| x.as_object()) {
        for key in ["large", "medium", "small", "original", "default"] {
            if let Some(url) = av.get(key).and_then(|x| x.as_str()) {
                let t = url.trim();
                if !t.is_empty() {
                    return Some(t.to_owned());
                }
            }
        }
    }
    if let Some(s) = non_empty_str(u, &["avatar", "photo", "picture"]) {
        return Some(s);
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmThread {
    pub thread_id: String,
    pub peer_id: Option<u64>,
    pub peer_name: String,
    pub peer_avatar: Option<String>,
    pub last_text: String,
    pub last_ts_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DmMessage {
    pub id: String,
    pub from: u64,
    pub text: String,
    pub ts_ms: i64,
    pub media_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YouTubeSearchItem {
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub duration: String,
    pub thumbnail: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub author: Option<String>,
    pub thumbnail: Option<String>,
    pub provider: Option<String>,
    pub duration_s: f64,
    pub resume_s: f64,
}

pub fn parse_history_item(v: &Value) -> Option<HistoryItem> {
    let vid = v.get("video").unwrap_or(v);
    let url = non_empty_str(vid, &["url", "videoUrl", "mediaUrl"])?;
    let id = non_empty_str(v, &["id", "historyId"])
        .or_else(|| non_empty_str(vid, &["id", "providerId"]))
        .unwrap_or_else(|| url.clone());
    let title = non_empty_str(vid, &["title", "videoTitle"]).unwrap_or_else(|| url.clone());
    let duration_s = vid
        .get("duration")
        .or_else(|| vid.get("videoDuration"))
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(0.0);
    let resume_s = v
        .pointer("/stats/resumePosition")
        .or_else(|| v.pointer("/stats/position"))
        .or_else(|| v.get("resumePosition"))
        .or_else(|| v.get("position"))
        .or_else(|| vid.get("resumePosition"))
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(0.0);
    let provider = non_empty_str(vid, &["videoProvider", "provider"]).or_else(|| {
        if url.contains("youtube.com") || url.contains("youtu.be") {
            Some("youtube".into())
        } else if url.contains("vk.com") || url.contains("vkvideo") {
            Some("vk".into())
        } else if url.contains("soundcloud.com") {
            Some("soundcloud".into())
        } else if url.contains("rutube.ru") {
            Some("rutube".into())
        } else {
            None
        }
    });
    let thumbnail = pick_thumbnail(vid).or_else(|| {
        parse_youtube_video_id(&url).map(|yid| format!("https://i.ytimg.com/vi/{yid}/hqdefault.jpg"))
    });
    Some(HistoryItem {
        id,
        url,
        title,
        author: non_empty_str(vid, &["author", "videoAuthor"]),
        thumbnail,
        provider,
        duration_s,
        resume_s,
    })
}

fn parse_ts_ms(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                if i.abs() > 1_000_000_000_000 { i } else { i.saturating_mul(1000) }
            } else if let Some(f) = n.as_f64() {
                if f.abs() > 1_000_000_000_000.0 { f as i64 } else { (f * 1000.0) as i64 }
            } else {
                0
            }
        }
        Some(Value::String(s)) => {
            if let Ok(i) = s.trim().parse::<i64>() {
                if i.abs() > 1_000_000_000_000 { i } else { i.saturating_mul(1000) }
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn validate_path_segment(raw: &str, err_msg: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty()
        || s.contains("..")
        || s.chars().any(|c| matches!(c, '/' | '\\' | '?' | '#' | '%') || c.is_whitespace() || c.is_control())
    {
        return Err(err_msg.into());
    }
    Ok(s.to_owned())
}

pub fn parse_dm_message(v: &Value) -> Option<DmMessage> {
    let id = non_empty_str(v, &["id", "messageId", "correlateId"])?;
    let from = v
        .get("originator")
        .or_else(|| v.get("senderId"))
        .or_else(|| v.get("from"))
        .and_then(|x| {
            x.as_u64()
                .or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok()))
        })
        .unwrap_or(0);
    let body = v.get("messageBody").unwrap_or(v);
    let text = non_empty_str(body, &["chat", "text", "transcript"]).unwrap_or_default();
    let media_url = body
        .get("media")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.first())
        .and_then(|m| {
            m.as_str()
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
                .map(ToOwned::to_owned)
                .or_else(|| non_empty_str(m, &["url", "thumbnailUrl"]))
        });
    if text.is_empty() && media_url.is_none() {
        return None;
    }
    let ts_ms = parse_ts_ms(
        v.get("timestamp")
            .or_else(|| v.get("createdAt"))
            .or_else(|| v.get("sentAt")),
    );
    Some(DmMessage {
        id,
        from,
        text,
        ts_ms,
        media_url,
    })
}

pub fn parse_dm_thread(v: &Value, self_id: u64) -> Option<DmThread> {
    let thread_id = non_empty_str(v, &["threadId", "id"])?;
    let members = v
        .get("participants")
        .or_else(|| v.get("users"))
        .or_else(|| v.get("members"))
        .and_then(|x| x.as_array());
    let peer = members
        .and_then(|arr| {
            arr.iter()
                .find(|u| {
                    let uid = u
                        .get("id")
                        .or_else(|| u.get("userId"))
                        .or_else(|| u.get("user_id"))
                        .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())));
                    uid != Some(self_id)
                })
                .or_else(|| arr.first())
        })
        .or_else(|| v.get("opposingUser").filter(|x| x.is_object()));
    let parse_uid = |val: &Value| -> Option<u64> {
        val.as_u64()
            .or_else(|| val.as_str().and_then(|s| s.parse().ok()))
    };
    let peer_id = peer
        .and_then(|u| {
            u.get("id")
                .or_else(|| u.get("userId"))
                .or_else(|| u.get("user_id"))
                .and_then(parse_uid)
        })
        .or_else(|| v.get("opposingUser").and_then(parse_uid))
        .or_else(|| {
            v.get("participantIds")
                .and_then(|x| x.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .filter_map(parse_uid)
                        .find(|&uid| uid != self_id)
                })
        });
    let peer_name = peer
        .and_then(|u| non_empty_str(u, &["displayName", "name", "handle"]))
        .or_else(|| non_empty_str(v, &["name", "title"]))
        .unwrap_or_else(|| {
            peer_id
                .map(|id| format!("User {id}"))
                .unwrap_or_else(|| {
                    let tail: String = thread_id
                        .chars()
                        .rev()
                        .take(6)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    format!("Чат {tail}")
                })
        });
    let peer_avatar = peer.and_then(pick_avatar);
    let last_msg = v
        .get("latestMessagePreview")
        .or_else(|| v.get("lastMessage"))
        .or_else(|| v.get("latestMessage"));
    let last_text = last_msg
        .and_then(|lm| {
            let b = lm.get("messageBody").unwrap_or(lm);
            non_empty_str(b, &["chat", "text", "preview", "body"])
        })
        .unwrap_or_default();
    let last_ts_ms = parse_ts_ms(
        last_msg
            .and_then(|lm| lm.get("timestamp").or_else(|| lm.get("createdAt")))
            .or_else(|| v.get("lastActivityTimestamp"))
            .or_else(|| v.get("updatedAt")),
    );
    Some(DmThread {
        thread_id,
        peer_id,
        peer_name,
        peer_avatar,
        last_text,
        last_ts_ms,
    })
}

fn collect_youtube_results(v: &Value, out: &mut Vec<YouTubeSearchItem>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match v {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(id) = vr.get("videoId").and_then(|x| x.as_str()).filter(|s| valid_yt_id(s)) {
                    let title = vr
                        .pointer("/title/runs/0/text")
                        .or_else(|| vr.pointer("/title/simpleText"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("YouTube")
                        .to_owned();
                    let author = vr
                        .pointer("/ownerText/runs/0/text")
                        .or_else(|| vr.pointer("/shortBylineText/runs/0/text"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_owned();
                    let duration = vr
                        .pointer("/lengthText/simpleText")
                        .and_then(|x| x.as_str())
                        .unwrap_or("LIVE")
                        .to_owned();
                    let thumbnail = vr
                        .pointer("/thumbnail/thumbnails/0/url")
                        .and_then(|x| x.as_str())
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
                    if !out.iter().any(|x| x.video_id == id) {
                        out.push(YouTubeSearchItem {
                            url: format!("https://www.youtube.com/watch?v={id}"),
                            video_id: id.to_owned(),
                            title,
                            author,
                            duration,
                            thumbnail,
                        });
                    }
                    return;
                }
            }
            for val in map.values() {
                collect_youtube_results(val, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_youtube_results(val, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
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

pub fn extract_paging_cursor(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        if let Ok(parsed) = url::Url::parse(trimmed) {
            if let Some((_, c)) = parsed.query_pairs().find(|(k, _)| k == "cursor") {
                let c = c.trim();
                if !c.is_empty() {
                    return Some(c.to_owned());
                }
            }
            let p = parsed.path().trim_start_matches('/');
            if p.starts_with("meshes/") {
                return Some(match parsed.query() {
                    Some(q) if !q.is_empty() => format!("{p}?{q}"),
                    _ => p.to_owned(),
                });
            }
        }
        return None;
    }
    let no_slash = trimmed.trim_start_matches('/');
    if no_slash.starts_with("meshes/") {
        if let Ok(parsed) = url::Url::parse(&format!("https://rave.local/{no_slash}")) {
            if let Some((_, c)) = parsed.query_pairs().find(|(k, _)| k == "cursor") {
                let c = c.trim();
                if !c.is_empty() {
                    return Some(c.to_owned());
                }
            }
        }
        return Some(no_slash.to_owned());
    }
    Some(trimmed.to_owned())
}

pub fn list_meshes_page_path(
    device_id: &str,
    kind: MeshListKind,
    limit: usize,
    cursor: Option<&str>,
) -> String {
    if let Some(raw) = cursor.map(str::trim).filter(|s| !s.is_empty()) {
        let no_slash = raw.trim_start_matches('/');
        if no_slash.starts_with("meshes/") {
            return no_slash.to_owned();
        }
        if raw.starts_with("http://") || raw.starts_with("https://") {
            if let Ok(parsed) = url::Url::parse(raw) {
                let p = parsed.path().trim_start_matches('/');
                if p.starts_with("meshes/") {
                    return match parsed.query() {
                        Some(q) if !q.is_empty() => format!("{p}?{q}"),
                        _ => p.to_owned(),
                    };
                }
            }
        }
    }
    let dev = url::form_urlencoded::byte_serialize(device_id.as_bytes()).collect::<String>();
    let mut path = format!(
        "meshes/self?deviceId={dev}&public={}&friends={}&local={}&invited={}&limit={}&lang=en",
        kind == MeshListKind::Public,
        kind == MeshListKind::Friends,
        kind == MeshListKind::Local,
        kind == MeshListKind::Invited,
        limit.clamp(1, 50)
    );
    if let Some(c) = cursor.map(str::trim).filter(|s| !s.is_empty()) {
        let enc: String = url::form_urlencoded::byte_serialize(c.as_bytes()).collect();
        path.push_str("&cursor=");
        path.push_str(&enc);
    }
    path
}

pub fn is_rave_resource_url(raw: &str) -> bool {
    let low = raw.trim().to_ascii_lowercase();
    (low.contains("wemesh.ca/videos/") || low.contains("a-l-p-a.com/videos/"))
        && !low.contains("video_ext.php")
}

pub fn extract_rave_resource_path(raw: &str) -> Option<String> {
    let u = url::Url::parse(raw.trim()).ok()?;
    let h = u.host_str()?.to_ascii_lowercase();
    if !(h.ends_with("wemesh.ca") || h.ends_with("a-l-p-a.com")) {
        return None;
    }
    let p = u.path().trim_start_matches('/');
    if p.starts_with("videos/") && p.len() > 8 {
        Some(p.to_owned())
    } else {
        None
    }
}

fn pick_playable_from_resource_json(json: &Value) -> Option<String> {
    let data = json.get("data").unwrap_or(json);
    for ptr in [
        "/context/url",
        "/url",
        "/videoUrl",
        "/canonicalUrl",
        "/sourceUrl",
    ] {
        if let Some(s) = data.pointer(ptr).and_then(|x| x.as_str()).map(str::trim) {
            if (s.starts_with("https://") || s.starts_with("http://")) && !is_rave_resource_url(s) {
                if s.contains("vkvideo.")
                    || s.contains("vk.com")
                    || s.contains("vk.ru")
                    || s.contains("youtube.com")
                    || s.contains("youtu.be")
                    || s.contains("rutube.ru")
                    || s.contains("vimeo.com")
                    || s.contains("twitch.tv")
                    || s.contains("soundcloud.com")
                    || s.contains(".mp4")
                    || s.contains(".webm")
                {
                    return Some(s.to_owned());
                }
            }
        }
    }
    if let Some(links) = data.get("links").and_then(|x| x.as_array()) {
        let mut best: Option<(u64, String)> = None;
        for item in links {
            let Some(u) = item.get("url").and_then(|x| x.as_str()).map(str::trim) else {
                continue;
            };
            if !u.starts_with("https://") {
                continue;
            }
            let mime = item
                .get("mime")
                .or_else(|| item.get("type"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let low = u.to_ascii_lowercase();
            if mime.contains("mp4")
                || mime.contains("webm")
                || low.contains(".mp4")
                || low.contains(".webm")
            {
                let res = item
                    .get("resolution")
                    .or_else(|| item.get("height"))
                    .and_then(|x| {
                        x.as_u64()
                            .or_else(|| x.as_str().and_then(|s| s.trim_end_matches('p').parse().ok()))
                    })
                    .unwrap_or(0);
                if best.as_ref().map(|(r, _)| res > *r).unwrap_or(true) {
                    best = Some((res, u.to_owned()));
                }
            }
        }
        if let Some((_, url)) = best {
            return Some(url);
        }
    }
    None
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
        let normalized = cursor.and_then(extract_paging_cursor);
        let path = list_meshes_page_path(
            &session.device_id,
            kind,
            limit,
            normalized.as_deref(),
        );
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
            .and_then(extract_paging_cursor)
            .filter(|n| normalized.as_deref() != Some(n.as_str()));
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
        let (resource_url, canonical_url, title, thumb_hq) =
            self.create_youtube_resource_url(session, raw_url)?;
        self.create_mesh_from_resource_url(
            session,
            &resource_url,
            Some(title),
            Some(canonical_url),
            Some(thumb_hq),
            Some("youtube".into()),
        )
    }

    pub fn resolve_rave_resource_playback_url(
        &self,
        session: &RaveSession,
        resource_url: &str,
    ) -> Option<String> {
        let path = extract_rave_resource_path(resource_url)?;
        let resp = self
            .auth
            .gatekeeper_request("GET", &path, Some(session.bearer_token()), None, 10_000)
            .ok()?;
        let json: Value = serde_json::from_slice(&resp.body).ok()?;
        pick_playable_from_resource_json(&json)
    }

    pub fn create_mesh_from_resource_url(
        &self,
        session: &RaveSession,
        resource_url: &str,
        fallback_title: Option<String>,
        fallback_url: Option<String>,
        fallback_thumb: Option<String>,
        fallback_provider: Option<String>,
    ) -> Result<MeshSummary, String> {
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
        let mut summary = parse_mesh_summary(data)
            .or_else(|| {
                data.get("id")
                    .and_then(|x| x.as_str())
                    .and_then(|id| self.get_mesh(session, id).ok())
            })
            .ok_or_else(|| "Сервер Rave не вернул данные новой комнаты.".to_string())?;
        if summary.video_title.is_none() {
            summary.video_title = fallback_title;
        }
        if summary.video_url.is_none()
            || summary
                .video_url
                .as_deref()
                .map(is_rave_resource_url)
                .unwrap_or(false)
        {
            if let Some(fb) = fallback_url {
                summary.video_url = Some(fb);
            }
        }
        if summary.video_thumbnail.is_none() {
            summary.video_thumbnail = fallback_thumb;
        }
        if summary.video_provider.is_none() {
            summary.video_provider = fallback_provider;
        }
        Ok(summary)
    }

    pub fn create_provider_mesh(
        &self,
        session: &RaveSession,
        provider: &str,
        raw_url: &str,
    ) -> Result<MeshSummary, String> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err("Вставьте ссылку на видео или откройте поиск.".into());
        }
        let normalized_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_owned()
        } else {
            format!("https://{trimmed}")
        };
        if parse_youtube_video_id(&normalized_url).is_some() {
            return self.create_youtube_mesh(session, &normalized_url);
        }
        let parsed = url::Url::parse(&normalized_url)
            .map_err(|_| "Некорректная ссылка. Вставьте полный URL (https://…).".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err("Поддерживаются только http:// и https:// ссылки.".into());
        }
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        let prov = provider.trim().to_ascii_lowercase();

        // Try direct dedicated endpoints for Vimeo and Google Drive first.
        let mut dedicated: Option<(String, Option<String>, Option<String>)> = None;
        if (prov == "vimeo" || host.ends_with("vimeo.com")) && !parsed.path().trim_matches('/').is_empty() {
            let vid = parsed
                .path_segments()
                .and_then(|s| s.rev().find(|seg| seg.chars().all(|c| c.is_ascii_digit()) && !seg.is_empty()));
            if let Some(vid) = vid {
                let body = serde_json::json!({ "url": normalized_url, "providerId": vid });
                if let Ok(resp) = self.auth.gatekeeper_request("POST", "videos/vimeo", Some(session.bearer_token()), Some(&body), 12_000) {
                    if let Ok(j) = serde_json::from_slice::<Value>(&resp.body) {
                        if let Some(rid) = extract_resource_id(&j) {
                            let t = j.pointer("/data/title").or_else(|| j.get("title")).and_then(|x| x.as_str()).map(ToOwned::to_owned);
                            let th = j.pointer("/data/thumbnail").or_else(|| j.get("thumbnail")).and_then(|x| x.as_str()).map(ToOwned::to_owned);
                            dedicated = Some((format!("https://api.red.wemesh.ca/videos/vimeo/{rid}"), t, th));
                        }
                    }
                }
            }
        } else if prov == "drive" || prov == "gdrive" || host == "drive.google.com" {
            let body = serde_json::json!({ "url": normalized_url });
            if let Ok(resp) = self.auth.gatekeeper_request("POST", "videos/gdrive", Some(session.bearer_token()), Some(&body), 12_000) {
                if let Ok(j) = serde_json::from_slice::<Value>(&resp.body) {
                    if let Some(rid) = extract_resource_id(&j) {
                        let t = j.pointer("/data/title").or_else(|| j.get("title")).and_then(|x| x.as_str()).map(ToOwned::to_owned);
                        let th = j.pointer("/data/thumbnail").or_else(|| j.get("thumbnail")).and_then(|x| x.as_str()).map(ToOwned::to_owned);
                        dedicated = Some((format!("https://api.red.wemesh.ca/videos/gdrive/{rid}"), t, th));
                    }
                }
            }
        }

        let (resource_url, title, thumb, resolved_prov) = if let Some((ru, t, th)) = dedicated {
            (ru, t, th, if prov.is_empty() { host.clone() } else { prov.clone() })
        } else {
            // Standard Rave Desktop web scrape flow (used for WEB, VK Видео, Rutube, Twitch, SoundCloud, X, etc.).
            let scrape_body = serde_json::json!({
                "url": normalized_url,
                "country": "US",
            });
            let scrape_resp = self
                .auth
                .gatekeeper_request(
                    "POST",
                    "videos/web/scrape",
                    Some(session.bearer_token()),
                    Some(&scrape_body),
                    25_000,
                )
                .map_err(|e| match e {
                    ApiError::Http(403 | 422 | 451, _) => {
                        "Rave не смог открыть эту страницу напрямую. Откройте страницу конкретного видео и попробуйте снова.".to_string()
                    }
                    _ => e.into_message(),
                })?;
            let scrape_json: Value = serde_json::from_slice(&scrape_resp.body)
                .map_err(|e| format!("videos/web/scrape JSON error: {e}"))?;
            if scrape_json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                let msg = scrape_json
                    .get("message")
                    .or_else(|| scrape_json.get("error"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("На этой странице не найдено видео для комнаты Rave.");
                return Err(msg.to_owned());
            }
            let scrape_data = scrape_json.get("data").unwrap_or(&scrape_json);
            let scrape_id = scrape_data
                .get("id")
                .and_then(|x| {
                    x.as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| x.as_u64().map(|n| n.to_string()))
                })
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "На этой странице не найдено видео, подходящее для комнаты Rave.".to_string())?;
            let s_title = scrape_data
                .pointer("/context/title")
                .or_else(|| scrape_data.get("title"))
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| Some(host.clone()));
            let s_thumb = scrape_data
                .pointer("/context/thumbnail")
                .or_else(|| scrape_data.get("thumbnail"))
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let res_body = serde_json::json!({ "webScrapeId": scrape_id });
            let res_resp = self
                .auth
                .gatekeeper_request(
                    "POST",
                    "videos/web",
                    Some(session.bearer_token()),
                    Some(&res_body),
                    25_000,
                )
                .map_err(ApiError::into_message)?;
            let res_json: Value = serde_json::from_slice(&res_resp.body)
                .map_err(|e| format!("videos/web JSON error: {e}"))?;
            if res_json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                let msg = res_json
                    .get("message")
                    .or_else(|| res_json.get("error"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("Сервер Rave отклонил создание веб-ресурса.");
                return Err(msg.to_owned());
            }
            let resource_id = extract_resource_id(&res_json)
                .ok_or_else(|| "Сервер Rave не вернул ID веб-ресурса.".to_string())?;
            let detected = if prov.is_empty() || prov == "web" {
                detect_provider_from_host(&host).to_owned()
            } else {
                prov.clone()
            };
            (
                format!("https://api.red.wemesh.ca/videos/web/{resource_id}"),
                s_title,
                s_thumb,
                detected,
            )
        };

        self.create_mesh_from_resource_url(
            session,
            &resource_url,
            title,
            Some(normalized_url),
            thumb,
            Some(resolved_prov),
        )
    }

    // ---- #4: Profile edit & unfriend ----

    pub fn update_display_profile(
        &self,
        session: &RaveSession,
        display_name: Option<&str>,
        handle: Option<&str>,
    ) -> Result<(), String> {
        let mut obj = serde_json::Map::new();
        if let Some(n) = display_name.map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert("displayName".into(), Value::String(n.to_owned()));
        }
        if let Some(h) = handle
            .map(|s| s.trim().trim_start_matches('@'))
            .filter(|s| !s.is_empty())
        {
            obj.insert("handle".into(), Value::String(h.to_owned()));
        }
        if obj.is_empty() {
            return Err("Укажите новое имя или хэндл.".into());
        }
        let body = Value::Object(obj);
        let resp = self
            .auth
            .gatekeeper_request(
                "PUT",
                "users/self/display",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map_err(ApiError::into_message)?;
        if let Ok(json) = serde_json::from_slice::<Value>(&resp.body) {
            if json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                let msg = json
                    .get("message")
                    .or_else(|| json.get("error"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("Сервер отклонил обновление профиля.");
                return Err(msg.into());
            }
        }
        Ok(())
    }

    pub fn unfriend_user(&self, session: &RaveSession, target_user_id: u64) -> Result<(), String> {
        let path = format!("friendships/unfriend?id={target_user_id}");
        self.auth
            .gatekeeper_request("DELETE", &path, Some(session.bearer_token()), None, 10_000)
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn set_hide_mature(
        &self,
        session: &RaveSession,
        hide_mature: bool,
    ) -> Result<(), String> {
        let body = serde_json::json!({ "hideMature": hide_mature });
        let resp = self
            .auth
            .gatekeeper_request(
                "POST",
                "users/self/maturity",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map_err(ApiError::into_message)?;
        if let Ok(json) = serde_json::from_slice::<Value>(&resp.body) {
            if json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                let msg = non_empty_str(&json, &["message", "error"])
                    .or_else(|| json.pointer("/error/message").and_then(|x| x.as_str()).map(ToOwned::to_owned))
                    .unwrap_or_else(|| "Сервер Rave отклонил изменение настройки 18+.".into());
                return Err(msg);
            }
        }
        Ok(())
    }

    pub fn set_hide_location(
        &self,
        session: &RaveSession,
        hide_location: bool,
    ) -> Result<(), String> {
        let body = serde_json::json!({ "hideLocation": hide_location });
        self.auth
            .gatekeeper_request(
                "POST",
                "users/self/location",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn get_age_verification_status(
        &self,
        session: &RaveSession,
    ) -> Result<(bool, String), String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "users/self/ageVerification",
                Some(session.bearer_token()),
                None,
                10_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("ageVerification JSON error: {e}"))?;
        let data = json.get("data").unwrap_or(&json);
        let verified = data
            .get("isAgeVerified")
            .and_then(|x| x.as_bool())
            .unwrap_or(false);
        let status = non_empty_str(data, &["status"]).unwrap_or_default();
        Ok((verified, status))
    }

    pub fn list_history(&self, session: &RaveSession) -> Result<Vec<HistoryItem>, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "users/self/history?cursor=&filter=",
                Some(session.bearer_token()),
                None,
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("users/self/history JSON error: {e}"))?;
        let items = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_history_item).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub fn delete_history_item(
        &self,
        session: &RaveSession,
        history_id: &str,
    ) -> Result<(), String> {
        let hid = validate_path_segment(history_id, "Некорректный ID записи истории.")?;
        self.auth
            .gatekeeper_request(
                "DELETE",
                &format!("users/self/history/{hid}"),
                Some(session.bearer_token()),
                None,
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    // ---- #3: Blocklist ----

    pub fn list_blocked(&self, session: &RaveSession) -> Result<Vec<FriendSummary>, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "users/self/blocks?limit=50&cursor=",
                Some(session.bearer_token()),
                None,
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("users/self/blocks JSON error: {e}"))?;
        let items = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| arr.iter().filter_map(parse_friend_user).collect())
            .unwrap_or_default();
        Ok(items)
    }

    pub fn block_user(&self, session: &RaveSession, target_user_id: u64) -> Result<(), String> {
        let body = serde_json::json!({ "id": target_user_id });
        self.auth
            .gatekeeper_request(
                "POST",
                "users/self/blocks",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn unblock_user(&self, session: &RaveSession, target_user_id: u64) -> Result<(), String> {
        self.auth
            .gatekeeper_request(
                "DELETE",
                &format!("users/self/blocks/{target_user_id}"),
                Some(session.bearer_token()),
                None,
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn get_profile(
        &self,
        session: &RaveSession,
        target_user_id: u64,
    ) -> Result<Value, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                &format!("profiles/{target_user_id}?clientVersion=1"),
                Some(session.bearer_token()),
                None,
                10_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("profiles JSON error: {e}"))?;
        Ok(json.get("data").cloned().unwrap_or(json))
    }

    pub fn upload_avatar(
        &self,
        session: &RaveSession,
        mime: &str,
        bytes: &[u8],
        aspect_ratio: &str,
    ) -> Result<String, String> {
        if bytes.is_empty() || bytes.len() > 5 * 1024 * 1024 {
            return Err("Размер изображения должен быть до 5 МБ.".into());
        }
        let clean_mime = match mime.trim().to_ascii_lowercase().as_str() {
            "image/jpeg" | "image/jpg" => "image/jpeg",
            "image/png" => "image/png",
            "image/webp" => "image/webp",
            _ => return Err("Поддерживаются только JPG, PNG и WebP.".into()),
        };
        let req_body = serde_json::json!({ "mime": clean_mime });
        let up_resp = self
            .auth
            .gatekeeper_request(
                "POST",
                "users/self/avatar/upload",
                Some(session.bearer_token()),
                Some(&req_body),
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let up_json: Value = serde_json::from_slice(&up_resp.body)
            .map_err(|e| format!("avatar/upload JSON error: {e}"))?;
        let upload_url = up_json
            .pointer("/data/uploadUrl")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| s.starts_with("https://"))
            .ok_or_else(|| "Сервер не вернул uploadUrl для аватара.".to_string())?
            .to_owned();

        let put_status = self
            .auth
            .http_put_bytes(&upload_url, clean_mime, bytes, 20_000)?;
        if !(200..300).contains(&put_status) {
            return Err(format!("Ошибка загрузки изображения (HTTP {put_status})."));
        }

        use sha2::{Digest, Sha256};
        let hash_hex = hex::encode(Sha256::digest(bytes));
        let clean_url = upload_url.split('?').next().unwrap_or(&upload_url).to_owned();
        let disp_body = serde_json::json!({
            "displayAvatar": clean_url,
            "aspectRatio": aspect_ratio,
            "contentHash": hash_hex,
        });
        let disp_resp = self
            .auth
            .gatekeeper_request(
                "PUT",
                "users/self/display",
                Some(session.bearer_token()),
                Some(&disp_body),
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let final_url = serde_json::from_slice::<Value>(&disp_resp.body)
            .ok()
            .and_then(|j| {
                j.pointer("/data/avatar")
                    .and_then(|x| x.as_str())
                    .map(ToOwned::to_owned)
            })
            .unwrap_or(clean_url);
        Ok(final_url)
    }

    // ---- #2: Like/Skip, Queue & Switch Video ----

    pub fn send_like_skip(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        video_url: &str,
        like: bool,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let body = serde_json::json!({
            "url": video_url,
            "opinion": if like { "LIKE" } else { "SKIP" },
            "videoInstanceId": "",
        });
        self.auth
            .gatekeeper_request(
                "PUT",
                &format!("meshes/{clean}/likeskip"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn create_youtube_resource_url(
        &self,
        session: &RaveSession,
        raw_url: &str,
    ) -> Result<(String, String, String, String), String> {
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
        Ok((
            format!("https://api.red.wemesh.ca/videos/youtube/{resource_id}"),
            canonical_url,
            title,
            thumb_hq,
        ))
    }

    pub fn switch_mesh_youtube(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        raw_url: &str,
    ) -> Result<(String, String, String), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let (resource_url, canonical_url, title, thumb) =
            self.create_youtube_resource_url(session, raw_url)?;
        let body = serde_json::json!({ "url": resource_url });
        self.auth
            .gatekeeper_request(
                "PUT",
                &format!("meshes/{clean}/resource"),
                Some(session.bearer_token()),
                Some(&body),
                12_000,
            )
            .map_err(ApiError::into_message)?;
        Ok((canonical_url, title, thumb))
    }

    pub fn append_youtube_to_queue(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        raw_url: &str,
    ) -> Result<String, String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let (resource_url, _canonical, title, thumb) =
            self.create_youtube_resource_url(session, raw_url)?;
        let body = serde_json::json!({
            "meshId": clean,
            "items": [{
                "url": resource_url,
                "title": title,
                "thumbnail": thumb,
                "duration": "PT0M0S"
            }],
            "position": 0
        });
        self.auth
            .gatekeeper_request(
                "POST",
                "users/self/queues/append",
                Some(session.bearer_token()),
                Some(&body),
                12_000,
            )
            .map(|_| title)
            .map_err(ApiError::into_message)
    }

    // ---- #1: Leader room controls ----

    pub fn transfer_leadership(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        new_leader_id: u64,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let body = serde_json::json!({ "newLeaderId": new_leader_id });
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/transferleadership"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn set_user_muted(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        target_user_id: u64,
        mute: bool,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let action = if mute { "mute" } else { "unmute" };
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/{action}/{target_user_id}"),
                Some(session.bearer_token()),
                Some(&serde_json::json!({})),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn cast_vote(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        url: &str,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let clean_url = url.trim();
        if clean_url.is_empty() {
            return Err("Пустая ссылка для голосования.".into());
        }
        let body = serde_json::json!({
            "deviceId": session.device_id,
            "url": clean_url,
        });
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/votes"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn clear_vote(&self, session: &RaveSession, mesh_id: &str) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let body = serde_json::json!({ "deviceId": session.device_id });
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/votes/clear"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn report_abuse(
        &self,
        session: &RaveSession,
        target_user_id: u64,
        reason: &str,
    ) -> Result<(), String> {
        let body = serde_json::json!({
            "reportedUserId": target_user_id,
            "reason": reason.trim(),
        });
        self.auth
            .gatekeeper_request(
                "POST",
                "reportabuse",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn kick_from_mesh(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        user_id: u64,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let body = serde_json::json!({
            "ids": [user_id],
            "deviceId": session.device_id,
        });
        self.auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/kick"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn update_mesh_settings(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        is_public: bool,
        is_friend: bool,
        is_local: bool,
        play_mode: &str,
        voip_mode: &str,
    ) -> Result<(), String> {
        let clean =
            parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный UUID комнаты Rave.".to_string())?;
        let body = serde_json::json!({
            "lat": 0.0,
            "lng": 0.0,
            "radius": 0,
            "isLocal": is_local,
            "isPublic": is_public,
            "isFriend": is_friend,
            "playMode": play_mode,
            "voipMode": voip_mode,
        });
        self.auth
            .gatekeeper_request(
                "PUT",
                &format!("meshes/{clean}"),
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    // ---- #3: Direct Messages (Wallace) ----

    fn get_user_profiles_batch(
        &self,
        session: &RaveSession,
        ids: &[u64],
    ) -> std::collections::HashMap<u64, (String, Option<String>)> {
        use std::sync::{Mutex, OnceLock};
        type CacheMap = std::collections::HashMap<u64, (String, Option<String>, i64)>;
        static PROFILE_CACHE: OnceLock<Mutex<CacheMap>> = OnceLock::new();
        const CACHE_TTL_MS: i64 = 30 * 60 * 1000;

        let now = now_ms();
        let mut out = std::collections::HashMap::new();
        let mut to_fetch = Vec::new();
        {
            let cache = PROFILE_CACHE
                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for &uid in ids {
                if let Some((name, av, ts)) = cache.get(&uid) {
                    if now.saturating_sub(*ts) < CACHE_TTL_MS {
                        out.insert(uid, (name.clone(), av.clone()));
                        continue;
                    }
                }
                to_fetch.push(uid);
            }
        }
        if to_fetch.is_empty() {
            return out;
        }
        let body = serde_json::json!({
            "ids": to_fetch,
            "deviceId": session.device_id,
        });
        let Ok(resp) = self.auth.gatekeeper_request(
            "POST",
            "users/list",
            Some(session.bearer_token()),
            Some(&body),
            10_000,
        ) else {
            return out;
        };
        let Ok(json) = serde_json::from_slice::<Value>(&resp.body) else {
            return out;
        };
        let arr = json
            .get("data")
            .and_then(|d| {
                d.as_array()
                    .or_else(|| d.get("users").and_then(|u| u.as_array()))
                    .or_else(|| d.get("profiles").and_then(|u| u.as_array()))
            })
            .or_else(|| json.as_array());
        if let Some(items) = arr {
            let mut cache = PROFILE_CACHE
                .get_or_init(|| Mutex::new(std::collections::HashMap::new()))
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for item in items {
                let u = item.get("user").or_else(|| item.get("profile")).unwrap_or(item);
                let uid = u
                    .get("id")
                    .or_else(|| u.get("userId"))
                    .or_else(|| u.get("user_id"))
                    .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())));
                if let Some(uid) = uid {
                    if let Some(name) = non_empty_str(u, &["displayName", "display_name", "name", "handle", "firstName"]) {
                        let av = pick_avatar(u);
                        cache.insert(uid, (name.clone(), av.clone(), now));
                        out.insert(uid, (name, av));
                    }
                }
            }
        }
        out
    }

    fn wallace_request_authed(
        &self,
        session: &RaveSession,
        method: &str,
        path: &str,
        body: Option<&Value>,
        timeout_ms: i32,
    ) -> Result<crate::rave_auth::HttpResponse, String> {
        let jwt = self.auth.fetch_dm_jwt(session).map_err(ApiError::into_message)?;
        match self.auth.wallace_request(method, path, &jwt, body, timeout_ms) {
            Ok(resp) => Ok(resp),
            Err(ApiError::Http(401, _)) => {
                self.auth.clear_dm_jwt_cache();
                let fresh_jwt = self.auth.fetch_dm_jwt(session).map_err(ApiError::into_message)?;
                self.auth
                    .wallace_request(method, path, &fresh_jwt, body, timeout_ms)
                    .map_err(ApiError::into_message)
            }
            Err(e) => Err(e.into_message()),
        }
    }

    pub fn list_dm_threads(&self, session: &RaveSession) -> Result<Vec<DmThread>, String> {
        let resp = self.wallace_request_authed(session, "GET", "dms/", None, 12_000)?;
        let json: Value =
            serde_json::from_slice(&resp.body).map_err(|e| format!("dms/ JSON error: {e}"))?;
        let self_id = session.user_id.unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        let mut threads: Vec<DmThread> = json
            .get("data")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| parse_dm_thread(t, self_id))
                    .filter(|t| seen.insert(t.thread_id.clone()))
                    .collect()
            })
            .unwrap_or_default();
        threads.sort_by(|a, b| b.last_ts_ms.cmp(&a.last_ts_ms));

        // Batch-enrich opposingUser-only threads via POST users/list (1 round-trip instead of N).
        let missing_ids: Vec<u64> = {
            let mut set = std::collections::HashSet::new();
            for t in &threads {
                if t.peer_name.starts_with("User ") || t.peer_avatar.is_none() {
                    if let Some(pid) = t.peer_id {
                        set.insert(pid);
                    }
                }
            }
            set.into_iter().take(50).collect()
        };
        if !missing_ids.is_empty() {
            let profiles = self.get_user_profiles_batch(session, &missing_ids);
            for t in threads.iter_mut() {
                if let Some(pid) = t.peer_id {
                    if let Some((name, av)) = profiles.get(&pid) {
                        if t.peer_name.starts_with("User ") {
                            t.peer_name = name.clone();
                        }
                        if t.peer_avatar.is_none() {
                            t.peer_avatar = av.clone();
                        }
                    }
                }
            }
        }
        Ok(threads)
    }

    pub fn open_dm_thread(
        &self,
        session: &RaveSession,
        target_user_id: u64,
    ) -> Result<DmThread, String> {
        let body = serde_json::json!({ "targetUserId": target_user_id });
        let resp = self.wallace_request_authed(session, "POST", "dms/thread", Some(&body), 12_000)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("POST dms/thread JSON error: {e}"))?;
        let data = json.get("data").unwrap_or(&json);
        parse_dm_thread(data, session.user_id.unwrap_or(0))
            .ok_or_else(|| "Сервер DM не вернул идентификатор диалога.".into())
    }

    pub fn get_dm_messages(
        &self,
        session: &RaveSession,
        thread_id: &str,
    ) -> Result<Vec<DmMessage>, String> {
        let tid = validate_path_segment(thread_id, "Некорректный ID диалога.")?;
        let resp = self.wallace_request_authed(session, "GET", &format!("dms/thread/{tid}"), None, 12_000)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("dms/thread JSON error: {e}"))?;
        let arr = json
            .get("data")
            .and_then(|d| d.as_array().or_else(|| d.get("messages").and_then(|m| m.as_array())))
            .or_else(|| json.get("messages").and_then(|m| m.as_array()));
        let mut msgs: Vec<DmMessage> = arr
            .map(|a| a.iter().filter_map(parse_dm_message).collect())
            .unwrap_or_default();
        msgs.sort_by_key(|m| m.ts_ms);
        Ok(msgs)
    }

    fn normalize_image_mime(mime: &str, bytes: &[u8]) -> Result<&'static str, String> {
        if bytes.is_empty() || bytes.len() > 5 * 1024 * 1024 {
            return Err("Размер изображения должен быть до 5 МБ.".into());
        }
        match mime.trim().to_ascii_lowercase().as_str() {
            "image/jpeg" | "image/jpg" => Ok("image/jpeg"),
            "image/png" => Ok("image/png"),
            "image/webp" => Ok("image/webp"),
            _ => Err("Поддерживаются только JPG, PNG и WebP.".into()),
        }
    }

    fn extract_signed_upload_url(json: &Value) -> Option<String> {
        let candidates = [
            json.pointer("/data/0/uploadUrl"),
            json.pointer("/data/media/0/uploadUrl"),
            json.pointer("/data/uploadUrl"),
            json.pointer("/media/0/uploadUrl"),
            json.get("uploadUrl"),
        ];
        for c in candidates {
            if let Some(s) = c.and_then(|x| x.as_str()).map(str::trim) {
                if s.starts_with("https://") {
                    return Some(s.to_owned());
                }
            }
        }
        None
    }

    fn upload_signed_image(
        &self,
        upload_url: &str,
        clean_mime: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let put_status = self
            .auth
            .http_put_bytes(upload_url, clean_mime, bytes, 25_000)?;
        if !(200..300).contains(&put_status) {
            return Err(format!("Ошибка загрузки изображения (HTTP {put_status})."));
        }
        Ok(upload_url.split('?').next().unwrap_or(upload_url).to_owned())
    }

    pub fn upload_chat_image(
        &self,
        session: &RaveSession,
        mesh_id: &str,
        mime: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let clean = parse_mesh_id(mesh_id).ok_or_else(|| "Некорректный ID комнаты.".to_string())?;
        let clean_mime = Self::normalize_image_mime(mime, bytes)?;
        let req_body = serde_json::json!({
            "media": [{ "index": 0, "mime": clean_mime, "isExplicit": false }]
        });
        let resp = self
            .auth
            .gatekeeper_request(
                "POST",
                &format!("meshes/{clean}/images/upload"),
                Some(session.bearer_token()),
                Some(&req_body),
                15_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("images/upload JSON error: {e}"))?;
        let upload_url = Self::extract_signed_upload_url(&json)
            .ok_or_else(|| "Сервер не вернул uploadUrl для фото.".to_string())?;
        self.upload_signed_image(&upload_url, clean_mime, bytes)
    }

    pub fn upload_dm_image(
        &self,
        session: &RaveSession,
        mime: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let clean_mime = Self::normalize_image_mime(mime, bytes)?;
        let req_body = serde_json::json!({
            "media": [{ "index": 0, "mime": clean_mime, "isExplicit": false }]
        });
        let resp = self.wallace_request_authed(
            session,
            "POST",
            "dms/thread/upload",
            Some(&req_body),
            15_000,
        )?;
        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("dms/thread/upload JSON error: {e}"))?;
        let upload_url = Self::extract_signed_upload_url(&json)
            .ok_or_else(|| "Сервер не вернул uploadUrl для фото в ЛС.".to_string())?;
        self.upload_signed_image(&upload_url, clean_mime, bytes)
    }

    pub fn send_dm_message(
        &self,
        session: &RaveSession,
        thread_id: &str,
        text: &str,
    ) -> Result<DmMessage, String> {
        self.send_dm_message_with_media(session, thread_id, text, None)
    }

    pub fn send_dm_message_with_media(
        &self,
        session: &RaveSession,
        thread_id: &str,
        text: &str,
        media_url: Option<&str>,
    ) -> Result<DmMessage, String> {
        let tid = validate_path_segment(thread_id, "Некорректный ID диалога.")?;
        let clean_text = text.trim();
        let clean_media = media_url.map(str::trim).filter(|s| s.starts_with("https://"));
        if clean_text.is_empty() && clean_media.is_none() {
            return Err("Пустое сообщение.".into());
        }
        let correlate = format!("rave-rust-{}", now_ms());
        let mut msg_body = serde_json::json!({ "chat": clean_text });
        if let Some(mu) = clean_media {
            msg_body["media"] = serde_json::json!([mu]);
        }
        let body = serde_json::json!({
            "messageType": "MESSAGE",
            "messageBody": msg_body,
            "correlateId": correlate,
        });
        let resp = self.wallace_request_authed(session, "POST", &format!("dms/thread/{tid}"), Some(&body), 12_000)?;
        if let Ok(json) = serde_json::from_slice::<Value>(&resp.body) {
            if json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                let msg = json
                    .get("message")
                    .or_else(|| json.get("error"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("Не удалось отправить сообщение.");
                return Err(msg.into());
            }
            let data = json.get("data").unwrap_or(&json);
            if let Some(m) = parse_dm_message(data) {
                return Ok(m);
            }
        }
        Ok(DmMessage {
            id: correlate,
            from: session.user_id.unwrap_or(0),
            text: clean_text.to_owned(),
            ts_ms: now_ms(),
            media_url: clean_media.map(ToOwned::to_owned),
        })
    }

    pub fn delete_dm_message(
        &self,
        session: &RaveSession,
        thread_id: &str,
        message_id: &str,
    ) -> Result<(), String> {
        let tid = validate_path_segment(thread_id, "Некорректный ID диалога.")?;
        let mid = validate_path_segment(message_id, "Некорректный ID сообщения.")?;
        self.wallace_request_authed(
            session,
            "DELETE",
            &format!("dms/thread/{tid}?message_id={mid}"),
            None,
            10_000,
        )?;
        Ok(())
    }

    pub fn send_dm_read_receipt(
        &self,
        session: &RaveSession,
        thread_id: &str,
        message_id: &str,
    ) -> Result<(), String> {
        let tid = validate_path_segment(thread_id, "Некорректный ID диалога.")?;
        let mid = validate_path_segment(message_id, "Некорректный ID сообщения.")?;
        let body = serde_json::json!({
            "messageTarget": mid,
            "messageType": "READ_RECEIPT",
        });
        self.wallace_request_authed(
            session,
            "POST",
            &format!("dms/thread/{tid}"),
            Some(&body),
            8_000,
        )?;
        Ok(())
    }

    pub fn list_likes(&self, session: &RaveSession) -> Result<Vec<HistoryItem>, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "users/self/likes",
                Some(session.bearer_token()),
                None,
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value =
            serde_json::from_slice(&resp.body).map_err(|e| format!("likes JSON error: {e}"))?;
        let arr = json
            .get("data")
            .and_then(|d| {
                d.as_array()
                    .or_else(|| d.get("items").and_then(|x| x.as_array()))
                    .or_else(|| d.get("likes").and_then(|x| x.as_array()))
            })
            .or_else(|| json.as_array());
        Ok(arr
            .map(|a| a.iter().filter_map(parse_history_item).collect())
            .unwrap_or_default())
    }

    pub fn delete_like(&self, session: &RaveSession, like_id: &str) -> Result<(), String> {
        let lid = validate_path_segment(like_id, "Некорректный ID лайка.")?;
        self.auth
            .gatekeeper_request(
                "DELETE",
                &format!("users/self/likes/{lid}"),
                Some(session.bearer_token()),
                None,
                10_000,
            )
            .map(|_| ())
            .map_err(ApiError::into_message)
    }

    pub fn list_recents(&self, session: &RaveSession) -> Result<Vec<FriendSummary>, String> {
        let resp = self
            .auth
            .gatekeeper_request(
                "GET",
                "contacts?limit=40",
                Some(session.bearer_token()),
                None,
                12_000,
            )
            .map_err(ApiError::into_message)?;
        let json: Value =
            serde_json::from_slice(&resp.body).map_err(|e| format!("contacts JSON error: {e}"))?;
        let arr = json
            .get("data")
            .and_then(|d| {
                d.as_array()
                    .or_else(|| d.get("contacts").and_then(|x| x.as_array()))
                    .or_else(|| d.get("users").and_then(|x| x.as_array()))
            })
            .or_else(|| json.as_array());
        Ok(arr
            .map(|a| a.iter().filter_map(parse_friend_user).collect())
            .unwrap_or_default())
    }

    pub fn update_profile_bio(&self, session: &RaveSession, bio: &str) -> Result<(), String> {
        let body = serde_json::json!({
            "bio": bio.trim(),
            "clientVersion": 1,
        });
        let resp = self
            .auth
            .gatekeeper_request(
                "PUT",
                "profiles",
                Some(session.bearer_token()),
                Some(&body),
                10_000,
            )
            .map_err(ApiError::into_message)?;
        if let Ok(json) = serde_json::from_slice::<Value>(&resp.body) {
            if json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                return Err("Не удалось обновить описание профиля.".into());
            }
        }
        Ok(())
    }

    pub fn update_profile_privacy(
        &self,
        session: &RaveSession,
        section: &str,
        privacy: &str,
    ) -> Result<(), String> {
        let clean_section = match section.trim() {
            "bio"
            | "gallery"
            | "statistics"
            | "friends"
            | "connections"
            | "activity"
            | "keywords"
            | "categoriesAndProviders"
            | "topChannels"
            | "achievements" => section.trim(),
            _ => return Err("Неизвестная секция профиля.".into()),
        };
        let clean_privacy = match privacy.trim().to_ascii_lowercase().as_str() {
            "public" | "friends" | "private" => privacy.trim().to_ascii_lowercase(),
            _ => return Err("Некорректный уровень приватности.".into()),
        };
        let mut body = serde_json::Map::new();
        body.insert(
            clean_section.to_owned(),
            serde_json::json!({ "privacy": clean_privacy }),
        );
        body.insert("clientVersion".to_owned(), serde_json::json!(1));
        let resp = self
            .auth
            .gatekeeper_request(
                "PUT",
                "profiles",
                Some(session.bearer_token()),
                Some(&Value::Object(body)),
                10_000,
            )
            .map_err(ApiError::into_message)?;
        if let Ok(json) = serde_json::from_slice::<Value>(&resp.body) {
            if json.get("success").and_then(|x| x.as_bool()) == Some(false) {
                return Err("Не удалось изменить приватность.".into());
            }
        }
        Ok(())
    }

    // ---- #2: YouTube search (InnerTube WEB client, no API key) ----

    pub fn search_youtube(&self, query: &str, limit: usize) -> Result<Vec<YouTubeSearchItem>, String> {
        let q = query.trim();
        if q.chars().count() < 2 {
            return Ok(vec![]);
        }
        let body = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20250101.00.00",
                    "hl": "ru"
                }
            },
            "query": q
        });
        let json = self
            .auth
            .http_post_json("https://www.youtube.com/youtubei/v1/search?prettyPrint=false", &body, 8_000)
            .ok_or_else(|| "Не удалось выполнить поиск YouTube.".to_string())?;
        let mut items = Vec::new();
        collect_youtube_results(&json, &mut items, limit.clamp(1, 15));
        Ok(items)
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
    fn parses_paging_next_url_and_raw_cursor() {
        let full = "https://api.red.wemesh.ca/meshes/self?deviceId=dev1&public=true&limit=24&cursor=abc%2B123%3D";
        assert_eq!(extract_paging_cursor(full).as_deref(), Some("abc+123="));

        let rel = "/meshes/self?public=true&limit=24&cursor=tok_99";
        assert_eq!(extract_paging_cursor(rel).as_deref(), Some("tok_99"));

        let no_cursor = "https://api.red.wemesh.ca/meshes/self?public=true&offset=24";
        assert_eq!(
            extract_paging_cursor(no_cursor).as_deref(),
            Some("meshes/self?public=true&offset=24")
        );

        assert_eq!(extract_paging_cursor("raw_cur"), Some("raw_cur".into()));
        let built = list_meshes_page_path("dev1", MeshListKind::Public, 24, Some("abc+123="));
        assert!(built.contains("cursor=abc%2B123%3D"));
        assert!(!built.contains("https%3A"));

        let passthrough = list_meshes_page_path("dev1", MeshListKind::Public, 24, Some("meshes/self?public=true&offset=24"));
        assert_eq!(passthrough, "meshes/self?public=true&offset=24");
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

    #[test]
    fn parses_dm_thread_and_message_and_yt_search() {
        let t = serde_json::json!({
            "threadId": "thr-1",
            "participants": [
                { "id": 1, "displayName": "Me" },
                { "id": 2, "displayName": "Elena", "avatar": "https://cdn.example/e.jpg" }
            ],
            "lastMessage": {
                "id": "m-9",
                "originator": 2,
                "messageBody": { "chat": "Привет!" },
                "timestamp": 1700000000
            }
        });
        let thread = parse_dm_thread(&t, 1).unwrap();
        assert_eq!(thread.thread_id, "thr-1");
        assert_eq!(thread.peer_id, Some(2));
        assert_eq!(thread.peer_name, "Elena");
        assert_eq!(thread.last_text, "Привет!");
        assert_eq!(thread.last_ts_ms, 1_700_000_000_000);

        let t2 = serde_json::json!({
            "threadId": "019ffc00-0000-7000-8000-abcdef123456",
            "opposingUser": 42,
            "latestMessagePreview": {
                "messageBody": { "chat": "Йоу!" },
                "timestamp": 1700000500
            }
        });
        let thread2 = parse_dm_thread(&t2, 1).unwrap();
        assert_eq!(thread2.peer_id, Some(42));
        assert_eq!(thread2.peer_name, "User 42");
        assert_eq!(thread2.last_text, "Йоу!");
        assert_eq!(thread2.last_ts_ms, 1_700_000_500_000);

        let m = parse_dm_message(t.get("lastMessage").unwrap()).unwrap();
        assert_eq!(m.id, "m-9");
        assert_eq!(m.from, 2);
        assert_eq!(m.text, "Привет!");

        let yt = serde_json::json!({
            "contents": [{
                "videoRenderer": {
                    "videoId": "dQw4w9WgXcQ",
                    "title": { "runs": [{ "text": "Demo Video" }] },
                    "ownerText": { "runs": [{ "text": "Demo Channel" }] },
                    "lengthText": { "simpleText": "03:33" }
                }
            }]
        });
        let mut out = Vec::new();
        collect_youtube_results(&yt, &mut out, 8);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].video_id, "dQw4w9WgXcQ");
        assert_eq!(out[0].title, "Demo Video");
        assert_eq!(out[0].duration, "03:33");
    }

    #[test]
    fn parses_history_item_with_resume_and_provider() {
        let raw = serde_json::json!({
            "id": "h-42",
            "video": {
                "url": "https://www.youtube.com/watch?v=abcDEF12345",
                "title": "Saved Clip",
                "author": "Creator",
                "videoThumbnail": "https://i.ytimg.com/vi/abcDEF12345/hqdefault.jpg",
                "duration": 612.0
            },
            "stats": { "resumePosition": 95.5 }
        });
        let item = parse_history_item(&raw).unwrap();
        assert_eq!(item.id, "h-42");
        assert_eq!(item.title, "Saved Clip");
        assert_eq!(item.provider.as_deref(), Some("youtube"));
        assert!((item.duration_s - 612.0).abs() < 1e-6);
        assert!((item.resume_s - 95.5).abs() < 1e-6);
    }

    #[test]
    fn pick_avatar_prefers_rave_display_avatar_over_oauth_avatar() {
        let with_display = serde_json::json!({
            "avatar": "https://lh3.googleusercontent.com/google.jpg",
            "displayAvatar": "https://cdn.rave.io/rave-avatar.jpg",
            "avatars": { "large": "https://cdn.rave.io/large.jpg" }
        });
        assert_eq!(
            pick_avatar(&with_display).as_deref(),
            Some("https://cdn.rave.io/rave-avatar.jpg")
        );

        let with_avatars_map = serde_json::json!({
            "avatar": "https://lh3.googleusercontent.com/google.jpg",
            "avatars": { "large": "https://cdn.rave.io/large.jpg", "small": "https://cdn.rave.io/s.jpg" }
        });
        assert_eq!(
            pick_avatar(&with_avatars_map).as_deref(),
            Some("https://cdn.rave.io/large.jpg")
        );

        let fallback_only = serde_json::json!({
            "avatar": "https://lh3.googleusercontent.com/google.jpg"
        });
        assert_eq!(
            pick_avatar(&fallback_only).as_deref(),
            Some("https://lh3.googleusercontent.com/google.jpg")
        );
    }

    #[test]
    fn detects_providers_and_extracts_resource_ids() {
        assert_eq!(detect_provider_from_host("www.youtube.com"), "youtube");
        assert_eq!(detect_provider_from_host("vkvideo.ru"), "vk");
        assert_eq!(detect_provider_from_host("rutube.ru"), "rutube");
        assert_eq!(detect_provider_from_host("www.twitch.tv"), "twitch");
        assert_eq!(detect_provider_from_host("soundcloud.com"), "soundcloud");
        assert_eq!(detect_provider_from_host("x.com"), "x");
        assert_eq!(detect_provider_from_host("drive.google.com"), "drive");
        assert_eq!(detect_provider_from_host("example.org"), "web");
        assert_eq!(
            extract_resource_id(&serde_json::json!({ "data": { "id": "abc-123" } })).as_deref(),
            Some("abc-123")
        );
        assert_eq!(
            extract_resource_id(&serde_json::json!({ "id": 42 })).as_deref(),
            Some("42")
        );
        assert_eq!(
            RaveApi::extract_signed_upload_url(&serde_json::json!({
                "data": [{ "uploadUrl": "https://storage.googleapis.com/bucket/img.png?sig=1" }]
            }))
            .as_deref(),
            Some("https://storage.googleapis.com/bucket/img.png?sig=1")
        );
        assert_eq!(
            RaveApi::extract_signed_upload_url(&serde_json::json!({
                "data": { "uploadUrl": "http://insecure.example/x" }
            })),
            None
        );
        assert!(is_rave_resource_url("https://api.red.wemesh.ca/videos/web/abc-123"));
        assert!(!is_rave_resource_url("https://vkvideo.ru/video-12345_67890"));
        assert_eq!(
            extract_rave_resource_path("https://api.red.wemesh.ca/videos/web/abc-123").as_deref(),
            Some("videos/web/abc-123")
        );
        assert_eq!(
            pick_playable_from_resource_json(&serde_json::json!({
                "data": { "context": { "url": "https://vkvideo.ru/video-12345_67890" } }
            }))
            .as_deref(),
            Some("https://vkvideo.ru/video-12345_67890")
        );
        assert_eq!(
            pick_playable_from_resource_json(&serde_json::json!({
                "data": {
                    "links": [
                        { "url": "https://cdn.example/360.mp4", "height": 360 },
                        { "url": "https://cdn.example/720.mp4", "height": 720 }
                    ]
                }
            }))
            .as_deref(),
            Some("https://cdn.example/720.mp4")
        );
    }
}
