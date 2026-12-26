//! RoomBackend implementation for official Rave rooms (REST + Mercury Protoo WebSocket).
use crate::{
    rave_api::{MeshSummary, RaveApi},
    rave_auth::{generate_uuid_v4, now_ms, RaveAuthClient, RaveSession},
    rave_ws::{
        parse_chat_notification, parse_state_notification, ChatMessageEvent, MercurySocket,
        ProtooMessage, StateMessageEvent,
    },
    room::{
        text_ok, ChatLine, ChatSendError, Member, RoomBackend, RoomCommandError, RoomRole,
        RoomSnapshot, RoomStatus, RoomView, CHAT_CAPACITY,
    },
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const PING_INTERVAL: Duration = Duration::from_secs(5);
const MAX_CHAT_LINES: usize = 24;
const MAX_CHAT_SEEN: usize = 256;
const MAX_BACKOFF_SECS: u64 = 25;
const MAX_RTC_EVENTS: usize = 64;

pub fn is_allowed_rtc_method(method: &str) -> bool {
    matches!(
        method,
        "getRouterRtpCapabilities"
            | "createWebRtcTransport"
            | "connectWebRtcTransport"
            | "produce"
            | "closeProducer"
            | "pauseProducer"
            | "resumeProducer"
            | "resumeConsumer"
            | "pauseConsumer"
            | "restartIce"
    )
}

fn push_rtc_event(st: &mut SharedState, version: &AtomicU64, event: Value) {
    if st.rtc_events.len() >= MAX_RTC_EVENTS {
        st.rtc_events.pop_front();
    }
    st.rtc_events.push_back(event);
    version.fetch_add(1, Ordering::Release);
}

enum BackendCmd {
    SetPlayback { pos: u64, play: bool },
    SendChat { text: String, reply_id: Option<String> },
    SendChatMedia { text: String, media_url: String, reply_id: Option<String> },
    Typing(bool),
    RtcRequest { req_id: u64, method: String, data: Value },
    Stop,
}

#[derive(Debug, Clone, Default)]
pub struct ChatLineMeta {
    pub ext_id: Option<String>,
    pub media_url: Option<String>,
    pub reply_text: Option<String>,
}

struct SharedState {
    view: RoomView,
    user_names: HashMap<u64, String>,
    members: Vec<Member>,
    chat: Vec<ChatLine>,
    chat_meta: HashMap<u64, ChatLineMeta>,
    chat_ext_to_text: HashMap<String, String>,
    chat_seen: HashSet<String>,
    chat_seen_order: VecDeque<String>,
    typing_users: HashMap<u64, Instant>,
    next_chat_id: u64,
    rev: u64,
    last_state_seq: u64,
    pos_ms: u64,
    play: bool,
    dur_ms: u64,
    speed: f64,
    rtt_ms: u64,
    rtc_codec_count: usize,
    rtc_events: VecDeque<Value>,
    last_video_url: Option<String>,
}

impl SharedState {
    fn new() -> Self {
        Self {
            view: RoomView {
                status: RoomStatus::Connecting,
                role: None,
                id: None,
                snapshot: None,
                generation: 0,
                pending_chat: 0,
                unconfirmed_chat: 0,
                chat_accepting: false,
            },
            user_names: HashMap::new(),
            members: Vec::new(),
            chat: Vec::new(),
            chat_meta: HashMap::new(),
            chat_ext_to_text: HashMap::new(),
            chat_seen: HashSet::new(),
            chat_seen_order: VecDeque::new(),
            typing_users: HashMap::new(),
            next_chat_id: 1,
            rev: 0,
            last_state_seq: 0,
            pos_ms: 0,
            play: false,
            dur_ms: 0,
            speed: 1.0,
            rtt_ms: 0,
            rtc_codec_count: 0,
            rtc_events: VecDeque::new(),
            last_video_url: None,
        }
    }

    fn publish_snapshot(&mut self, version: &AtomicU64, now: Instant, age_ms: u64) {
        let dur = self.dur_ms.max(self.pos_ms.saturating_add(1_000));
        self.view.snapshot = Some(Arc::new(RoomSnapshot {
            rev: self.rev,
            pos: self.pos_ms,
            play: self.play,
            dur,
            members: self.members.clone(),
            chat: self.chat.clone(),
            received: now,
            age_ms,
            rtt: self.rtt_ms,
        }));
        version.fetch_add(1, Ordering::Release);
    }

    fn set_status(&mut self, version: &AtomicU64, status: RoomStatus, chat_accepting: bool) {
        self.view.status = status;
        self.view.chat_accepting = chat_accepting;
        version.fetch_add(1, Ordering::Release);
    }
}

fn compute_play_age_ms(play: bool, time_s: f64, dur_ms: u64, clock_offset_secs: f64) -> u64 {
    if !play || !time_s.is_finite() || time_s <= 0.0 {
        return 0;
    }
    let server_now_s = (now_ms() as f64 / 1000.0) + clock_offset_secs;
    let max_drift = if dur_ms > 0 {
        (dur_ms as f64 / 1000.0).clamp(30.0, 6.0 * 3600.0)
    } else {
        3600.0
    };
    let diff_s = (server_now_s - time_s).clamp(0.0, max_drift);
    (diff_s * 1000.0).round() as u64
}

fn seed_from_mesh(
    st: &mut SharedState,
    version: &AtomicU64,
    my_user_id: Option<u64>,
    mesh: &MeshSummary,
    clock_offset_secs: f64,
    now: Instant,
) {
    let mut members = Vec::with_capacity(mesh.users.len());
    let mut role = None;
    for u in &mesh.users {
        st.user_names.insert(u.user_id, u.name.clone());
        if my_user_id == Some(u.user_id) {
            role = Some(if u.is_leader {
                RoomRole::Host
            } else {
                RoomRole::Viewer
            });
        }
        members.push(Member {
            id: u.user_id,
            name: u.name.clone(),
            host: u.is_leader,
        });
    }
    st.members = members;
    st.view.role = role.or(st.view.role);
    st.pos_ms = (mesh.position_s.max(0.0) * 1000.0).round() as u64;
    st.play = mesh.status.eq_ignore_ascii_case("PLAY");
    if mesh.video_duration_s.is_finite() && mesh.video_duration_s > 0.0 {
        st.dur_ms = (mesh.video_duration_s * 1000.0).round() as u64;
    }
    if mesh.playback_speed.is_finite() && mesh.playback_speed > 0.0 {
        st.speed = mesh.playback_speed;
    }
    if mesh.video_url.is_some() {
        st.last_video_url = mesh.video_url.clone();
    } else if mesh.url.is_some() && st.last_video_url.is_none() {
        st.last_video_url = mesh.url.clone();
    }
    let age_ms = compute_play_age_ms(st.play, mesh.time_s, st.dur_ms, clock_offset_secs);
    st.publish_snapshot(version, now, age_ms);
}

fn apply_state_event(
    st: &mut SharedState,
    version: &AtomicU64,
    my_user_id: Option<u64>,
    ev: &StateMessageEvent,
    clock_offset_secs: f64,
    now: Instant,
) -> bool {
    if ev.sequence > 0 {
        if ev.sequence <= st.last_state_seq {
            return false;
        }
        st.last_state_seq = ev.sequence;
        st.rev = st.rev.max(ev.sequence);
    } else {
        st.rev = st.rev.saturating_add(1);
    }
    if !ev.users.is_empty() {
        let mut members = Vec::with_capacity(ev.users.len());
        let mut role = None;
        for u in &ev.users {
            let display = if u.name.starts_with("User ") && u.handle.is_none() {
                st.user_names
                    .get(&u.user_id)
                    .cloned()
                    .unwrap_or_else(|| u.name.clone())
            } else {
                st.user_names.insert(u.user_id, u.name.clone());
                u.name.clone()
            };
            if my_user_id == Some(u.user_id) {
                role = Some(if u.is_leader {
                    RoomRole::Host
                } else {
                    RoomRole::Viewer
                });
            }
            members.push(Member {
                id: u.user_id,
                name: display,
                host: u.is_leader,
            });
        }
        st.members = members;
        st.view.role = role.or(Some(RoomRole::Viewer));
    }
    st.pos_ms = (ev.position_s.max(0.0) * 1000.0).round() as u64;
    st.play = ev.status.eq_ignore_ascii_case("PLAY");
    if ev.playback_speed.is_finite() && ev.playback_speed > 0.0 {
        st.speed = ev.playback_speed;
    }
    if ev.video_url.is_some() {
        st.last_video_url = ev.video_url.clone();
    } else if ev.url.is_some() {
        st.last_video_url = ev.url.clone();
    }
    let age_ms = compute_play_age_ms(st.play, ev.time_s, st.dur_ms, clock_offset_secs);
    st.publish_snapshot(version, now, age_ms);
    true
}

fn apply_chat_event(
    st: &mut SharedState,
    version: &AtomicU64,
    ev: &ChatMessageEvent,
    now: Instant,
) -> bool {
    let text = ev.text.trim();
    if text.is_empty() && ev.media_url.is_none() {
        return false;
    }
    if !ev.id.is_empty() {
        if st.chat_seen.contains(&ev.id) {
            return false;
        }
        if st.chat_seen_order.len() >= MAX_CHAT_SEEN {
            if let Some(oldest) = st.chat_seen_order.pop_front() {
                st.chat_seen.remove(&oldest);
                st.chat_ext_to_text.remove(&oldest);
            }
        }
        st.chat_seen.insert(ev.id.clone());
        st.chat_seen_order.push_back(ev.id.clone());
        if !text.is_empty() {
            let short: String = text.chars().take(80).collect();
            st.chat_ext_to_text.insert(ev.id.clone(), short);
        }
    }
    let id = st.next_chat_id;
    st.next_chat_id = st.next_chat_id.saturating_add(1);
    let name = st
        .user_names
        .get(&ev.from_user_id)
        .cloned()
        .unwrap_or_else(|| {
            if ev.from_user_id > 0 {
                format!("User {}", ev.from_user_id)
            } else {
                "Rave".into()
            }
        });
    let reply_text = ev
        .reply_id
        .as_deref()
        .and_then(|rid| st.chat_ext_to_text.get(rid).cloned());
    let ext_id = (!ev.id.is_empty()).then(|| ev.id.clone());
    if ext_id.is_some() || ev.media_url.is_some() || reply_text.is_some() {
        st.chat_meta.insert(
            id,
            ChatLineMeta {
                ext_id,
                media_url: ev.media_url.clone(),
                reply_text,
            },
        );
    }
    st.chat.push(ChatLine {
        id,
        from: ev.from_user_id,
        name,
        text: text.chars().take(180).collect(),
    });
    if st.chat.len() > MAX_CHAT_LINES {
        let excess = st.chat.len() - MAX_CHAT_LINES;
        for removed in st.chat.drain(0..excess) {
            st.chat_meta.remove(&removed.id);
        }
    }
    st.publish_snapshot(version, now, 0);
    true
}

fn build_join_rtp_capabilities(router_caps: &Value) -> Value {
    let mut obj = serde_json::Map::new();
    if let Some(codecs) = router_caps.get("codecs").filter(|v| v.is_array()) {
        obj.insert("codecs".into(), codecs.clone());
    } else {
        obj.insert("codecs".into(), Value::Array(vec![]));
    }
    if let Some(exts) = router_caps
        .get("headerExtensions")
        .filter(|v| v.is_array())
    {
        obj.insert("headerExtensions".into(), exts.clone());
    } else {
        obj.insert("headerExtensions".into(), Value::Array(vec![]));
    }
    Value::Object(obj)
}

fn backoff_duration(attempt: u32) -> Duration {
    let shift = attempt.min(5);
    let base = (1u64 << shift).min(MAX_BACKOFF_SECS);
    let jitter_ms = (now_ms().unsigned_abs() % 450) as u64;
    Duration::from_secs(base) + Duration::from_millis(jitter_ms)
}

pub struct RaveRoomBackend {
    mesh_id: String,
    shared: Arc<Mutex<SharedState>>,
    version: Arc<AtomicU64>,
    connected: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    tx: Sender<BackendCmd>,
}

impl RaveRoomBackend {
    pub fn connect(
        auth: Arc<RaveAuthClient>,
        session: RaveSession,
        mesh_id: String,
    ) -> Result<Self, String> {
        let user_id = session
            .user_id
            .ok_or_else(|| "В сессии Rave отсутствует user_id. Повторите вход.".to_string())?;
        let shared = Arc::new(Mutex::new(SharedState::new()));
        shared.lock().unwrap().view.id = Some(user_id);
        let version = Arc::new(AtomicU64::new(1));
        let connected = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        let w_shared = shared.clone();
        let w_ver = version.clone();
        let w_conn = connected.clone();
        let w_stop = stop.clone();
        let w_mesh = mesh_id.clone();

        thread::spawn(move || {
            let api = RaveApi::new(auth);
            run_worker(
                api, session, user_id, w_mesh, w_shared, w_ver, w_conn, w_stop, rx,
            );
        });

        Ok(Self {
            mesh_id,
            shared,
            version,
            connected,
            stop,
            tx,
        })
    }

    #[allow(dead_code)]
    pub fn mesh_id(&self) -> &str {
        &self.mesh_id
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn rtc_status(&self) -> (bool, usize) {
        let count = self.shared.lock().unwrap().rtc_codec_count;
        (count > 0, count)
    }

    pub fn send_rtc_request(&self, req_id: u64, method: String, data: Value) -> Result<(), String> {
        if !is_allowed_rtc_method(&method) {
            return Err(format!("Метод WebRTC не разрешён: {method}"));
        }
        if !self.is_connected() {
            return Err("Комната не подключена".into());
        }
        self.tx
            .send(BackendCmd::RtcRequest { req_id, method, data })
            .map_err(|_| "Канал комнаты закрыт".into())
    }

    pub fn drain_rtc_events(&self) -> Vec<Value> {
        let mut st = self.shared.lock().unwrap();
        st.rtc_events.drain(..).collect()
    }

    pub fn meta_snapshot(&self) -> (RoomView, Option<String>, Vec<String>, HashMap<u64, ChatLineMeta>) {
        let mut st = self.shared.lock().unwrap();
        let now = Instant::now();
        st.typing_users
            .retain(|_, ts| now.saturating_duration_since(*ts) < Duration::from_secs(6));
        let mut typing_names: Vec<String> = st
            .typing_users
            .keys()
            .map(|uid| {
                st.user_names
                    .get(uid)
                    .cloned()
                    .unwrap_or_else(|| format!("User {uid}"))
            })
            .collect();
        typing_names.sort();
        (
            st.view.clone(),
            st.last_video_url.clone(),
            typing_names,
            st.chat_meta.clone(),
        )
    }

    pub fn send_typing(&self, active: bool) {
        if self.is_connected() {
            let _ = self.tx.send(BackendCmd::Typing(active));
        }
    }

    pub fn try_send_chat_reply(
        &self,
        text: String,
        reply_id: Option<String>,
    ) -> Result<(), ChatSendError> {
        if !self.is_connected() {
            return Err(ChatSendError::NotConnected);
        }
        let trimmed = text.trim().to_owned();
        if !text_ok(&trimmed, 180) {
            return Err(ChatSendError::InvalidText);
        }
        {
            let mut st = self.shared.lock().unwrap();
            if !st.view.chat_accepting {
                return Err(ChatSendError::NotConnected);
            }
            if st.view.pending_chat >= CHAT_CAPACITY {
                return Err(ChatSendError::Full);
            }
            st.view.pending_chat += 1;
            self.version.fetch_add(1, Ordering::Release);
        }
        let clean_reply = reply_id
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if self
            .tx
            .send(BackendCmd::SendChat {
                text: trimmed,
                reply_id: clean_reply,
            })
            .is_err()
        {
            let mut st = self.shared.lock().unwrap();
            st.view.pending_chat = st.view.pending_chat.saturating_sub(1);
            self.version.fetch_add(1, Ordering::Release);
            return Err(ChatSendError::SessionEnded);
        }
        Ok(())
    }

    pub fn send_chat_with_media(
        &self,
        text: &str,
        media_url: String,
        reply_id: Option<&str>,
    ) -> Result<(), ChatSendError> {
        let trimmed = text.trim().to_owned();
        if !media_url.starts_with("https://") {
            return Err(ChatSendError::InvalidText);
        }
        {
            let mut st = self.shared.lock().unwrap();
            if st.view.status != RoomStatus::Connected {
                return Err(ChatSendError::NotConnected);
            }
            if st.view.pending_chat >= CHAT_CAPACITY {
                return Err(ChatSendError::Full);
            }
            st.view.pending_chat += 1;
            self.version.fetch_add(1, Ordering::Release);
        }
        let clean_reply = reply_id
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if self
            .tx
            .send(BackendCmd::SendChatMedia {
                text: trimmed,
                media_url,
                reply_id: clean_reply,
            })
            .is_err()
        {
            let mut st = self.shared.lock().unwrap();
            st.view.pending_chat = st.view.pending_chat.saturating_sub(1);
            self.version.fetch_add(1, Ordering::Release);
            return Err(ChatSendError::SessionEnded);
        }
        Ok(())
    }
}

impl RoomBackend for RaveRoomBackend {
    fn view(&self) -> RoomView {
        self.shared.lock().unwrap().view.clone()
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }

    fn set_playback(&self, pos: u64, play: bool) -> Result<(), RoomCommandError> {
        if !self.is_connected() {
            return Err(RoomCommandError::NotConnected);
        }
        let role = self.shared.lock().unwrap().view.role;
        if role != Some(RoomRole::Host) {
            return Err(RoomCommandError::NotHost);
        }
        self.tx
            .send(BackendCmd::SetPlayback { pos, play })
            .map_err(|_| RoomCommandError::QueueUnavailable)
    }

    fn try_send_chat(&self, text: String) -> Result<(), ChatSendError> {
        self.try_send_chat_reply(text, None)
    }
}

impl Drop for RaveRoomBackend {
    fn drop(&mut self) {
        // Non-blocking teardown: worker exits cleanly on `stop` / `BackendCmd::Stop`
        // and calls best-effort `leave_mesh` off the Win32 UI thread.
        self.stop.store(true, Ordering::Release);
        let _ = self.tx.send(BackendCmd::Stop);
    }
}

enum WaitOutcome {
    Response {
        ok: bool,
        data: Value,
        error_reason: Option<String>,
    },
    Action(NotifAction),
    Stopped,
    TimedOut,
}

#[allow(clippy::too_many_arguments)]
fn wait_for_response(
    ws: &mut MercurySocket,
    expected_id: u32,
    timeout: Duration,
    stop: &AtomicBool,
    shared: &Arc<Mutex<SharedState>>,
    version: &AtomicU64,
    my_user_id: u64,
    clock_offset_secs: f64,
) -> WaitOutcome {
    let deadline = Instant::now() + timeout;
    loop {
        if stop.load(Ordering::Acquire) {
            return WaitOutcome::Stopped;
        }
        if Instant::now() >= deadline {
            return WaitOutcome::TimedOut;
        }
        match ws.poll_protoo() {
            Ok(None) => continue,
            Ok(Some(ProtooMessage::Response {
                id,
                ok,
                data,
                error_reason,
            })) if id == expected_id as u64 => {
                return WaitOutcome::Response {
                    ok,
                    data,
                    error_reason,
                };
            }
            Ok(Some(ProtooMessage::Request { id, .. })) => {
                let _ = ws.reject_server_request(id, 501, "Not supported in Rave-Rust");
            }
            Ok(Some(ProtooMessage::Notification { method, data })) => {
                match handle_notification(
                    &method,
                    &data,
                    shared,
                    version,
                    my_user_id,
                    clock_offset_secs,
                ) {
                    NotifAction::Continue => {}
                    other => return WaitOutcome::Action(other),
                }
            }
            Ok(Some(ProtooMessage::Response { .. })) => {}
            Err(_) => return WaitOutcome::TimedOut,
        }
    }
}

enum NotifAction {
    Continue,
    Reconnect,
    Stop(String),
}

fn handle_notification(
    method: &str,
    data: &Value,
    shared: &Arc<Mutex<SharedState>>,
    version: &AtomicU64,
    my_user_id: u64,
    clock_offset_secs: f64,
) -> NotifAction {
    let now = Instant::now();
    match method {
        "stateMessage" => {
            if let Some(ev) = parse_state_notification(data) {
                let mut st = shared.lock().unwrap();
                let _ =
                    apply_state_event(&mut st, version, Some(my_user_id), &ev, clock_offset_secs, now);
            }
            NotifAction::Continue
        }
        "chatMessage" => {
            if let Some(ev) = parse_chat_notification(data) {
                let mut st = shared.lock().unwrap();
                st.typing_users.remove(&ev.from_user_id);
                let _ = apply_chat_event(&mut st, version, &ev, now);
            }
            NotifAction::Continue
        }
        "typing" | "typing_pause" | "typing_stop" => {
            if let Some((uid, active)) = crate::rave_ws::parse_typing_notification(method, data) {
                if uid != my_user_id {
                    let mut st = shared.lock().unwrap();
                    if active {
                        st.typing_users.insert(uid, now);
                    } else {
                        st.typing_users.remove(&uid);
                    }
                    version.fetch_add(1, Ordering::Release);
                }
            }
            NotifAction::Continue
        }
        "queueMessage" => {
            let mut st = shared.lock().unwrap();
            push_rtc_event(
                &mut st,
                version,
                json!({ "type": "roomQueue", "data": data }),
            );
            NotifAction::Continue
        }
        "activeSpeaker" => {
            let mut st = shared.lock().unwrap();
            push_rtc_event(
                &mut st,
                version,
                json!({ "type": "activeSpeaker", "data": data }),
            );
            NotifAction::Continue
        }
        "displayInfoChanged" => {
            if let Some(uid) = data
                .get("userId")
                .or_else(|| data.get("id"))
                .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
            {
                if let Some(name) = data
                    .get("displayName")
                    .or_else(|| data.get("name"))
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let mut st = shared.lock().unwrap();
                    st.user_names.insert(uid, name.to_owned());
                    if let Some(m) = st.members.iter_mut().find(|m| m.id == uid) {
                        m.name = name.to_owned();
                    }
                    let rev = st.rev;
                    let pos = st.pos_ms;
                    let play = st.play;
                    let dur = st.dur_ms.max(pos.saturating_add(1_000));
                    let members = st.members.clone();
                    let chat = st.chat.clone();
                    let rtt = st.rtt_ms;
                    st.view.snapshot = Some(Arc::new(RoomSnapshot {
                        rev,
                        pos,
                        play,
                        dur,
                        members,
                        chat,
                        received: now,
                        age_ms: 0,
                        rtt,
                    }));
                    version.fetch_add(1, Ordering::Release);
                }
            }
            NotifAction::Continue
        }
        "consumerClosed" | "consumerPaused" | "consumerResumed" => {
            let mut st = shared.lock().unwrap();
            push_rtc_event(
                &mut st,
                version,
                json!({ "type": "rtcConsumerEvent", "method": method, "data": data }),
            );
            NotifAction::Continue
        }
        "kicked" => NotifAction::Stop("Вы были удалены из комнаты Rave.".into()),
        "disconnected" => {
            let reason = data
                .get("reason")
                .and_then(|x| x.as_str())
                .unwrap_or("UNKNOWN");
            match reason {
                "MANUAL_LEAVE" => NotifAction::Stop("Сессия комнаты завершена.".into()),
                "NEW_PEER" => {
                    NotifAction::Stop("Подключение заменено другим клиентом Rave.".into())
                }
                _ => NotifAction::Reconnect,
            }
        }
        _ => NotifAction::Continue,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    api: RaveApi,
    session: RaveSession,
    my_user_id: u64,
    mesh_id: String,
    shared: Arc<Mutex<SharedState>>,
    version: Arc<AtomicU64>,
    connected: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    rx: Receiver<BackendCmd>,
) {
    let peer_id = format!("{}_{}", my_user_id, session.device_id);
    let mut attempt: u32 = 0;

    'outer: while !stop.load(Ordering::Acquire) {
        connected.store(false, Ordering::Release);
        {
            let mut st = shared.lock().unwrap();
            let status = if attempt == 0 {
                RoomStatus::Connecting
            } else {
                RoomStatus::Reconnecting
            };
            st.set_status(&version, status, false);
        }

        let mesh = match api.get_mesh(&session, &mesh_id) {
            Ok(m) => m,
            Err(e) => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!("Ошибка комнаты Rave: {e}")),
                    false,
                );
                if e.contains("403") || e.contains("404") || e.contains("не найдена") {
                    break 'outer;
                }
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };
        let Some(server) = mesh.server.clone().filter(|s| !s.is_empty()) else {
            shared.lock().unwrap().set_status(
                &version,
                RoomStatus::Other("Комната Rave не вернула адрес mercury-сервера.".into()),
                false,
            );
            break 'outer;
        };
        let clock_offset = api.auth().clock_offset_secs();
        {
            let mut st = shared.lock().unwrap();
            seed_from_mesh(&mut st, &version, Some(my_user_id), &mesh, clock_offset, Instant::now());
        }

        let mut ws = match MercurySocket::connect(
            &server,
            &mesh_id,
            &peer_id,
            session.bearer_token(),
            5,
        ) {
            Ok(s) => s,
            Err(e) => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!("Mercury WS: {e}")),
                    false,
                );
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };

        let caps_id = match ws.send_protoo_request("getRouterRtpCapabilities", json!({})) {
            Ok(id) => id,
            Err(e) => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!("getRouterRtpCapabilities: {e}")),
                    false,
                );
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };
        let router_caps = match wait_for_response(
            &mut ws,
            caps_id,
            Duration::from_secs(6),
            &stop,
            &shared,
            &version,
            my_user_id,
            clock_offset,
        ) {
            WaitOutcome::Response {
                ok: true, data, ..
            } => data,
            WaitOutcome::Response {
                ok: false,
                error_reason,
                ..
            } => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!(
                        "Mercury getRouterRtpCapabilities отклонён: {}",
                        error_reason.unwrap_or_else(|| "unknown".into())
                    )),
                    false,
                );
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Stop(msg)) => {
                shared
                    .lock()
                    .unwrap()
                    .set_status(&version, RoomStatus::Other(msg), false);
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Stopped => {
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Reconnect) | WaitOutcome::TimedOut => {
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
            WaitOutcome::Action(NotifAction::Continue) => unreachable!(),
        };

        let rtc_codec_count = router_caps
            .get("codecs")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        {
            let mut st = shared.lock().unwrap();
            st.rtc_codec_count = rtc_codec_count;
            version.fetch_add(1, Ordering::Release);
        }

        let join_payload = json!({
            "rtpCapabilities": build_join_rtp_capabilities(&router_caps),
            "sctpCapabilities": {
                "numStreams": { "OS": 1024, "MIS": 1024 }
            },
            "transcripts": true,
            "can_transcribe": false
        });
        let join_id = match ws.send_protoo_request("join", join_payload) {
            Ok(id) => id,
            Err(e) => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!("Mercury join send: {e}")),
                    false,
                );
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };
        match wait_for_response(
            &mut ws,
            join_id,
            Duration::from_secs(8),
            &stop,
            &shared,
            &version,
            my_user_id,
            clock_offset,
        ) {
            WaitOutcome::Response { ok: true, .. } => {}
            WaitOutcome::Response {
                ok: false,
                error_reason,
                ..
            } => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!(
                        "Mercury отклонил join: {}",
                        error_reason.unwrap_or_else(|| "требуется WebRTC transport".into())
                    )),
                    false,
                );
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Stop(msg)) => {
                shared
                    .lock()
                    .unwrap()
                    .set_status(&version, RoomStatus::Other(msg), false);
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Stopped => {
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Reconnect) | WaitOutcome::TimedOut => {
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
            WaitOutcome::Action(NotifAction::Continue) => unreachable!(),
        }

        let fj_id = match ws.send_protoo_request("fullyJoined", json!({})) {
            Ok(id) => id,
            Err(e) => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!("Mercury fullyJoined: {e}")),
                    false,
                );
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
        };
        match wait_for_response(
            &mut ws,
            fj_id,
            Duration::from_secs(6),
            &stop,
            &shared,
            &version,
            my_user_id,
            clock_offset,
        ) {
            WaitOutcome::Response { ok: true, .. } => {}
            WaitOutcome::Response {
                ok: false,
                error_reason,
                ..
            } => {
                shared.lock().unwrap().set_status(
                    &version,
                    RoomStatus::Other(format!(
                        "Mercury отклонил fullyJoined: {}",
                        error_reason.unwrap_or_else(|| "unknown".into())
                    )),
                    false,
                );
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Stop(msg)) => {
                shared
                    .lock()
                    .unwrap()
                    .set_status(&version, RoomStatus::Other(msg), false);
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Stopped => {
                ws.send_close();
                break 'outer;
            }
            WaitOutcome::Action(NotifAction::Reconnect) | WaitOutcome::TimedOut => {
                ws.send_close();
                if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
                    break 'outer;
                }
                attempt = attempt.saturating_add(1);
                continue;
            }
            WaitOutcome::Action(NotifAction::Continue) => unreachable!(),
        }

        attempt = 0;
        {
            let mut st = shared.lock().unwrap();
            // Reset server sequence watermark on each new Mercury connection.
            st.last_state_seq = 0;
            st.view.generation = st.view.generation.saturating_add(1);
            st.set_status(&version, RoomStatus::Connected, true);
            if st.view.role.is_none() {
                st.view.role = Some(RoomRole::Viewer);
            }
            st.publish_snapshot(&version, Instant::now(), 0);
        }
        connected.store(true, Ordering::Release);

        let mut last_ping = Instant::now();
        let mut inflight_pings: HashMap<u32, Instant> = HashMap::new();
        let mut inflight_rtc: HashMap<u32, u64> = HashMap::new();
        let mut missed_pings: u32 = 0;
        let server_changed = Arc::new(AtomicBool::new(false));
        let mut server_check_started = false;

        loop {
            if stop.load(Ordering::Acquire) {
                ws.send_close();
                break 'outer;
            }
            if server_changed.load(Ordering::Acquire) {
                ws.send_close();
                break;
            }

            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    BackendCmd::Stop => {
                        ws.send_close();
                        break 'outer;
                    }
                    BackendCmd::SetPlayback { pos, play } => {
                        // Offload REST call so WS loop stays responsive.
                        let speed = shared.lock().unwrap().speed;
                        let pos_s = pos as f64 / 1000.0;
                        let auth_c = api.auth().clone();
                        let sess_c = session.clone();
                        let mesh_c = mesh_id.clone();
                        let sh_c = shared.clone();
                        let ver_c = version.clone();
                        thread::spawn(move || {
                            let bg_api = RaveApi::new(auth_c);
                            if let Err(e) =
                                bg_api.update_mesh_state(&sess_c, &mesh_c, play, pos_s, speed)
                            {
                                let mut st = sh_c.lock().unwrap();
                                push_rtc_event(
                                    &mut st,
                                    &ver_c,
                                    json!({
                                        "type": "toast",
                                        "text": format!("Ошибка управления комнатой: {e}"),
                                        "kind": "err"
                                    }),
                                );
                            }
                        });
                    }
                    BackendCmd::SendChat { text, reply_id } => {
                        let msg_id = generate_uuid_v4();
                        let mut payload = json!({ "id": msg_id, "chat": text });
                        if let Some(rid) = &reply_id {
                            payload["reply"] = json!(rid);
                        }
                        let send_res = ws.send_protoo_notify("chatMessage", payload);
                        let mut st = shared.lock().unwrap();
                        st.view.pending_chat = st.view.pending_chat.saturating_sub(1);
                        if send_res.is_ok() {
                            let ev = ChatMessageEvent {
                                id: msg_id,
                                from_user_id: my_user_id,
                                text,
                                media_url: None,
                                reply_id,
                            };
                            let _ = apply_chat_event(&mut st, &version, &ev, Instant::now());
                        } else {
                            st.view.unconfirmed_chat = st.view.unconfirmed_chat.saturating_add(1);
                            version.fetch_add(1, Ordering::Release);
                        }
                    }
                    BackendCmd::SendChatMedia { text, media_url, reply_id } => {
                        let msg_id = generate_uuid_v4();
                        let mut payload = json!({
                            "id": msg_id,
                            "chat": text,
                            "media": [{ "url": media_url }],
                        });
                        if let Some(rid) = &reply_id {
                            payload["reply"] = json!(rid);
                        }
                        let send_res = ws.send_protoo_notify("chatMessage", payload);
                        let mut st = shared.lock().unwrap();
                        st.view.pending_chat = st.view.pending_chat.saturating_sub(1);
                        if send_res.is_ok() {
                            let ev = ChatMessageEvent {
                                id: msg_id,
                                from_user_id: my_user_id,
                                text,
                                media_url: Some(media_url),
                                reply_id,
                            };
                            let _ = apply_chat_event(&mut st, &version, &ev, Instant::now());
                        } else {
                            st.view.unconfirmed_chat = st.view.unconfirmed_chat.saturating_add(1);
                            version.fetch_add(1, Ordering::Release);
                        }
                    }
                    BackendCmd::Typing(active) => {
                        let method = if active { "typing" } else { "typing_stop" };
                        let _ = ws.send_protoo_notify(method, json!({}));
                    }
                    BackendCmd::RtcRequest { req_id, method, data } => {
                        if !is_allowed_rtc_method(&method) {
                            let mut st = shared.lock().unwrap();
                            push_rtc_event(
                                &mut st,
                                &version,
                                json!({ "type": "rtcResponse", "reqId": req_id, "ok": false, "data": null, "error": "disallowed method" }),
                            );
                        } else {
                            match ws.send_protoo_request(&method, data) {
                                Ok(protoo_id) => {
                                    inflight_rtc.insert(protoo_id, req_id);
                                }
                                Err(e) => {
                                    let mut st = shared.lock().unwrap();
                                    push_rtc_event(
                                        &mut st,
                                        &version,
                                        json!({ "type": "rtcResponse", "reqId": req_id, "ok": false, "data": null, "error": e }),
                                    );
                                }
                            }
                        }
                    }
                }
            }

            if last_ping.elapsed() >= PING_INTERVAL {
                last_ping = Instant::now();
                if !inflight_pings.is_empty() {
                    missed_pings += 1;
                    if missed_pings == 2 && !server_check_started {
                        server_check_started = true;
                        let auth_c = api.auth().clone();
                        let sess_c = session.clone();
                        let mesh_c = mesh_id.clone();
                        let srv_c = server.clone();
                        let flag = server_changed.clone();
                        thread::spawn(move || {
                            let bg_api = RaveApi::new(auth_c);
                            if let Ok(fresh) = bg_api.get_mesh(&sess_c, &mesh_c) {
                                if let Some(new_srv) = fresh.server.as_deref() {
                                    if !new_srv.is_empty() && new_srv != srv_c {
                                        flag.store(true, Ordering::Release);
                                    }
                                }
                            }
                        });
                    } else if missed_pings >= 3 {
                        ws.send_close();
                        break;
                    }
                }
                match ws.send_protoo_request("clientPing", json!({})) {
                    Ok(id) => {
                        inflight_pings.insert(id, Instant::now());
                        if inflight_pings.len() > 8 {
                            inflight_pings.clear();
                            inflight_pings.insert(id, Instant::now());
                        }
                    }
                    Err(_) => {
                        ws.send_close();
                        break;
                    }
                }
            }

            match ws.poll_protoo() {
                Ok(None) => {}
                Ok(Some(ProtooMessage::Response {
                    id,
                    ok,
                    data,
                    error_reason,
                })) => {
                    if let Some(req_id) = inflight_rtc.remove(&(id as u32)) {
                        let mut st = shared.lock().unwrap();
                        push_rtc_event(
                            &mut st,
                            &version,
                            json!({
                                "type": "rtcResponse",
                                "reqId": req_id,
                                "ok": ok,
                                "data": data,
                                "error": error_reason,
                            }),
                        );
                    } else if let Some(sent_at) = inflight_pings.remove(&(id as u32)) {
                        if ok {
                            let rtt = sent_at.elapsed().as_millis() as u64;
                            inflight_pings.clear();
                            missed_pings = 0;
                            server_check_started = false;
                            shared.lock().unwrap().rtt_ms = rtt;
                        }
                    }
                }
                Ok(Some(ProtooMessage::Request { id, method, data })) => {
                    if method == "newConsumer" {
                        let _ = ws.accept_server_request(id, json!({}));
                        let mut st = shared.lock().unwrap();
                        push_rtc_event(
                            &mut st,
                            &version,
                            json!({ "type": "rtcConsumer", "consumer": data }),
                        );
                    } else {
                        let _ = ws.reject_server_request(id, 501, "Not supported in Rave-Rust");
                    }
                }
                Ok(Some(ProtooMessage::Notification { method, data })) => {
                    match handle_notification(
                        &method,
                        &data,
                        &shared,
                        &version,
                        my_user_id,
                        api.auth().clock_offset_secs(),
                    ) {
                        NotifAction::Continue => {}
                        NotifAction::Reconnect => {
                            ws.send_close();
                            break;
                        }
                        NotifAction::Stop(msg) => {
                            connected.store(false, Ordering::Release);
                            shared
                                .lock()
                                .unwrap()
                                .set_status(&version, RoomStatus::Other(msg), false);
                            ws.send_close();
                            break 'outer;
                        }
                    }
                }
                Err(_) => {
                    break;
                }
            }
        }

        connected.store(false, Ordering::Release);
        attempt = attempt.saturating_add(1);
        if sleep_interruptible(backoff_duration(attempt), &stop, &rx) {
            break 'outer;
        }
    }

    connected.store(false, Ordering::Release);
    shared.lock().unwrap().view.chat_accepting = false;
    version.fetch_add(1, Ordering::Release);
    let _ = api.leave_mesh(&session, &mesh_id);
}

fn sleep_interruptible(dur: Duration, stop: &AtomicBool, rx: &Receiver<BackendCmd>) -> bool {
    let deadline = Instant::now() + dur;
    while Instant::now() < deadline {
        if stop.load(Ordering::Acquire) {
            return true;
        }
        if matches!(rx.try_recv(), Ok(BackendCmd::Stop)) {
            return true;
        }
        thread::sleep(Duration::from_millis(40));
    }
    stop.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rave_api::MeshUser;

    #[test]
    fn maps_state_event_and_enforces_monotonic_sequence() {
        let mut st = SharedState::new();
        let ver = AtomicU64::new(0);
        let now = Instant::now();
        let mesh = MeshSummary {
            id: "123e4567-e89b-12d3-a456-426614174000".into(),
            server: Some("m1.rave.test".into()),
            url: None,
            video_url: Some("https://example.com/v.mp4".into()),
            video_title: None,
            video_author: None,
            video_thumbnail: None,
            video_provider: None,
            video_duration_s: 0.0,
            share_link: None,
            category: None,
            created_at: None,
            originator: Some(1),
            status: "PAUS".into(),
            position_s: 10.0,
            time_s: 0.0,
            playback_speed: 1.0,
            is_public: false,
            is_friend: false,
            is_local: false,
            is_live: false,
            privacy_mode: Some("PRIVATE".into()),
            users: vec![
                MeshUser {
                    user_id: 1,
                    name: "Alice".into(),
                    handle: Some("alice".into()),
                    avatar: None,
                    country: None,
                    is_leader: true,
                },
                MeshUser {
                    user_id: 2,
                    name: "Bob".into(),
                    handle: None,
                    avatar: None,
                    country: None,
                    is_leader: false,
                },
            ],
        };
        seed_from_mesh(&mut st, &ver, Some(1), &mesh, 0.0, now);
        assert_eq!(st.view.role, Some(RoomRole::Host));
        assert_eq!(st.members.len(), 2);
        assert_eq!(st.pos_ms, 10_000);
        assert!(!st.play);

        let ev_new = StateMessageEvent {
            sequence: 5,
            server: Some("m1.rave.test".into()),
            status: "PLAY".into(),
            position_s: 25.5,
            time_s: 0.0,
            playback_speed: 1.0,
            video_url: None,
            url: None,
            users: vec![MeshUser {
                user_id: 2,
                name: "User 2".into(),
                handle: None,
                avatar: None,
                country: None,
                is_leader: true,
            }],
        };
        assert!(apply_state_event(&mut st, &ver, Some(1), &ev_new, 0.0, now));
        assert_eq!(st.last_state_seq, 5);
        assert!(st.play);
        assert_eq!(st.pos_ms, 25_500);
        assert_eq!(st.members[0].name, "Bob");
        assert_eq!(st.view.role, Some(RoomRole::Viewer));

        let ev_old = StateMessageEvent {
            sequence: 4,
            ..ev_new
        };
        assert!(!apply_state_event(&mut st, &ver, Some(1), &ev_old, 0.0, now));
        assert_eq!(st.last_state_seq, 5);
    }

    #[test]
    fn chat_dedups_by_id_with_fifo_and_caps_at_24_lines() {
        let mut st = SharedState::new();
        let ver = AtomicU64::new(0);
        st.user_names.insert(42, "Alice".into());
        let now = Instant::now();
        let dup = ChatMessageEvent {
            id: "same".into(),
            from_user_id: 42,
            text: "Hello".into(),
            media_url: None,
            reply_id: None,
        };
        assert!(apply_chat_event(&mut st, &ver, &dup, now));
        assert!(!apply_chat_event(&mut st, &ver, &dup, now));
        assert_eq!(st.chat.len(), 1);
        assert_eq!(st.chat[0].name, "Alice");

        for i in 0..270 {
            let ev = ChatMessageEvent {
                id: format!("m-{i}"),
                from_user_id: 42,
                text: format!("msg {i}"),
                media_url: None,
                reply_id: None,
            };
            assert!(apply_chat_event(&mut st, &ver, &ev, now));
        }
        assert_eq!(st.chat.len(), MAX_CHAT_LINES);
        assert_eq!(st.chat.last().unwrap().text, "msg 269");
        // Most recent IDs stay deduplicated after FIFO eviction.
        let recent_dup = ChatMessageEvent {
            id: "m-269".into(),
            from_user_id: 42,
            text: "dup".into(),
            media_url: None,
            reply_id: None,
        };
        assert!(!apply_chat_event(&mut st, &ver, &recent_dup, now));
        assert_eq!(st.chat_seen.len(), MAX_CHAT_SEEN);
    }

    #[test]
    fn rtc_allowlist_and_event_queue_cap() {
        assert!(is_allowed_rtc_method("createWebRtcTransport"));
        assert!(is_allowed_rtc_method("connectWebRtcTransport"));
        assert!(is_allowed_rtc_method("produce"));
        assert!(is_allowed_rtc_method("closeProducer"));
        assert!(!is_allowed_rtc_method("kick"));
        assert!(!is_allowed_rtc_method("chatMessage"));
        assert!(!is_allowed_rtc_method(""));

        let mut st = SharedState::new();
        let ver = AtomicU64::new(0);
        for i in 0..(MAX_RTC_EVENTS + 10) {
            push_rtc_event(&mut st, &ver, json!({ "i": i }));
        }
        assert_eq!(st.rtc_events.len(), MAX_RTC_EVENTS);
        assert_eq!(st.rtc_events.front().unwrap()["i"], 10);
        assert_eq!(st.rtc_events.back().unwrap()["i"], MAX_RTC_EVENTS + 9);
    }
}
