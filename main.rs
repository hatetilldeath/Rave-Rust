#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::needless_return)]
#[cfg(feature = "sync-bench")]
mod bench;
mod chat_outbox;
mod client;
mod controls;
mod gui;
mod handoff;
mod invitation;
mod local_backend;
mod netlab;
mod protocol;
mod presence;
mod rave_api;
mod rave_auth;
mod rave_backend;
mod rave_picker;
mod rave_rtc;
mod rave_ui;
mod rave_ws;
mod room;
mod server;
mod source;
mod trust;
use crate::{
    controls::{Control, HostControls},
    gui::*,
    local_backend::LocalRoomBackend,
    protocol::Invite,
    room::{
        text_ok, ChatLine, ChatSendError, Member, RoomBackend, RoomRole, RoomSnapshot, RoomStatus,
        CHAT_CAPACITY,
    },
};
use source::Source;
use std::{
    env,
    ffi::OsStr,
    fs,
    io::Write,
    net::SocketAddr,
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
fn err(x: impl ToString) -> String {
    x.to_string()
}

const RATE_MIN: f64 = 0.94;
const RATE_MAX: f64 = 1.06;
const RATE_RETRY_MS: u64 = 300;

#[derive(Clone, Copy, Debug)]
struct SeekLead {
    running: f64,
    starting: f64,
}
impl SeekLead {
    fn new() -> Self {
        Self {
            running: 120.0,
            starting: 180.0,
        }
    }
    fn for_play(self, starting: bool) -> u64 {
        (if starting {
            self.starting
        } else {
            self.running
        })
        .round() as u64
    }
    fn observe(&mut self, starting: bool, error_ms: i64) {
        let v = if starting {
            &mut self.starting
        } else {
            &mut self.running
        };
        // Positive error means the decoded player is behind the room clock.
        // Bound the correction and learn only from completed same-revision seeks.
        *v = (*v + (error_ms as f64 * 0.5).clamp(-65.0, 65.0)).clamp(35.0, 280.0);
    }
}
struct PendingSeek {
    epoch: (u64, u64),
    issued: Instant,
    aim: u64,
    room_play: bool,
    starting: bool,
    saw_seeking: bool,
}
struct Syncer {
    last: Option<(u64, u64)>,
    accepted: Option<(u64, u64)>,
    applied: Option<(u64, u64)>,
    correction_epoch: Option<(u64, u64)>,
    fix: Instant,
    transition: Instant,
    rate: f64,
    rate_when: Instant,
    lead: SeekLead,
    pending: Option<PendingSeek>,
}
impl Syncer {
    fn new() -> Self {
        Self {
            last: None,
            accepted: None,
            applied: None,
            correction_epoch: None,
            fix: Instant::now() - Duration::from_secs(1),
            transition: Instant::now(),
            rate: 1.0,
            rate_when: Instant::now() - Duration::from_millis(RATE_RETRY_MS),
            lead: SeekLead::new(),
            pending: None,
        }
    }
    fn refresh_actual_rate(&mut self) {
        if let Some(actual) = gui::actual_rate() {
            self.rate = actual;
        }
    }
    fn apply_rate(&mut self, wanted: f64, now: Instant, immediate: bool) {
        self.refresh_actual_rate();
        if (self.rate - wanted).abs() > 0.012
            && (immediate
                || now.duration_since(self.rate_when) >= Duration::from_millis(RATE_RETRY_MS))
        {
            // Some MF engines reset speed after a successful SetPlaybackRate
            // when seek/Play completes. Recheck actual readback, not cached intent.
            if let Some(actual) = gui::rate(wanted) {
                self.rate = actual;
            }
            self.rate_when = now;
        }
    }
    fn adjust(&mut self, v: Option<&RoomSnapshot>, generation: u64) -> Result<(), String> {
        let now = Instant::now();
        let Some(v) = v.filter(|snapshot| snapshot.received.elapsed() <= Duration::from_secs(2))
        else {
            if playing() {
                play(false)?;
            }
            self.apply_rate(1.0, now, false);
            self.last = None;
            self.applied = None;
            self.correction_epoch = None;
            self.pending = None;
            return Ok(());
        };
        let epoch = (generation, v.rev);
        // Generation is connection-local; a new connection can establish its
        // own revision. Never accept a regression inside that generation.
        if self
            .accepted
            .is_some_and(|(g, r)| generation < g || (generation == g && v.rev < r))
        {
            return Ok(());
        }
        self.accepted = Some(epoch);
        let changed = self.last != Some(epoch);
        if changed {
            self.transition = now;
        }
        let target = v.target();
        let current = pos();
        let mut seeking = gui::seeking();
        if let Some(mut pending) = self.pending.take() {
            if seeking {
                pending.saw_seeking = true;
            }
            let elapsed = now.duration_since(pending.issued);
            if pending.epoch != epoch {
                // Superseded intent is not the new revision's correction.
                // Never overlap physical seeks, but release old metadata as
                // soon as Media Foundation reports that seeking has ended.
                // No lead training from a superseded landing.
                if seeking && elapsed < Duration::from_millis(1500) {
                    self.pending = Some(pending);
                }
            } else {
                let landed = !seeking
                    && (pending.saw_seeking || elapsed >= Duration::from_millis(80))
                    && current.abs_diff(pending.aim) <= 350;
                let timeout_release = !seeking && elapsed >= Duration::from_millis(500);
                if landed {
                    if pending.room_play
                        && v.play
                        && pending.aim < v.dur
                        && elapsed < Duration::from_millis(1200)
                    {
                        self.lead
                            .observe(pending.starting, target as i64 - current as i64);
                    }
                } else if !timeout_release && elapsed < Duration::from_millis(1500) {
                    self.pending = Some(pending);
                }
            }
        }
        if !v.play && playing() {
            play(false)?;
            self.apply_rate(1.0, now, true);
        }
        let delta = current.abs_diff(target);
        // A newly observed epoch may still be waiting for an older physical
        // seek. Consume its first-correction privilege only on issuance or
        // actual convergence, not on snapshot arrival.
        let unapplied = self.applied != Some(epoch);
        let first_correction_due = unapplied && self.correction_epoch != Some(epoch);
        let gap = if v.play {
            if first_correction_due {
                130
            } else {
                175
            }
        } else {
            80
        };
        let correction = delta > gap
            && !seeking
            && self.pending.is_none()
            && (first_correction_due || now.duration_since(self.fix) >= Duration::from_millis(650));
        if correction {
            let starting = !playing();
            let aim = if v.play {
                target
                    .saturating_add(self.lead.for_play(starting))
                    .min(v.dur)
            } else {
                target
            };
            self.apply_rate(1.0, now, true);
            seek(aim)?;
            self.fix = now;
            self.correction_epoch = Some(epoch);
            seeking = gui::seeking();
            self.pending = Some(PendingSeek {
                epoch,
                issued: now,
                aim,
                room_play: v.play,
                starting,
                saw_seeking: seeking,
            });
        }
        if v.play && !playing() && !seeking && self.pending.is_none() && target + 100 < v.dur {
            play(true)?;
        }
        if v.play && playing() && !seeking && self.pending.is_none() {
            let diff = v.target() as i64 - pos() as i64;
            let rate = if diff.unsigned_abs() < 45 {
                1.0
            } else {
                (1.0 + diff as f64 / 3000.0).clamp(RATE_MIN, RATE_MAX)
            };
            self.apply_rate(rate, now, false);
        } else {
            self.apply_rate(1.0, now, false);
        }
        if !gui::seeking()
            && self.pending.is_none()
            && playing() == v.play
            && pos().abs_diff(v.target()) <= gap
        {
            self.applied = Some(epoch);
        }
        self.last = Some(epoch);
        Ok(())
    }
}
#[cfg(test)]
mod seek_lead_tests {
    use super::*;
    #[test]
    fn bounded_seek_lead_learning() {
        let mut l = SeekLead::new();
        l.observe(false, 80);
        assert_eq!(l.for_play(false), 160);
        assert_eq!(l.for_play(true), 180);
        for _ in 0..9 {
            l.observe(false, 1000);
        }
        assert_eq!(l.for_play(false), 280);
        for _ in 0..12 {
            l.observe(true, -1000);
        }
        assert_eq!(l.for_play(true), 35);
    }
}
enum Action {
    Choose,
    Create,
    Join,
}
struct Loading {
    hashing: Receiver<Result<String, String>>,
    started: Instant,
    path: Source,
    hash: Option<String>,
    next: Action,
}
struct App {
    gui: Gui,
    loaded: Option<(Source, String, u64)>,
    loading: Option<Loading>,
    session: Option<Box<dyn RoomBackend>>,
    sync: Syncer,
    controls: HostControls,
    last_chat: Vec<ChatLine>,
    last_members: Vec<Member>,
    presence: presence::Presence,
    created_room: bool,
    room_scope: i32,
    join_draft: String,
    chat_reject: Option<ChatSendError>,
    auth: rave_auth::AuthController,
    auth_seq: u64,
    auth_pending: bool,
    auth_challenge_url: Option<String>,
    rave_list_rx: Option<Receiver<Result<Vec<rave_api::MeshSummary>, String>>>,
}
impl App {
    fn new(hidden: bool) -> Result<Self, String> {
        let store = if hidden {
            None
        } else {
            rave_auth::default_store_path()
        };
        let mut app = Self {
            gui: Gui::new(hidden)?,
            loaded: None,
            loading: None,
            session: None,
            sync: Syncer::new(),
            controls: HostControls::default(),
            last_chat: vec![],
            last_members: vec![],
            presence: presence::Presence::default(),
            created_room: false,
            room_scope: 0,
            join_draft: String::new(),
            chat_reject: None,
            auth: rave_auth::AuthController::new(store),
            auth_seq: 0,
            auth_pending: false,
            auth_challenge_url: None,
            rave_list_rx: None,
        };
        app.sync_auth();
        Ok(app)
    }
    fn sync_auth(&mut self) {
        let snap = self.auth.snapshot();
        if snap.seq == self.auth_seq {
            return;
        }
        self.auth_seq = snap.seq;
        self.auth_pending = matches!(
            snap.status,
            rave_auth::AuthStatus::Working(_)
                | rave_auth::AuthStatus::PendingEmail { .. }
                | rave_auth::AuthStatus::PendingBrowser { .. }
        );
        self.auth_challenge_url = match &snap.status {
            rave_auth::AuthStatus::Challenge(c) => Some(c.url.clone()),
            _ => None,
        };
        gui::auth_mode(
            snap.session.is_some(),
            self.auth_pending,
            self.auth_challenge_url.is_some(),
        );
        let pill = snap
            .session
            .as_ref()
            .map(|s| s.display_label())
            .unwrap_or_else(|| "Войти в Rave".into());
        self.gui.write(AUTH_OPEN, pill);
        if let Some(s) = &snap.session {
            let info = format!(
                "Пользователь: {}\nHandle: {}\nUser ID: {}\nПровайдер: {}\nEmail: {}\nСтрана: {}",
                s.name,
                s.handle.as_deref().unwrap_or("—"),
                s.user_id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "—".into()),
                s.provider,
                s.email.as_deref().unwrap_or("—"),
                s.country.as_deref().unwrap_or("—"),
            );
            self.gui.write(AUTH_INFO, info);
            let current_name = self.gui.read(NAME).to_string_lossy().into_owned();
            if current_name.trim().is_empty() || current_name.trim() == "Гость" {
                let candidate: String = s
                    .display_label()
                    .trim_start_matches('@')
                    .chars()
                    .take(24)
                    .collect();
                if text_ok(&candidate, 24) {
                    self.gui.write(NAME, candidate);
                }
            }
        } else {
            self.gui.write(AUTH_INFO, "");
        }
        if gui::page() == 4 {
            self.status(&snap.notice);
        }
    }
    fn status(&self, x: impl AsRef<OsStr>) {
        self.gui.write(STATUS, x);
    }
    fn can_leave_with(&self, confirm: impl FnOnce() -> bool) -> bool {
        let Some(session) = &self.session else {
            return true;
        };
        let v = session.view();
        if !self.gui.read(MESSAGE).is_empty() || v.pending_chat > 0 || v.unconfirmed_chat > 0 {
            confirm()
        } else {
            true
        }
    }
    fn close_room(&mut self) {
        self.session.take();
        self.sync = Syncer::new();
        self.controls = HostControls::default();
        self.chat_reject = None;
        self.gui.chat_feedback("", false);
        self.gui.write(MESSAGE, "");
        self.last_chat.clear();
        self.last_members.clear();
        self.presence = presence::Presence::default();
        self.created_room = false;
        self.room_scope = 0;
        self.gui.write(ACTIVITY, "");
        gui::room_context(0, false);
        self.gui.write(MEMBERS, "");
        self.gui.chat_update("", "");
        self.loaded = None;
        self.loading = None;
        gui::close();
        if playing() {
            let _ = play(false);
        }
        self.gui.screen(0);
        self.status("Вы вышли из комнаты");
    }
    fn setup_controls(&self) {
        let available = self.session.is_none() && self.loading.is_none();
        for id in [
            CREATE,
            JOIN,
            OPEN_OFFICIAL,
            BROWSE,
            INVITE,
            PATH,
            NAME,
            ADDRESS,
            MODE_PC,
            MODE_LAN,
            ADVANCED,
        ] {
            self.gui.enable(id, available);
        }
        self.gui.setup_loading(self.loading.is_some());
    }
    fn begin(&mut self, next: Action) -> Result<(), String> {
        if self.loading.is_some() {
            return Err("Дождитесь подготовки видео или вернитесь назад.".into());
        }
        if self.session.is_some() {
            return Err("Leave the current room before selecting media".into());
        }
        if (matches!(next, Action::Join) || gui::page() == 2)
            && invitation::classify(&self.gui.read(INVITE).to_string_lossy())
                != invitation::Kind::Own
        {
            return Err("Сначала вставьте действительное приглашение Rave-Rust.".into());
        }
        if !matches!(next, Action::Choose)
            && !text_ok(self.gui.read(NAME).to_string_lossy().trim(), 24)
        {
            return Err("Укажите имя: от 1 до 24 символов.".into());
        }
        let path = Source::parse(&self.gui.read(PATH))?;
        if !matches!(next, Action::Choose) {
            if let Some((p, _, _)) = &self.loaded {
                if p == &path && ready() {
                    return self.activate(next);
                }
            }
        }
        self.loaded = None;
        self.loading = None;
        path.open(false)?;
        self.gui.write(MUTE, "Выключить звук");
        self.gui.write(PATH, path.label());
        let (tx, rx) = mpsc::channel();
        let direct = path.direct();
        let p = path.clone();
        thread::spawn(move || {
            let _ = tx.send(p.id());
        });
        self.loading = Some(Loading {
            hashing: rx,
            started: Instant::now(),
            path,
            hash: None,
            next,
        });
        self.setup_controls();
        self.status(if direct {
            "Открываем разрешённую медиассылку…"
        } else {
            "Открываем видео и проверяем SHA-256…"
        });
        Ok(())
    }
    fn activate(&mut self, action: Action) -> Result<(), String> {
        let Some((source, media, dur)) = &self.loaded else {
            return Err("Choose a video first".into());
        };
        let media = media.clone();
        let dur = *dur;
        if matches!(action, Action::Choose) {
            self.status("Видео готово. Создайте комнату или войдите.");
            return Ok(());
        }
        let name = self.gui.read(NAME).to_string_lossy().trim().to_owned();
        if !text_ok(&name, 24) {
            return Err("Укажите имя: от 1 до 24 символов.".into());
        }
        let session = match action {
            Action::Create => {
                let (session, invitation) = LocalRoomBackend::create(
                    &self.gui.read(ADDRESS).to_string_lossy(),
                    name,
                    media,
                    dur,
                )?;
                self.gui.write(INVITE, invitation);
                session
            }
            Action::Join => {
                LocalRoomBackend::join(&self.gui.read(INVITE).to_string_lossy(), name, media, dur)?
            }
            _ => unreachable!(),
        };
        self.created_room = matches!(action, Action::Create);
        self.presence = presence::Presence::new(self.created_room);
        self.room_scope = Invite::parse(self.gui.read(INVITE).to_string_lossy().trim())
            .map(|invite| match invite.addr.ip() {
                ip if ip.is_loopback() => 1,
                std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => 2,
                std::net::IpAddr::V6(ip) if ip.is_unique_local() || ip.is_unicast_link_local() => 2,
                _ => 0,
            })
            .unwrap_or(0);
        self.gui.write(ACTIVITY, "");
        self.session = Some(Box::new(session));
        self.sync = Syncer::new();
        self.controls = HostControls::default();
        gui::ambient_source(source);
        self.gui.screen(3);
        gui::fit();
        self.status("Подключаемся…");
        Ok(())
    }
    fn load_tick(&mut self) -> Result<(), String> {
        let Some(x) = &mut self.loading else {
            return Ok(());
        };
        gui::check()?;
        if x.hash.is_none() {
            match x.hashing.try_recv() {
                Ok(result) => x.hash = Some(result?),
                Err(TryRecvError::Empty) => {}
                Err(_) => return Err("File hash interrupted".into()),
            }
        }
        if x.started.elapsed() > Duration::from_secs(30) && !ready() {
            return Err("Video not playable within 30 seconds".into());
        }
        if ready() && dur() > 0 && x.hash.is_some() {
            let x = self.loading.take().unwrap();
            gui::fit();
            if !x.path.direct() {
                let is_demo = env::current_exe()
                    .ok()
                    .and_then(|p| fs::canonicalize(p.with_file_name("watch-demo.mp4")).ok())
                    .zip(fs::canonicalize(x.path.label()).ok())
                    .is_some_and(|(demo, selected)| demo == selected);
                if !is_demo {
                    self.gui.write(RECENT, x.path.label());
                }
            }
            self.loaded = Some((x.path, x.hash.unwrap(), dur()));
            self.activate(x.next)?;
        }
        Ok(())
    }
    fn open_official_with(
        &self,
        launch: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.session.is_some() || self.loading.is_some() {
            return Err("Сначала завершите текущую операцию или выйдите из комнаты.".into());
        }
        handoff::open_with(&self.gui.read(INVITE).to_string_lossy(), launch)?;
        self.status("Запрос на открытие передан Windows. Проверьте Rave или браузер.");
        Ok(())
    }
    fn refresh_join(&mut self) {
        if gui::page() != 2 {
            return;
        }
        self.join_draft = self.gui.read(INVITE).to_string_lossy().into_owned();
        let kind = invitation::classify(&self.join_draft);
        gui::join_mode(kind);
        if self.loading.is_none() {
            self.status(match kind {
                invitation::Kind::Own if Invite::parse(&self.join_draft).is_ok_and(|i|i.addr.ip().is_loopback()) => "Приглашение только для ПК ведущего. Для второго ПК нужна комната в локальной сети.",
                invitation::Kind::Empty | invitation::Kind::Own | invitation::Kind::Official => "",
                invitation::Kind::Invalid => "Ссылка не распознана. Вставьте приглашение Rave-Rust или HTTPS-ссылку rave.link или rave.watch.",
            });
        }
    }
    fn copy_unconfirmed_with(&self, copy: impl FnOnce(&str) -> bool) -> bool {
        let Some(c) = &self.session else { return false };
        let entries = c.unconfirmed_chat_texts();
        if entries.is_empty() {
            return false;
        }
        let text = entries
            .into_iter()
            .map(|m| {
                format!(
                    "{}\r\n{}",
                    if m.may_have_delivered {
                        "[Возможно доставлено]"
                    } else {
                        "[Не отправлено]"
                    },
                    m.text
                )
            })
            .collect::<Vec<_>>()
            .join("\r\n\r\n");
        let ok = copy(&text);
        self.gui.write(
            CHAT_RECOVER,
            if ok {
                "Скопировано"
            } else {
                "Не скопировано"
            },
        );
        ok
    }
    fn command(&mut self, e: i32) -> Result<(), String> {
        if self.loading.is_some() && e != CANCEL {
            return Ok(());
        }
        match e {
            HOME_DROP => {
                self.gui.screen(1);
                self.status("Файл выбран. Укажите имя и создайте комнату.");
            }
            HOME_RECENT => {
                let path = std::path::PathBuf::from(self.gui.read(RECENT));
                if !path.is_file() {
                    self.gui.write(RECENT, "");
                    return Err("Файл больше не доступен. Выберите видео с компьютера.".into());
                }
                self.gui.write(PATH, path.as_os_str());
                self.gui.screen(1);
                self.status("");
            }
            LOCAL => {
                // The native file picker returns HOME_DROP only on success.
                // Cancelling the picker leaves both the page and prior source untouched.
                self.status("");
                gui::choose();
            }
            DIRECT_URL => {
                self.gui.screen(1);
                self.gui.write(PATH, "");
                gui::focus(PATH);
                self.status(
                    "Вставьте прямую HTTPS-ссылку на MP4, M4V или WMV, не страницу видеосервиса.",
                );
            }
            MODE_PC => {
                self.gui.write(ADDRESS, "127.0.0.1:39652");
                self.status("Комната будет доступна только на этом ПК.");
            }
            MODE_LAN => {
                if let Some(ip) = gui::lan_address() {
                    self.gui.write(ADDRESS, ip);
                    self.status(
                        "Локальная сеть выбрана. Подключите второй компьютер к той же сети.",
                    );
                } else {
                    self.gui.write(ADDRESS, "127.0.0.1:39652");
                    self.status(
                        "Не найден частный IPv4; подключите Wi-Fi или укажите LAN-адрес вручную.",
                    );
                }
            }
            HOME_JOIN => {
                self.gui.write(INVITE, &self.join_draft);
                self.gui.screen(2);
                self.refresh_join();
            }
            INVITE_CHANGED => self.refresh_join(),
            HOME_SAMPLE => {
                self.gui.screen(1);
                let f = env::current_exe()
                    .map_err(err)?
                    .with_file_name("watch-demo.mp4");
                self.gui.write(PATH, f.as_os_str());
                self.status("Выбран демонстрационный ролик");
            }
            CANCEL => {
                if gui::page() == 2 {
                    self.join_draft = self.gui.read(INVITE).to_string_lossy().into_owned();
                }
                if self.loading.is_some() || self.loaded.is_some() {
                    self.loading = None;
                    self.loaded = None;
                    gui::close();
                    self.setup_controls();
                }
                self.gui.screen(0);
                self.status("");
            }
            BROWSE => self.begin(Action::Choose)?,
            CREATE => self.begin(Action::Create)?,
            JOIN => self.begin(Action::Join)?,
            OPEN_OFFICIAL => self.open_official_with(gui::open_official)?,
            LEAVE => {
                if self.can_leave_with(gui::confirm_leave) {
                    self.close_room();
                }
            }
            PLAY | BACK | FWD | SEEK => {
                if let Some(room) = &self.session {
                    let view = room.view();
                    let event = match e {
                        BACK => Control::Back,
                        FWD => Control::Forward,
                        SEEK => Control::Seek(
                            self.gui
                                .seek_value()
                                .saturating_mul(view.snapshot.as_ref().map_or(dur(), |s| s.dur))
                                / 1000,
                        ),
                        _ => Control::Toggle,
                    };
                    let intent = self
                        .controls
                        .propose(&view, room.is_connected(), event, Instant::now())
                        .map_err(err)?;
                    room.set_playback(intent.pos, intent.play).map_err(err)?;
                    self.controls.queued(intent);
                }
            }
            MUTE => {
                let m = gui::toggle_mute();
                self.gui.write(
                    MUTE,
                    if m {
                        "Включить звук"
                    } else {
                        "Выключить звук"
                    },
                );
            }
            SEND => {
                let queued = gui::take_send_draft();
                let text = queued
                    .as_ref()
                    .map(|(draft, _)| draft.clone())
                    .unwrap_or_else(|| self.gui.read(MESSAGE));
                let s = text.to_string_lossy().trim().to_owned();
                let result = self
                    .session
                    .as_ref()
                    .ok_or(ChatSendError::NotConnected)
                    .and_then(|c| c.try_send_chat(s));
                match result {
                    Ok(()) => {
                        if let Some((_, revision)) = queued {
                            gui::clear_send_draft(revision);
                        } else {
                            self.gui.write(MESSAGE, "");
                        }
                        self.chat_reject = None;
                    }
                    Err(reason) => {
                        // No clear or rewrite, even if the UI Enable state raced
                        // with the network worker. The original draft stays put.
                        self.chat_reject = Some(reason);
                    }
                }
            }
            CHAT_RECOVER => {
                // Never auto-replay terminal text or claim its delivery.
                self.copy_unconfirmed_with(|text| self.gui.copy_text(text));
            }
            AUTH_OPEN => {
                self.gui.screen(4);
                let snap = self.auth.snapshot();
                self.status(snap.notice);
            }
            AUTH_EMAIL_BTN => {
                let email = self.gui.read(AUTH_EMAIL).to_string_lossy().into_owned();
                self.auth.start_email_login(&email)?;
                self.sync_auth();
            }
            AUTH_GOOGLE_BTN => {
                self.auth.start_browser_login("google", gui::open_official)?;
                self.sync_auth();
            }
            AUTH_FB_BTN => {
                self.auth.start_browser_login("facebook", gui::open_official)?;
                self.sync_auth();
            }
            AUTH_CANCEL_FLOW => {
                self.auth.cancel_pending();
                self.sync_auth();
            }
            AUTH_CHALLENGE_BTN => {
                if let Some(url) = &self.auth_challenge_url {
                    gui::open_official(url)?;
                    self.status("Открыта ссылка проверки. Пройдите её в браузере и нажмите «Проверить сессию».");
                }
            }
            AUTH_CHECK_BTN => {
                self.auth.verify_saved_in_background();
                self.sync_auth();
            }
            AUTH_LOGOUT_BTN => {
                self.auth.logout();
                self.sync_auth();
            }
            RAVE_LIST_BTN => {
                let Some(session) = self.auth.snapshot().session else {
                    return Err("Сначала войдите в аккаунт Rave.".into());
                };
                if self.rave_list_rx.is_some() {
                    return Ok(());
                }
                let api = rave_api::RaveApi::new(self.auth.client());
                let (tx, rx) = mpsc::channel();
                self.rave_list_rx = Some(rx);
                self.status("Загружаем список комнат Rave…");
                thread::spawn(move || {
                    let mut out = Vec::new();
                    let mut errs = Vec::new();
                    for kind in [
                        rave_api::MeshListKind::Invited,
                        rave_api::MeshListKind::Friends,
                        rave_api::MeshListKind::Public,
                    ] {
                        match api.list_meshes(&session, kind, 5) {
                            Ok(list) => {
                                for m in list {
                                    if !out.iter().any(|x: &rave_api::MeshSummary| x.id == m.id) {
                                        out.push(m);
                                    }
                                }
                            }
                            Err(e) => errs.push(e),
                        }
                    }
                    if out.is_empty() && !errs.is_empty() {
                        let _ = tx.send(Err(errs.join(" | ")));
                    } else {
                        let _ = tx.send(Ok(out));
                    }
                });
            }
            RAVE_JOIN_BTN => {
                if self.session.is_some() {
                    return Err("Сначала выйдите из текущей комнаты.".into());
                }
                let Some(session) = self.auth.snapshot().session else {
                    return Err("Сначала войдите в аккаунт Rave.".into());
                };
                let raw = self.gui.read(RAVE_ROOM_INPUT).to_string_lossy().into_owned();
                let mesh_id = rave_api::parse_mesh_id(&raw)
                    .ok_or_else(|| "Укажите UUID комнаты или ссылку rave://mesh/<uuid>.".to_string())?;
                let backend = rave_backend::RaveRoomBackend::connect(
                    self.auth.client(),
                    session,
                    mesh_id.clone(),
                )?;
                self.loaded = None;
                self.loading = None;
                gui::close();
                self.created_room = false;
                self.room_scope = 0;
                self.presence = presence::Presence::new(false);
                self.gui.write(INVITE, format!("rave://mesh/{mesh_id}"));
                self.gui.write(PATH, format!("Rave room {}", &mesh_id[..8]));
                self.gui.write(ACTIVITY, "");
                self.session = Some(Box::new(backend));
                self.sync = Syncer::new();
                self.controls = HostControls::default();
                self.gui.screen(3);
                self.status("Подключаемся к комнате Rave…");
            }
            _ => {}
        }
        Ok(())
    }
    fn tick(&mut self) -> Result<(), String> {
        self.sync_auth();
        if let Some(rx) = &self.rave_list_rx {
            match rx.try_recv() {
                Ok(Ok(list)) => {
                    self.rave_list_rx = None;
                    if list.is_empty() {
                        self.status("Активных комнат Rave (приглашения/друзья/публичные) не найдено.");
                    } else {
                        if self.gui.read(RAVE_ROOM_INPUT).to_string_lossy().trim().is_empty() {
                            self.gui.write(RAVE_ROOM_INPUT, &list[0].id);
                        }
                        let text = list
                            .iter()
                            .take(4)
                            .map(|m| m.short_label())
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.status(text);
                    }
                }
                Ok(Err(e)) => {
                    self.rave_list_rx = None;
                    self.status(format!("Ошибка списка комнат: {e}"));
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.rave_list_rx = None;
                }
            }
        }
        if self.loading.is_some() {
            if let Err(e) = self.load_tick() {
                self.loading = None;
                self.loaded = None;
                gui::close();
                self.setup_controls();
                self.status(format!("Не удалось открыть видео: {e}"));
                return Ok(());
            }
        }
        let mut active = false;
        let mut authority = false;
        let mut display_playing = None;
        let mut pending_seek = None;
        let mut chat_can_send = false;
        let mut chat_notice = String::new();
        let mut chat_recover = false;
        if let Some(c) = &self.session {
            let v = c.view();
            let connected = c.is_connected();
            active = connected && v.role.is_some();
            chat_can_send = active
                && v.chat_accepting
                && v.pending_chat < CHAT_CAPACITY
                && v.unconfirmed_chat == 0;
            chat_recover = v.unconfirmed_chat > 0;
            if chat_recover {
                chat_notice = format!("Не подтверждено: {}", v.unconfirmed_chat);
            } else if !active || !v.chat_accepting {
                if v.pending_chat > 0 {
                    chat_notice = format!("В очереди: {} · нет связи", v.pending_chat);
                } else if self.chat_reject.is_some() {
                    chat_notice = "Нет связи. Черновик сохранён".into();
                }
            } else if v.pending_chat >= CHAT_CAPACITY {
                chat_notice = format!("Очередь занята ({}/{})", v.pending_chat, CHAT_CAPACITY);
            } else if v.pending_chat > 0 {
                chat_notice = format!("Ожидают подтверждения: {}", v.pending_chat);
            } else if let Some(reason) = self.chat_reject {
                match reason {
                    ChatSendError::Full | ChatSendError::NotConnected => self.chat_reject = None,
                    ChatSendError::InvalidText => {
                        if text_ok(self.gui.read(MESSAGE).to_string_lossy().trim(), 180) {
                            self.chat_reject = None;
                        } else {
                            chat_notice = "Сообщение: 1–180 символов".into();
                        }
                    }
                    ChatSendError::SessionEnded | ChatSendError::TagExhausted => {
                        chat_notice = "Чат недоступен. Черновик сохранён".into()
                    }
                }
            }
            let now = Instant::now();
            if self.presence.update(&v, connected, now) {
                self.gui.write(ACTIVITY, self.presence.latest());
            }
            // Create returns a known guest link. A joined host credential must
            // not be exposed as a shareable guest invitation.
            gui::room_context(
                self.room_scope,
                active && (self.created_room || v.role == Some(RoomRole::Viewer)),
            );
            if let Some((_, desired_play)) = self.controls.display(&v, connected, now) {
                authority = true;
                display_playing = Some(desired_play);
                pending_seek = self.controls.pending_display(now);
            }
            let shown = match &v.status {
                RoomStatus::MediaMismatch => {
                    "Выбран другой видеоролик. Выйдите и выберите то же видео, что у ведущего."
                        .into()
                }
                RoomStatus::InvitationRejected => {
                    "Приглашение неверно. Выйдите и попросите новую ссылку.".into()
                }
                RoomStatus::CertificateMismatch => {
                    "Не совпал сертификат комнаты. Выйдите и проверьте приглашение у ведущего."
                        .into()
                }
                RoomStatus::WaitingForHost => "Ожидаем ведущего…".into(),
                RoomStatus::Reconnecting => "Переподключаемся…".into(),
                RoomStatus::Connecting => "Подключаемся…".into(),
                RoomStatus::Other(text) => text.clone(),
                RoomStatus::Connected if v.role == Some(RoomRole::Host) => "Ведущий".into(),
                RoomStatus::Connected if v.role == Some(RoomRole::Viewer) => "Зритель".into(),
                RoomStatus::Connected => "Подключаемся…".into(),
            };
            self.status(shown);
            gui::room_status(match &v.status {
                RoomStatus::MediaMismatch
                | RoomStatus::InvitationRejected
                | RoomStatus::CertificateMismatch => 2,
                RoomStatus::Other(_) => 2,
                RoomStatus::Connected if active => 1,
                RoomStatus::Reconnecting => 3,
                _ => 0,
            });
            if let Some(s) = &v.snapshot {
                if s.members != self.last_members {
                    let t = s
                        .members
                        .iter()
                        .map(|p| {
                            format!("{}  {}", if p.host { "[Host]" } else { "[Viewer]" }, p.name)
                        })
                        .collect::<Vec<_>>()
                        .join("\r\n");
                    self.gui.write(MEMBERS, t);
                    self.last_members = s.members.clone();
                }
                if s.chat != self.last_chat {
                    let t = s
                        .chat
                        .iter()
                        .map(|l| format!("{}: {}", l.name, l.text))
                        .collect::<Vec<_>>()
                        .join("\r\n\r\n");
                    let data = s
                        .chat
                        .iter()
                        .map(|l| format!("{}\u{1f}{}\u{1f}{}", l.id, l.name, l.text))
                        .collect::<Vec<_>>()
                        .join("\u{1e}");
                    self.gui.chat_update(&t, &data);
                    self.last_chat = s.chat.clone();
                }
            }
            if self.loaded.is_some() {
                self.sync.adjust(v.snapshot.as_deref(), v.generation)?;
            }
        }
        self.setup_controls();
        self.gui.seek_intent(pending_seek);
        self.gui.enable(LEAVE, self.session.is_some());
        for id in [PLAY, BACK, FWD, SEEK] {
            self.gui
                .enable(id, authority && active && self.loaded.is_some());
        }
        self.gui.chat_feedback(&chat_notice, chat_recover);
        self.gui.enable(SEND, chat_can_send);
        self.gui.write(
            PLAY,
            if display_playing.unwrap_or_else(|| self.loaded.is_some() && playing()) {
                "Пауза"
            } else {
                "Играть"
            },
        );
        let (p, d) = if self.loaded.is_some() {
            (pos(), dur())
        } else if let Some(snap) = self.session.as_ref().and_then(|s| s.view().snapshot) {
            (snap.target(), snap.dur)
        } else {
            (0, 0)
        };
        self.gui.progress(p, d);
        self.gui
            .write(TIME, format!("{}  /  {}", stamp(p), stamp(d)));
        Ok(())
    }
    fn run(&mut self) {
        loop {
            let cmd = self.gui.pump();
            if cmd < 0 {
                if self.can_leave_with(gui::confirm_leave) {
                    break;
                }
                gui::cancel_close();
                continue;
            }
            if cmd > 0 {
                if let Err(e) = self.command(cmd) {
                    self.status(e);
                }
            }
            if let Err(e) = self.tick() {
                self.close_room();
                self.status(e);
            }
            self.gui
                .wait(if self.session.is_some()
                    || self.loading.is_some()
                    || self.auth_pending
                    || self.rave_list_rx.is_some()
                {
                    45
                } else {
                    180
                });
        }
        self.close_room();
    }
}
fn stamp(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
fn serve(bind: &str, output: Option<&Path>, advertise: Option<&str>) -> Result<(), String> {
    let bind: SocketAddr = bind.parse().map_err(|_| "Use numeric IP:port")?;
    #[cfg(feature = "sync-bench")]
    if output.is_some() && bind.ip().is_loopback() && bench::rapid_profile() {
        bench::enable_commit_trace();
    }
    let mut s = server::start(bind)?;
    if let Some(x) = advertise {
        let addr: SocketAddr = x.parse().map_err(|_| "Invalid advertised endpoint")?;
        if addr.ip().is_unspecified() || addr.ip().is_multicast() || addr.port() == 0 {
            return Err("Invalid advertised endpoint".into());
        }
        s.host.addr = addr;
        s.guest.addr = addr;
    }
    if let Some(path) = output {
        fs::write(path, format!("{}\n{}\n", s.host.encode(), s.guest.encode())).map_err(err)?;
    } else {
        println!("Rave-Rust server\nHOST (private — do not share):\n{}\n\nGUEST invitation:\n{}\n\nPress Ctrl+C to stop.",s.host.encode(),s.guest.encode());
    }
    loop {
        thread::sleep(Duration::from_secs(1));
    }
}
fn automation(mode: &str, invfile: &Path, file: &Path) -> Result<(), String> {
    let pair = fs::read_to_string(invfile).map_err(err)?;
    let h = mode == "host";
    let line = pair
        .lines()
        .nth(if h { 0 } else { 1 })
        .ok_or("No invitation")?;
    let inv = Invite::parse(line)?;
    let path = Source::parse(file.as_os_str())?;
    let id = path.id()?;
    let g = Gui::new(true)?;
    g.screen(3);
    path.open(true)?;
    let init = Instant::now();
    while !ready() || dur() == 0 {
        g.pump();
        gui::check()?;
        if init.elapsed() > Duration::from_secs(12) {
            return Err("Media init timed out".into());
        }
        g.wait(30)
    }
    gui::fit();
    let c = LocalRoomBackend::join_typed(
        inv,
        if h {
            "SmokeHost".into()
        } else {
            "SmokeGuest".into()
        },
        id,
        dur(),
    );
    let mut sync = Syncer::new();
    let start = Instant::now();
    let mut demo = None;
    let mut stage = 0;
    let mut seen = 0u8;
    let mut reconnect = false;
    let mut latest_gen = 0;
    let mut original_id = None;
    let mut latency = 0u64;
    let mut samples = Vec::new();
    let mut chat_seen = false;
    let mut peers = false;
    let mut paused = false;
    let mut max_frames = 0i64;
    loop {
        g.pump();
        gui::check()?;
        max_frames = max_frames.max(gui::frames());
        if start.elapsed() > Duration::from_secs(26) {
            return Err(format!("Smoke timeout {mode}: stage={stage} states={seen:06b} generation={latest_gen} peers={peers} chat={chat_seen} paused={paused}"));
        }
        let v = c.view();
        sync.adjust(v.snapshot.as_deref(), v.generation)?;
        latest_gen = latest_gen.max(v.generation);
        if let Some(id) = v.id {
            if original_id.is_some_and(|old| old != id) {
                return Err("Participant ID changed across reconnect".into());
            }
            original_id = Some(id);
        }
        if let Some(role) = v.role {
            if (role == RoomRole::Host) != h {
                return Err("Room role changed".into());
            }
        }
        if v.generation >= 2 {
            reconnect = true;
        }
        if let Some(s) = &v.snapshot {
            latency = latency.max(s.rtt);
            if s.members.len() == 2 {
                peers = true;
                if demo.is_none() {
                    demo = Some(Instant::now());
                }
            }
            let exact_chat_count = s
                .chat
                .iter()
                .filter(|l| l.text == "Hello from guest")
                .count();
            if exact_chat_count > 1 {
                return Err("Duplicate chat message across reconnect".into());
            }
            if exact_chat_count == 1 {
                chat_seen = true;
            }
            if s.rev <= 5 {
                seen |= 1 << s.rev;
            }
            if h {
                if let Some(t) = demo {
                    let age = t.elapsed().as_millis();
                    let command = match stage {
                        0 if age > 200 => Some((0, true)),
                        1 if age > 1800 => Some((6000, true)),
                        2 if age > 3200 => Some((pos(), false)),
                        3 if age > 4600 => Some((pos(), true)),
                        4 if age > 6500 => Some((pos(), false)),
                        _ => None,
                    };
                    if let Some((position, play)) = command {
                        c.set_playback(position, play).map_err(err)?;
                        stage += 1;
                    }
                    if age > 9300 && stage == 5 && chat_seen && peers {
                        if max_frames <= 0 {
                            return Err("Host reported no rendered frames".into());
                        }
                        println!("PASS host: 5 commands, viewer chat, {} max rendered frames (may reset on seek)",max_frames);
                        return Ok(());
                    }
                }
            } else {
                if let Some(t) = demo {
                    let age = t.elapsed().as_millis();
                    if age > 600 && stage == 0 {
                        if c.set_playback(s.pos, !s.play) != Err(room::RoomCommandError::NotHost) {
                            return Err(
                                "Guest playback command was not rejected by the backend".into()
                            );
                        }
                        if !c.send_chat("Hello from guest".into()) {
                            return Err("Unable to queue chat".into());
                        }
                        stage = 1;
                    }
                    if mode == "guest" && age > 3400 && !reconnect && s.rev >= 3 {
                        c.reconnect_for_test()?;
                        reconnect = true;
                    }
                    if s.play
                        && sync.fix.elapsed() > Duration::from_millis(300)
                        && sync.transition.elapsed() > Duration::from_millis(600)
                        && !gui::seeking()
                    {
                        samples.push(pos().abs_diff(s.target()));
                    }
                    if s.rev >= 5 && !s.play && pos() > 6000 && pos().abs_diff(s.target()) < 180 {
                        paused = true;
                    }
                    if paused
                        && peers
                        && chat_seen
                        && v.pending_chat == 0
                        && latest_gen >= 2
                        && samples.len() >= 10
                    {
                        samples.sort();
                        let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
                        if max_frames <= 0 {
                            return Err("Guest reported no rendered frames".into());
                        }
                        println!("PASS guest: SHA-256, TLS room, chat, reconnect generation={latest_gen}, stable ID, RTT max={latency}ms, observed_revision_mask={seen:06b}, final pause at {} ms; legacy filtered steady samples={} p95={} ms; rendered frames={}",pos(),samples.len(),p95,max_frames);
                        return Ok(());
                    }
                }
            }
        }
        g.wait(35);
    }
}
fn verify_security(invfile: &Path, file: &Path) -> Result<(), String> {
    let pair = fs::read_to_string(invfile).map_err(err)?;
    let g = Invite::parse(pair.lines().nth(1).ok_or("Missing guest invite")?)?;
    let h = Source::parse(file.as_os_str())?.id()?;
    for (mut i, media, expect, label) in [
        (
            g.clone(),
            "0".repeat(64),
            RoomStatus::MediaMismatch,
            "Video differs",
        ),
        (
            g.clone(),
            h.clone(),
            RoomStatus::InvitationRejected,
            "Invalid invitation",
        ),
        (
            g.clone(),
            h,
            RoomStatus::CertificateMismatch,
            "Invitation certificate mismatch",
        ),
    ] {
        if expect == RoomStatus::CertificateMismatch {
            i.pin[0] ^= 1;
        }
        if expect == RoomStatus::InvitationRejected {
            i.token = protocol::secret();
        }
        let c = LocalRoomBackend::join_typed(i, "Probe".into(), media, 12000);
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let status = c.view().status;
            if status == expect {
                println!("PASS {label}");
                break;
            }
            if Instant::now() > until {
                return Err(format!("Security probe: unexpected {status:?}"));
            }
            thread::sleep(Duration::from_millis(50))
        }
    }
    Ok(())
}
fn register_rave_protocol() -> Result<(), String> {
    let exe = env::current_exe().map_err(err)?;
    let exe_str = exe.to_string_lossy();
    let cmd_val = format!("\"{exe_str}\" \"%1\"");
    let icon_val = format!("\"{exe_str}\",0");
    let calls: &[(&[&str], &str)] = &[
        (
            &["add", r"HKCU\Software\Classes\rave", "/ve", "/d", "URL:Rave Protocol", "/f"],
            "root",
        ),
        (
            &["add", r"HKCU\Software\Classes\rave", "/v", "URL Protocol", "/d", "", "/f"],
            "protocol",
        ),
        (
            &["add", r"HKCU\Software\Classes\rave\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            "icon",
        ),
        (
            &["add", r"HKCU\Software\Classes\rave\shell\open\command", "/ve", "/d", &cmd_val, "/f"],
            "command",
        ),
    ];
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    for (args, label) in calls {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(*args);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let status = cmd
            .status()
            .map_err(|e| format!("reg {label}: {e}"))?;
        if !status.success() {
            return Err(format!("reg {label} failed with {status}"));
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().collect();
    match args.get(1).and_then(|x| x.to_str()) {
        None => return rave_ui::run(),
        Some("--register-protocol") => {
            register_rave_protocol()?;
            println!("Registered rave:// protocol handler for current user.");
            return Ok(());
        }
        Some(s) if s.starts_with("rave://") || s.starts_with("RAVE://") => {
            return rave_ui::run_with_link(Some(s.to_owned()));
        }
        Some("--legacy-ui") => App::new(false)?.run(),
        Some("--review") if args.len() == 4 || args.len() == 6 => {
            let size = if args.len() == 6 {
                (
                    args[4].to_string_lossy().parse().map_err(err)?,
                    args[5].to_string_lossy().parse().map_err(err)?,
                )
            } else {
                (1120, 650)
            };
            return review(Path::new(&args[2]), Path::new(&args[3]), size);
        }
        Some("--ambient-smoke") if args.len() == 4 => {
            return ambient_smoke(Path::new(&args[2]), Path::new(&args[3]));
        }
        Some("--review-guest") if args.len() == 6 => {
            let size = (
                args[4].to_string_lossy().parse().map_err(err)?,
                args[5].to_string_lossy().parse().map_err(err)?,
            );
            return review_guest(Path::new(&args[2]), Path::new(&args[3]), size);
        }
        Some("--type-smoke") if args.len() == 3 => {
            let gui = Gui::new(true)?;
            let expected = match args[2].to_str() {
                Some("golos") => 1,
                Some("fallback") => 0,
                _ => return Err("Expected golos or fallback".into()),
            };
            let actual = gui::type_metric(0);
            let edit = gui::type_metric(1);
            let line = gui::type_metric(2);
            if actual != expected || edit != 1 || !(14..=30).contains(&line) {
                return Err(format!(
                    "Typeface probe failed: selected={actual}, edit={edit}, line={line}"
                ));
            }
            for (width, height) in [(730, 520), (1120, 650)] {
                gui::resize(width, height);
                gui.screen(1);
                if gui::type_metric(3) != 1 {
                    return Err("Visible field padding is not routed to native EDIT".into());
                }
            }
            println!("PASS typography selected={actual} native_edit={edit} line_height={line}; full-field hit routes");
            return Ok(());
        }
        Some("--ui-smoke") if args.len() == 3 => return ui_smoke(Path::new(&args[2])),
        Some("--backend-smoke") if args.len() == 2 => return backend_smoke(),
        Some("--chat-smoke") if args.len() == 2 => {
            chat_gui_smoke()?;
            return chat_network_smoke();
        }
        Some("--test-media") if args.len() == 4 => {
            return netlab::media(
                args[2].to_string_lossy().parse().map_err(err)?,
                Path::new(&args[3]),
            )
            .map_err(err)
        }
        Some("--test-proxy") if args.len() == 7 => {
            return netlab::proxy(
                args[2].to_string_lossy().parse().map_err(err)?,
                args[3].to_string_lossy().parse().map_err(err)?,
                args[4].to_string_lossy().parse().map_err(err)?,
                args[5].to_string_lossy().parse().map_err(err)?,
                args[6].to_string_lossy().parse().map_err(err)?,
            )
            .map_err(err)
        }
        Some("--server") if args.len() == 3 => {
            return serve(&args[2].to_string_lossy(), None, None)
        }
        Some("--server") if args.len() == 4 => {
            return serve(
                &args[2].to_string_lossy(),
                None,
                Some(&args[3].to_string_lossy()),
            )
        }
        Some("--test-server") if args.len() == 4 => {
            return serve(&args[2].to_string_lossy(), Some(Path::new(&args[3])), None)
        }
        #[cfg(feature = "sync-bench")]
        Some("--bench-session") if args.len() == 7 => {
            return bench::session(
                &args[2].to_string_lossy(),
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                &args[6].to_string_lossy(),
            )
        }
        Some("--automation") if args.len() == 5 => {
            return automation(
                &args[2].to_string_lossy(),
                Path::new(&args[3]),
                Path::new(&args[4]),
            )
        }
        Some("--security") if args.len() == 4 => {
            return verify_security(Path::new(&args[2]), Path::new(&args[3]))
        }
        _ => return Err("Usage: Rave-Rust.exe [--server IP:port [advertised_IP:port]]".into()),
    }
    Ok(())
}
#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console_if_cli() {
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
        fn GetStdHandle(nStdHandle: u32) -> isize;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    let mut args = env::args_os();
    let _ = args.next();
    let first = args.next();
    let is_cli = match first.as_ref().and_then(|x| x.to_str()) {
        None => false,
        Some(s) if s.starts_with("rave://") || s.starts_with("RAVE://") => false,
        Some(_) => true,
    };
    if is_cli {
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == -1 {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}

fn main() {
    #[cfg(all(windows, not(debug_assertions)))]
    attach_parent_console_if_cli();
    if let Err(e) = run() {
        let _ = writeln!(std::io::stderr(), "{e}");
        std::process::exit(1)
    }
}

/// Ordinary native button events sent back-to-back, before any deliberate
/// decoder or poll wait. Assert committed authoritative state, not UI labels.
fn rapid_ui_controls(app: &mut App) -> Result<(), String> {
    fn snapshot(app: &App) -> Result<(u64, u64, u64, bool), String> {
        let s = app
            .session
            .as_ref()
            .and_then(|r| r.view().snapshot)
            .ok_or("Missing rapid UI room snapshot")?;
        Ok((s.rev, s.pos, s.dur, s.play))
    }
    fn pair(app: &mut App, id: i32, expected_rev: u64) -> Result<(u64, u64, u64, bool), String> {
        for _ in 0..2 {
            gui::click(id);
            if app.gui.pump() != id {
                return Err(format!("Rapid UI button event {id} lost"));
            }
            app.command(id)?;
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let e = app.gui.pump();
            if e < 0 {
                return Err("Rapid UI closed".into());
            }
            if e > 0 {
                app.command(e)?;
            }
            app.tick()?;
            let s = snapshot(app)?;
            if s.0 == expected_rev {
                return Ok(s);
            }
            if s.0 > expected_rev || Instant::now() > deadline {
                return Err(format!(
                    "Rapid UI expected revision {expected_rev}, got {}",
                    s.0
                ));
            }
            app.gui.wait(15);
        }
    }
    let initial = snapshot(app)?;
    let paused = pair(app, PLAY, initial.0 + 2)?;
    if paused.3 || paused.1 > 1000 {
        return Err("Two rapid toggles did not commit a paused timeline".into());
    }
    let forward = pair(app, FWD, paused.0 + 2)?;
    if forward.3 || forward.1 != paused.1.saturating_add(20_000).min(paused.2) {
        return Err("Two rapid forward controls did not accumulate".into());
    }
    let back = pair(app, BACK, forward.0 + 2)?;
    if back.3 || back.1 != forward.1.saturating_sub(20_000) {
        return Err("Two rapid back controls did not accumulate".into());
    }
    println!(
        "PASS rapid real UI double toggle and repeated relative seeks; six committed revisions"
    );
    Ok(())
}

fn ui_smoke(file: &Path) -> Result<(), String> {
    let mut app = App::new(true)?;
    if ![LOCAL, DIRECT_URL, HOME_JOIN, HOME_SAMPLE]
        .iter()
        .all(|id| gui::shown(*id))
        || gui::shown(HOME_RECENT)
        || gui::shown(CREATE)
        || gui::page() != 0
        || app.loading.is_some()
        || app.session.is_some()
        || ready()
    {
        return Err(
            "First run must show only real source routes, without a selected demo or decoder"
                .into(),
        );
    }
    if gui::test_form_tab(LOCAL, false) != DIRECT_URL
        || gui::test_form_tab(DIRECT_URL, false) != HOME_JOIN
    {
        return Err("Start source route tab order failed".into());
    }
    gui::test_motion_mode(0);
    gui::test_hover(HOME_SAMPLE);
    if gui::motion_active() {
        return Err("Reduced-motion test started an animation timer".into());
    }
    gui::test_hover(0);
    gui::test_motion_mode(-1);
    let absolute = fs::canonicalize(file).map_err(err)?;
    // Strip Win32 long-path prefix only for our synthetic local drop fixture.
    let fixture = absolute
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    if gui::test_drop(Path::new(&fixture), 2) || !gui::test_drop(Path::new(&fixture), 1) {
        return Err("Local single-file drop validation failed".into());
    }
    if app.gui.pump() != HOME_DROP {
        return Err("Drop did not queue create-form action".into());
    }
    app.command(HOME_DROP)?;
    if gui::test_form_tab(PATH, false) != BROWSE
        || gui::test_form_tab(BROWSE, false) != NAME
        || gui::test_form_tab(NAME, false) != MODE_PC
        || gui::test_form_tab(CREATE, true) != 124
    {
        return Err("Create form visual tab order failed".into());
    }
    if app.session.is_some() || app.loaded.is_some() || app.loading.is_some() {
        return Err("File drop automatically started media or room".into());
    }
    app.command(CANCEL)?;
    app.gui.write(RECENT, &fixture);
    if !gui::shown(HOME_RECENT) {
        return Err("An actual available local recent must appear".into());
    }
    gui::click(HOME_RECENT);
    if app.gui.pump() != HOME_RECENT {
        return Err("Recent action did not queue".into());
    }
    app.command(HOME_RECENT)?;
    if gui::page() != 1 || app.gui.read(PATH).to_string_lossy() != fixture || app.loaded.is_some() {
        return Err("Recent must prefill the exact source without decoder".into());
    }
    app.command(CANCEL)?;
    app.gui.write(RECENT, "");
    if gui::shown(HOME_RECENT) || !gui::shown(HOME_JOIN) {
        return Err("Empty start pretended to have a history".into());
    }
    gui::click(DIRECT_URL);
    if app.gui.pump() != DIRECT_URL {
        return Err("Direct URL action not queued".into());
    }
    app.command(DIRECT_URL)?;
    if gui::page() != 1 || !app.gui.read(PATH).is_empty() {
        return Err("New URL reused previous file".into());
    }
    app.command(CANCEL)?;
    println!("PASS task-first start, actual recent, exact chosen source, cleared new URL");
    gui::click(HOME_JOIN);
    let e = app.gui.pump();
    if e != HOME_JOIN {
        return Err("Native lobby Join event failed".into());
    }
    app.command(e)?;
    if gui::shown(OPEN_OFFICIAL) || gui::shown(PATH) || gui::shown(NAME) {
        return Err("Empty invite must not show media/name/launch".into());
    }
    for host in ["rave.watch", "rave.link"] {
        for invalid in [
            format!("https://{host}.evil.example/test"),
            format!("https://{host}/__/auth/handler/"),
        ] {
            app.gui.write(INVITE, &invalid);
            if app.gui.pump() != INVITE_CHANGED {
                return Err("Missing invite change event".into());
            }
            app.command(INVITE_CHANGED)?;
            if gui::shown(OPEN_OFFICIAL)
                || gui::shown(JOIN)
                || app.begin(Action::Join).is_ok()
                || app.loading.is_some()
            {
                return Err("Invalid invite routed to media or action".into());
            }
            app.open_official_with(|_| panic!("Invalid invite reached opener"))
                .expect_err("Invalid invite accepted by opener");
        }
        let sample = format!("https://{host}/example-not-a-real-room?test=a%2Fb");
        app.gui.write(INVITE, &sample);
        if app.gui.pump() != INVITE_CHANGED {
            return Err("Missing official invite change".into());
        }
        app.command(INVITE_CHANGED)?;
        if !gui::shown(OPEN_OFFICIAL) || gui::shown(NAME) || gui::shown(PATH) || gui::shown(JOIN) {
            return Err("Official invitation must show only external action".into());
        }
        gui::click(OPEN_OFFICIAL);
        if app.gui.pump() != OPEN_OFFICIAL {
            return Err("Official handoff button event failed".into());
        }
        let mut called = 0;
        app.open_official_with(|url| {
            if url != sample {
                return Err("Official invitation not forwarded unchanged".into());
            }
            called += 1;
            Ok(())
        })?;
        if called != 1 || app.session.is_some() || app.loaded.is_some() || app.loading.is_some() {
            return Err("Official handoff must not create a native room or load media".into());
        }
    }
    let own = Invite {
        addr: "127.0.0.1:39652".parse().unwrap(),
        token: "0".repeat(48),
        pin: [0; 32],
    }
    .encode();
    app.gui.write(INVITE, &own);
    if app.gui.pump() != INVITE_CHANGED {
        return Err("Missing own invite change".into());
    }
    app.command(INVITE_CHANGED)?;
    if !gui::shown(JOIN) || !gui::shown(NAME) || !gui::shown(PATH) || gui::shown(OPEN_OFFICIAL) {
        return Err("Own invitation must reveal media and name".into());
    }
    gui::click(CANCEL);
    if app.gui.pump() != CANCEL {
        return Err("Official handoff form Back event failed".into());
    }
    app.command(CANCEL)?;
    gui::click(HOME_JOIN);
    if app.gui.pump() != HOME_JOIN {
        return Err("Join event failed after Back".into());
    }
    app.command(HOME_JOIN)?;
    if app.gui.read(INVITE).to_string_lossy() != own {
        return Err("Invitation draft lost on Back".into());
    }
    // Drain optional coalesced programmatic EN_CHANGE before clicking Back.
    while app.gui.pump() == INVITE_CHANGED {
        app.command(INVITE_CHANGED)?;
    }
    app.command(CANCEL)?;
    println!("PASS join-first empty/invalid/official/own routing, draft, explicit fake handoff");
    if !gui::shown(AUTH_OPEN) {
        return Err("Home screen must show native Rave account button".into());
    }
    gui::click(AUTH_OPEN);
    if app.gui.pump() != AUTH_OPEN {
        return Err("Auth screen button event failed".into());
    }
    app.command(AUTH_OPEN)?;
    if gui::page() != 4
        || !gui::shown(AUTH_EMAIL)
        || !gui::shown(AUTH_EMAIL_BTN)
        || !gui::shown(AUTH_GOOGLE_BTN)
        || !gui::shown(AUTH_FB_BTN)
    {
        return Err("Native Rave auth screen controls missing".into());
    }
    app.command(CANCEL)?;
    if gui::page() != 0 {
        return Err("Auth screen Cancel did not return home".into());
    }
    println!("PASS native Rave login UI navigation");
    gui::click(HOME_SAMPLE);
    let e = app.gui.pump();
    if e != HOME_SAMPLE {
        return Err("Explicit secondary demo action failed".into());
    }
    app.command(e)?;
    gui::click(MODE_LAN);
    if app.gui.pump() != MODE_LAN {
        return Err("LAN mode event failed".into());
    }
    app.command(MODE_LAN)?;
    let detected = gui::lan_address().is_some();
    gui::click(MODE_PC);
    if app.gui.pump() != MODE_PC {
        return Err("PC mode event failed".into());
    }
    app.command(MODE_PC)?;
    if app.gui.read(ADDRESS).to_string_lossy() != "127.0.0.1:39652" {
        return Err("Local mode did not restore loopback".into());
    }
    println!("PASS network chooser; LAN candidate detected={detected} (not bound)");
    app.gui.write(PATH, file.as_os_str());
    app.gui.write(NAME, "");
    if app.begin(Action::Create).is_ok() || app.loading.is_some() {
        return Err("Empty name opened the media".into());
    }
    app.gui.write(NAME, "UI smoke");
    app.gui.write(ADDRESS, "127.0.0.1:0");
    gui::click(CREATE);
    if app.gui.pump() != CREATE {
        return Err("Create event missing".into());
    }
    app.command(CREATE)?;
    if app.loading.is_none()
        || [
            NAME, PATH, ADDRESS, MODE_PC, MODE_LAN, ADVANCED, CREATE, BROWSE,
        ]
        .iter()
        .any(|id| app.gui.enabled(*id))
        || !app.gui.enabled(CANCEL)
    {
        return Err("Setup inputs were not frozen while preparing media".into());
    }
    println!("PASS setup early name validation and loading input freeze");
    let mut step = 0;
    let since = Instant::now();
    loop {
        let e = app.gui.pump();
        if e < 0 {
            return Err("UI closed unexpectedly".into());
        }
        if e > 0 {
            app.command(e)?;
        }
        app.tick()?;
        if since.elapsed() > Duration::from_secs(14) {
            return Err(format!(
                "UI timeout at phase {step}: {:?}",
                app.gui.read(STATUS)
            ));
        }
        if step == 0 {
            if app.gui.read(MEMBERS).to_string_lossy().contains("UI smoke")
                && Invite::parse(&app.gui.read(INVITE).to_string_lossy()).is_ok()
            {
                let own_invite = app.gui.read(INVITE);
                app.gui.write(INVITE, "");
                gui::click(COPY);
                if !app
                    .gui
                    .read(COPY)
                    .to_string_lossy()
                    .contains("Не скопировано")
                {
                    return Err("Empty invite incorrectly reported clipboard success".into());
                }
                app.gui.write(INVITE, own_invite);
                if [BACK, FWD, SEND]
                    .iter()
                    .any(|id| app.gui.read(*id).is_empty())
                {
                    return Err("Icon-only control lacks a native accessible name".into());
                }
                let mut rows: Vec<String> = (1..=20)
                    .map(|i| format!("{i}\u{1f}Тест\u{1f}{}", "Длинная строка ".repeat(11)))
                    .collect();
                app.gui
                    .chat_update("Synthetic chat layout test", &rows.join("\u{1e}"));
                if gui::chat_metric(0) <= gui::chat_metric(1) {
                    return Err("Long wrapped chat did not overflow viewport".into());
                }
                let bottom = gui::chat_metric(2);
                gui::test_chat_wheel(false, 120);
                if gui::chat_metric(2) != bottom {
                    return Err("Wheel outside sidebar moved chat".into());
                }
                gui::test_chat_wheel(true, 120);
                let anchor = gui::chat_metric(2);
                if anchor >= bottom {
                    return Err("Wheel inside sidebar did not scroll up".into());
                }
                rows.push("21\u{1f}Тест\u{1f}Новое сообщение".into());
                app.gui
                    .chat_update("Synthetic chat layout test", &rows.join("\u{1e}"));
                if gui::chat_metric(2) != anchor || gui::chat_metric(3) == 0 {
                    return Err(
                        "Incoming message moved scrolled reader or lost unread indicator".into(),
                    );
                }
                app.gui.chat_update("", "");
                gui::click(MEMBER_TOGGLE);
                app.gui.chat_update("test", "31\u{1f}guest\u{1f}message");
                if gui::chat_metric(3) == 0 {
                    return Err("Unread missing on participants tab".into());
                }
                gui::click(CHAT_TAB);
                if gui::chat_metric(3) != 0 {
                    return Err("Visible chat did not mark read".into());
                }
                app.gui.chat_update("", "");
                app.gui.test_seek_queue(275);
                app.gui.test_seek_queue(825);
                for expected in [275, 825] {
                    if app.gui.pump() != SEEK || app.gui.seek_value() != expected {
                        return Err("Distinct queued seek intent lost its target".into());
                    }
                }
                println!("PASS independent queued seek values and participants unread state");
                verify_aspect()?;
                let before = gui::video_metric(0);
                gui::click(CHAT_VIS);
                if gui::shown(MESSAGE) || gui::video_metric(0) <= before {
                    return Err("Chat hide did not expand the player".into());
                }
                verify_aspect()?;
                gui::click(CHAT_VIS);
                if !gui::shown(MESSAGE) || gui::video_metric(0) != before {
                    return Err("Chat show did not restore the sidebar".into());
                }
                verify_aspect()?;
                let preview = gui::test_seek_hover(500);
                if preview.abs_diff(gui::dur() / 2) > 100 || app.gui.pump() == SEEK {
                    return Err("Seek hover advanced playback or returned wrong time".into());
                }
                let restored_rate =
                    gui::rate(1.0).ok_or("Media Foundation rejected its default playback rate")?;
                if (restored_rate - 1.0).abs() > 0.01 {
                    return Err("Unexpected default rate readback".into());
                }
                let volume = gui::test_volume(65);
                if volume.abs_diff(65) > 3 {
                    return Err(format!("Local Media Foundation volume not set: {volume}"));
                }
                rapid_ui_controls(&mut app)?;
                gui::click(PLAY);
                step = 1;
            }
        } else if step == 1 && gui::playing() && gui::pos() > 250 {
            gui::click(MUTE);
            step = 2;
        } else if step == 2 && app.gui.read(MUTE).to_string_lossy().contains("Включить") {
            gui::click(FULL);
            if !gui::is_full() {
                return Err("Fullscreen button failed".into());
            }
            verify_aspect()?;
            gui::click(FULL);
            if gui::is_full() {
                return Err("Fullscreen exit failed".into());
            }
            gui::click(LEAVE);
            step = 3;
        } else if step == 3 && app.session.is_none() && app.gui.read(MEMBERS).is_empty() {
            println!("PASS GUI event path: task-first start, native create, member, Play, mute, fullscreen and exit, Leave");
            return Ok(());
        }
        app.gui.wait(35)
    }
}

fn review(file: &Path, folder: &Path, size: (i32, i32)) -> Result<(), String> {
    let mut app = App::new(false)?;
    gui::resize(size.0, size.1);
    app.gui.write(NAME, "Саша");
    app.gui.pump();
    app.gui.wait(150);
    app.gui.pump();
    app.gui.capture(&folder.join("lobby.png"))?;
    gui::test_motion_mode(1);
    gui::test_hover(HOME_SAMPLE);
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(55) {
        app.gui.wait(16);
        app.gui.pump();
    }
    app.gui.capture(&folder.join("lobby-hover-normal.png"))?;
    // PrintWindow/PNG encoding can consume wall time without the message pump.
    // Give any queued WM_TIMER a chance to settle before asserting its shutdown.
    app.gui.pump();
    let settle = Instant::now();
    while gui::motion_active() && settle.elapsed() < Duration::from_millis(400) {
        app.gui.wait(16);
        app.gui.pump();
    }
    if gui::motion_active() {
        return Err("Motion timer did not settle".into());
    }
    app.gui.capture(&folder.join("lobby-hover-settled.png"))?;
    gui::test_motion_mode(0);
    gui::test_hover(HOME_SAMPLE);
    app.gui.pump();
    if gui::motion_active() {
        return Err("Reduced-motion animated unexpectedly".into());
    }
    app.gui.capture(&folder.join("lobby-hover-reduced.png"))?;
    gui::test_hover(0);
    // Force only this test window's semantic branch, never change Windows settings.
    gui::test_contrast(1);
    gui::test_motion_mode(1);
    gui::test_hover(HOME_SAMPLE);
    if gui::motion_active() {
        return Err("High contrast started motion".into());
    }
    app.gui.pump();
    app.gui
        .capture(&folder.join("lobby-contrast-system-palette.png"))?;
    gui::test_contrast(-1);
    gui::test_motion_mode(1);
    gui::test_hover(HOME_SAMPLE);
    gui::test_suspend_motion();
    if gui::motion_active() {
        return Err("Minimize lifecycle left animation running".into());
    }
    gui::test_hover(0);
    gui::test_motion_mode(-1);
    // Demonstrate the real library with a successfully opened, authorized
    // silent local fixture; this is not fabricated recent content.
    let recent = file.with_file_name("test-pattern.mp4");
    if recent.is_file() {
        app.gui.screen(1);
        app.gui.write(PATH, recent.as_os_str());
        app.begin(Action::Choose)?;
        let since = Instant::now();
        while app.loading.is_some() {
            app.tick()?;
            if since.elapsed() > Duration::from_secs(8) {
                return Err("Recent fixture prepare timeout".into());
            }
            app.gui.wait(25);
            app.gui.pump();
        }
        if app.loaded.is_none() {
            return Err("Recent fixture could not be loaded".into());
        }
        app.command(CANCEL)?;
        if ready() || app.loaded.is_some() || !gui::shown(HOME_RECENT) {
            return Err(
                "Cancel after choosing must release decoder and reveal actual recent".into(),
            );
        }
        app.gui.capture(&folder.join("lobby-recent.png"))?;
        gui::click(HOME_RECENT);
        if app.gui.pump() != HOME_RECENT {
            return Err("Recent action missing".into());
        }
        app.command(HOME_RECENT)?;
        app.gui.capture(&folder.join("lobby-selected.png"))?;
        app.command(CANCEL)?;
        app.gui.write(RECENT, "");
        println!("PASS successful local recent and decoder release");
    }
    app.command(HOME_JOIN)?;
    app.gui.pump();
    app.gui.capture(&folder.join("join-empty.png"))?;
    app.gui
        .write(INVITE, "https://rave.watch/example-not-a-real-room");
    app.refresh_join();
    app.gui.pump();
    app.gui.capture(&folder.join("join-official.png"))?;
    app.gui
        .write(INVITE, "https://rave.link/example-not-a-real-room");
    app.refresh_join();
    app.gui.pump();
    app.gui.capture(&folder.join("join-official-link.png"))?;
    let demo_invite = Invite {
        addr: "127.0.0.1:39652".parse().unwrap(),
        token: "0".repeat(48),
        pin: [0; 32],
    }
    .encode();
    app.gui.write(INVITE, demo_invite);
    app.refresh_join();
    app.gui.write(PATH, file.as_os_str());
    app.gui.pump();
    app.gui.capture(&folder.join("join-own.png"))?;
    if gui::test_form_tab(INVITE, false) != NAME
        || gui::test_form_tab(NAME, false) != PATH
        || gui::test_form_tab(BROWSE, false) != JOIN
        || gui::test_form_tab(JOIN, true) != BROWSE
    {
        return Err("Join form visual tab order failed".into());
    }
    app.command(CANCEL)?;
    app.gui.screen(1);
    app.gui.write(PATH, file.as_os_str());
    app.gui.write(ADDRESS, "127.0.0.1:0");
    app.gui.pump();
    app.gui.wait(100);
    app.gui.pump();
    app.gui.capture(&folder.join("create-room.png"))?;
    app.gui.capture(&folder.join("source-selected.png"))?;
    gui::click(ADVANCED);
    app.gui.pump();
    app.command(MODE_PC)?;
    app.gui.write(ADDRESS, "127.0.0.1:0");
    app.gui.capture(&folder.join("create-advanced.png"))?;
    gui::click(ADVANCED);
    app.gui.pump();
    gui::click(CREATE);
    // A separate native guest process, both real TLS clients, same silent
    // selected video. The short-lived loopback invitation travels over stdin,
    // never on the command line, in screenshots, or in a saved log.
    struct Guest(std::process::Child);
    impl Drop for Guest {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }
    let start = Instant::now();
    let mut guest: Option<Guest> = None;
    let mut sent = false;
    let mut sought = false;
    let mut captured = false;
    let mut long_sent = false;
    loop {
        let e = app.gui.pump();
        if e < 0 {
            return Err("Review window closed".into());
        }
        if e > 0 {
            app.command(e)?;
        }
        app.tick()?;
        if start.elapsed() > Duration::from_secs(30) {
            return Err("Two-client review timed out".into());
        }
        if guest.is_none() && app.session.as_ref().is_some_and(|r| r.is_connected()) {
            use std::process::{Command, Stdio};
            let mut child = Command::new(env::current_exe().map_err(err)?)
                .arg("--review-guest")
                .arg(file)
                .arg(folder)
                .arg(size.0.to_string())
                .arg(size.1.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(err)?;
            let invite = app.gui.read(INVITE);
            writeln!(
                child.stdin.take().ok_or("Guest stdin unavailable")?,
                "{}",
                invite.to_string_lossy()
            )
            .map_err(err)?;
            guest = Some(Guest(child));
        }
        let members = app.last_members.len();
        let chat = app.gui.read(CHAT).to_string_lossy().into_owned();
        if members == 2 && !sent && gui::scene_metric(0) > 0 {
            if ![130, 131, 132]
                .iter()
                .all(|id| gui::shown(*id) && app.gui.enabled(*id))
            {
                return Err("Room caption controls hidden/disabled".into());
            }
            verify_aspect()?;
            app.gui.capture(&folder.join("watch-room-empty.png"))?;
            println!("PASS actual local scene: samples={} avg=#{:06x} top=#{:06x} bottom=#{:06x} sample_ms={} source_timestamp_ms={}",gui::scene_metric(0),gui::scene_metric(1),gui::scene_metric(4),gui::scene_metric(5),gui::scene_metric(2),gui::scene_metric(3));
            app.gui.write(MESSAGE, "Начинаем?");
            gui::click(SEND);
            sent = true;
        }
        if sent && !sought && chat.contains("Да, давай") {
            let per = (2000 * 1000 / gui::dur().max(1)).min(1000) as i32;
            app.gui.test_seek_queue(per);
            sought = true;
        }
        let still = sought && !gui::playing() && !gui::seeking() && gui::pos().abs_diff(2000) < 180;
        if still && !captured {
            verify_aspect()?;
            // Wait for actual decoder seek/paint. Video remains paused.
            app.gui.wait(120);
            app.gui.pump();
            app.tick()?;
            app.gui.capture(&folder.join("watch-room.png"))?;
            gui::click(CHAT_VIS);
            verify_aspect()?;
            app.gui
                .capture(&folder.join("watch-room-chat-hidden.png"))?;
            gui::click(CHAT_VIS);
            verify_aspect()?;
            captured = true;
        }
        if captured && !long_sent && folder.join("guest-watch-room.png").is_file() {
            app.gui.write(MESSAGE,"Проверка переноса длинного сообщения: в небольшом окне весь текст должен оставаться видимым, а приглашение и элементы воспроизведения не должны пересекаться с ним.");
            gui::click(SEND);
            long_sent = true;
        }
        if long_sent && chat.contains("Проверка переноса") {
            app.gui.capture(&folder.join("watch-room-long-chat.png"))?;
            if let Some(g) = guest.as_mut() {
                if let Some(exit) = g.0.try_wait().map_err(err)? {
                    if !exit.success() {
                        return Err("Guest review failed".into());
                    }
                    println!("PASS own-window captures: first run, real source, invite routes, host and guest connected over TLS; paused same clip, separate long message and chat-hidden");
                    return Ok(());
                }
            }
        }
        if let Some(g) = guest.as_mut() {
            if !captured && g.0.try_wait().map_err(err)?.is_some() {
                return Err("Guest exited before host capture".into());
            }
        }
        app.gui.wait(35);
    }
}

fn review_guest(file: &Path, folder: &Path, size: (i32, i32)) -> Result<(), String> {
    let mut invite = String::new();
    std::io::stdin().read_line(&mut invite).map_err(err)?;
    let invite = invite.trim();
    if !Invite::parse(invite)?.addr.ip().is_loopback() {
        return Err("Review only supports loopback".into());
    }
    let mut app = App::new(false)?;
    gui::resize(size.0, size.1);
    app.gui.screen(2);
    app.gui.write(INVITE, invite);
    app.refresh_join();
    app.gui.write(PATH, file.as_os_str());
    app.gui.write(NAME, "Маша");
    app.begin(Action::Join)?;
    let start = Instant::now();
    let mut sent = false;
    let mut captured = false;
    loop {
        let e = app.gui.pump();
        if e < 0 {
            return Err("Guest closed".into());
        }
        if e > 0 {
            app.command(e)?;
        }
        app.tick()?;
        if start.elapsed() > Duration::from_secs(23) {
            return Err("Guest review timeout".into());
        }
        let chat = app.gui.read(CHAT).to_string_lossy().into_owned();
        if !sent && app.last_members.len() == 2 && chat.contains("Начинаем?") {
            if app.gui.enabled(PLAY) || app.gui.enabled(SEEK) {
                return Err("Guest has host controls".into());
            }
            app.gui.write(MESSAGE, "Да, давай");
            gui::click(SEND);
            sent = true;
        }
        if sent
            && !captured
            && chat.contains("Да, давай")
            && gui::scene_metric(0) > 0
            && gui::pos().abs_diff(2000) < 180
            && !gui::seeking()
            && !gui::playing()
        {
            verify_aspect()?;
            app.gui.wait(120);
            app.gui.pump();
            app.tick()?;
            app.gui.capture(&folder.join("guest-watch-room.png"))?;
            captured = true;
        }
        if captured && chat.contains("Проверка переноса") {
            return Ok(());
        }
        app.gui.wait(35);
    }
}

// The two licensed photo clips are concatenated into one silent local test
// file. Confirm a real post-seek second sample changes the same room's field.
fn ambient_smoke(file: &Path, folder: &Path) -> Result<(), String> {
    let mut app = App::new(false)?;
    gui::resize(1120, 650);
    app.gui.screen(1);
    app.gui.write(PATH, file.as_os_str());
    app.gui.write(NAME, "Тест");
    app.gui.write(ADDRESS, "127.0.0.1:0");
    app.begin(Action::Create)?;
    let started = Instant::now();
    let mut first: Option<(u64, Instant)> = None;
    let mut sought = false;
    loop {
        let e = app.gui.pump();
        if e < 0 {
            return Err("Ambient test closed".into());
        }
        if e > 0 {
            app.command(e)?;
        }
        app.tick()?;
        if started.elapsed() > Duration::from_secs(25) {
            return Err(format!(
                "Ambient test timeout: samples={}, position={}, worker_ms={}, failures={}, target={}",
                gui::scene_metric(0),
                gui::pos(),gui::scene_metric(2),gui::scene_metric(6),gui::scene_metric(7)
            ));
        }
        if first.is_none()
            && app.session.as_ref().is_some_and(|r| r.is_connected())
            && gui::scene_metric(0) > 0
            && !gui::motion_active()
        {
            let top = gui::scene_metric(4);
            app.gui.capture(&folder.join("scene-before.png"))?;
            first = Some((top, Instant::now()));
        }
        if let Some((top, at)) = first {
            if !sought && at.elapsed() >= Duration::from_millis(5700) {
                let per = (8000 * 1000 / gui::dur().max(1)).min(1000) as i32;
                app.gui.test_seek_queue(per);
                sought = true;
            }
            if sought
                && gui::scene_metric(0) >= 2
                && !gui::motion_active()
                && !gui::seeking()
                && gui::pos().abs_diff(8000) < 200
            {
                let next = gui::scene_metric(4);
                let ts = gui::scene_metric(3);
                let distance = (0..3)
                    .map(|n| {
                        (((top >> (8 * n)) & 255) as i32 - ((next >> (8 * n)) & 255) as i32).abs()
                    })
                    .sum::<i32>();
                if distance < 24 || ts < 5700 {
                    return Err(format!("Scene sample stale or not distinctly lit: #{top:06x} -> #{next:06x}, timestamp={ts}"));
                }
                app.gui.capture(&folder.join("scene-after.png"))?;
                println!("PASS same local media scene change: top #{top:06x} -> #{next:06x}, sampled timestamp {ts} ms, samples={}, last worker {} ms, settled finite motion",gui::scene_metric(0),gui::scene_metric(2));
                return Ok(());
            }
        }
        app.gui.wait(35);
    }
}
// Deterministic UI admission test without networking or clipboard mutation.
fn chat_gui_smoke() -> Result<(), String> {
    use crate::room::{RoomCommandError, RoomView, UnconfirmedChat};
    use std::sync::{Arc, Mutex};
    #[derive(Clone)]
    struct MockState {
        active: bool,
        pending: usize,
        unconfirmed: Vec<UnconfirmedChat>,
        outcome: Result<(), ChatSendError>,
        accepted: Vec<String>,
    }
    struct Mock(Arc<Mutex<MockState>>);
    impl RoomBackend for Mock {
        fn view(&self) -> RoomView {
            let s = self.0.lock().unwrap();
            RoomView {
                status: if s.active {
                    RoomStatus::Connected
                } else {
                    RoomStatus::Reconnecting
                },
                role: if s.active {
                    Some(RoomRole::Viewer)
                } else {
                    None
                },
                id: Some(42),
                snapshot: None,
                generation: 1,
                pending_chat: s.pending,
                unconfirmed_chat: s.unconfirmed.len(),
                chat_accepting: s.active && s.unconfirmed.is_empty(),
            }
        }
        fn is_connected(&self) -> bool {
            self.0.lock().unwrap().active
        }
        fn set_playback(&self, _: u64, _: bool) -> Result<(), RoomCommandError> {
            Err(RoomCommandError::NotHost)
        }
        fn try_send_chat(&self, t: String) -> Result<(), ChatSendError> {
            let mut s = self.0.lock().unwrap();
            let result = s.outcome;
            if result.is_ok() {
                s.accepted.push(t);
            }
            result
        }
        fn unconfirmed_chat_texts(&self) -> Vec<UnconfirmedChat> {
            self.0.lock().unwrap().unconfirmed.clone()
        }
    }
    let state = Arc::new(Mutex::new(MockState {
        active: true,
        pending: 8,
        unconfirmed: vec![],
        outcome: Err(ChatSendError::Full),
        accepted: vec![],
    }));
    let mut app = App::new(true)?;
    app.gui.screen(3);
    app.session = Some(Box::new(Mock(state.clone())));
    let draft = "  ninth draft  ";
    app.gui.write(MESSAGE, draft);
    // Force a queued/stale click despite capacity-gated SEND.
    app.command(SEND)?;
    if app.gui.read(MESSAGE).to_string_lossy() != draft
        || app.chat_reject != Some(ChatSendError::Full)
    {
        return Err("Rejected ninth chat modified original draft".into());
    }
    app.tick()?;
    if app.gui.enabled(SEND) || !app.gui.enabled(MESSAGE) {
        return Err("Full outbox did not preserve editable draft".into());
    }
    {
        let mut s = state.lock().unwrap();
        s.pending = 7;
        s.outcome = Ok(());
    }
    app.tick()?;
    if !app.gui.enabled(SEND) {
        return Err("Released chat slot did not restore Send".into());
    }
    app.command(SEND)?;
    if !app.gui.read(MESSAGE).is_empty()
        || state.lock().unwrap().accepted != vec!["ninth draft".to_owned()]
    {
        return Err("Accepted chat was not cleared exactly after successful admission".into());
    }
    // Reproduce the original queued SEND race: a new draft was already
    // typed before the command is consumed. Only the captured draft may send.
    app.gui.write(MESSAGE, "first queued");
    gui::click(SEND);
    gui::click(SEND); // repeated activation of the same editor revision
    app.gui.write(MESSAGE, "next untouched");
    if app.gui.pump() != SEND {
        return Err("Queued Send missing".into());
    }
    app.command(SEND)?;
    if app.gui.read(MESSAGE) != "next untouched"
        || state.lock().unwrap().accepted.last().map(String::as_str) != Some("first queued")
        || app.gui.pump() == SEND
    {
        return Err("Queued Send duplicated, read or erased the next draft".into());
    }
    // Same text entered again is a new edit revision, not content dedup.
    app.gui.write(MESSAGE, "first queued");
    gui::click(SEND);
    if app.gui.pump() != SEND {
        return Err("New revision incorrectly suppressed".into());
    }
    app.command(SEND)?;
    if state
        .lock()
        .unwrap()
        .accepted
        .iter()
        .filter(|text| text.as_str() == "first queued")
        .count()
        != 2
        || !app.gui.read(MESSAGE).is_empty()
    {
        return Err(
            "Identical text in a different editor revision was not accepted exactly once".into(),
        );
    }
    app.gui.write(MESSAGE, "next untouched");
    if app.can_leave_with(|| false) || !app.can_leave_with(|| true) {
        return Err("Unsaved draft must require explicit leave confirmation".into());
    }
    {
        let mut s = state.lock().unwrap();
        s.active = false;
        s.outcome = Err(ChatSendError::NotConnected);
    }
    app.gui.write(MESSAGE, "second draft");
    app.command(SEND)?;
    app.tick()?;
    if app.gui.read(MESSAGE) != "second draft" || app.gui.enabled(SEND) {
        return Err("Reconnect discarded draft or left SEND enabled".into());
    }
    {
        let mut s = state.lock().unwrap();
        s.active = true;
        s.pending = 0;
        s.outcome = Err(ChatSendError::InvalidText);
    }
    app.gui.write(MESSAGE, "invalid draft");
    app.command(SEND)?;
    if app.gui.read(MESSAGE) != "invalid draft" {
        return Err("Invalid draft discarded".into());
    }
    {
        let mut s = state.lock().unwrap();
        s.active = false;
        s.unconfirmed = vec![
            UnconfirmedChat {
                text: "maybe delivered".into(),
                may_have_delivered: true,
            },
            UnconfirmedChat {
                text: "never attempted".into(),
                may_have_delivered: false,
            },
        ];
        s.outcome = Err(ChatSendError::SessionEnded);
    }
    app.tick()?;
    if !gui::shown(CHAT_RECOVER)
        || app.gui.enabled(SEND)
        || app.gui.read(MESSAGE) != "invalid draft"
    {
        return Err("Terminal recovery state missing".into());
    }
    let mut copied = String::new();
    if !app.copy_unconfirmed_with(|value| {
        copied = value.to_owned();
        true
    }) || !copied.contains("maybe delivered")
        || !copied.contains("never attempted")
        || !copied.contains("Возможно доставлено")
        || !copied.contains("Не отправлено")
    {
        return Err("Unconfirmed recovery did not keep exact messages / ambiguity".into());
    }
    if app.gui.read(MESSAGE) != "invalid draft" || state.lock().unwrap().unconfirmed.len() != 2 {
        return Err("Recovery mutated draft or discarded retained messages".into());
    }
    app.close_room();
    if !app.gui.read(MESSAGE).is_empty() {
        return Err("Old private draft leaked out of room".into());
    }
    println!("PASS chat GUI: 9th/full, disconnected, invalid drafts retained; exact queued Send, next draft retained, leave confirm, scoped draft, recovery via fake clipboard");
    Ok(())
}

// Real private loopback TLS room. No media, user profile, external services or real clipboard.
fn chat_network_smoke() -> Result<(), String> {
    let id = "0".repeat(64);
    let (host, invite) =
        LocalRoomBackend::create("127.0.0.1:0", "Outbox host".into(), id.clone(), 12000)?;
    let until = Instant::now() + Duration::from_secs(5);
    while host.view().snapshot.is_none() {
        if Instant::now() > until {
            return Err("Chat host startup".into());
        }
        thread::sleep(Duration::from_millis(15));
    }
    let guest = LocalRoomBackend::join(&invite, "Outbox guest".into(), id, 12000)?;
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let v = guest.view();
        if v.chat_accepting && v.snapshot.is_some() {
            break;
        }
        if Instant::now() > until {
            return Err("Chat guest startup".into());
        }
        thread::sleep(Duration::from_millis(15));
    }
    let initial = guest.view();
    let stable_id = initial.id;
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();
    for i in 0..12 {
        let msg = format!("burst-{i}");
        match guest.try_send_chat(msg.clone()) {
            Ok(()) => accepted.push(msg),
            Err(ChatSendError::Full) => rejected.push(msg),
            Err(e) => return Err(format!("Unexpected burst admission: {e}")),
        }
    }
    if accepted.len() < 8 {
        return Err("Expected all eight starting slots".into());
    }
    // Offer more distinct messages as ACKs free slots, while driving playback.
    // An ACK is NOT a chat-rate token, so the worker must pace network attempts.
    let burst_goal = 16;
    let mut next = 0;
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut host_control = false;
    while accepted.len() < burst_goal || guest.view().pending_chat != 0 {
        if Instant::now() > deadline {
            return Err("Paced chat failed to drain".into());
        }
        if guest.view().generation != initial.generation || !guest.is_connected() {
            return Err("Paced burst disconnected room".into());
        }
        if !host_control {
            host.set_playback(2000, true).map_err(err)?;
            host_control = true;
        }
        if accepted.len() < burst_goal {
            let msg = format!("paced-{next}");
            match guest.try_send_chat(msg.clone()) {
                Ok(()) => {
                    accepted.push(msg);
                    next += 1;
                }
                Err(ChatSendError::Full) => {}
                Err(e) => return Err(format!("Paced admission failed: {e}")),
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let v = guest.view();
        let good = v.snapshot.as_ref().is_some_and(|s| {
            s.rev >= 1
                && s.play
                && accepted
                    .iter()
                    .all(|msg| s.chat.iter().filter(|l| &l.text == msg).count() == 1)
                && rejected
                    .iter()
                    .all(|msg| !s.chat.iter().any(|l| &l.text == msg))
        });
        if good {
            break;
        }
        if Instant::now() > deadline {
            return Err("Paced chat/host playback not visible exactly once".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    // Accepted messages can precede or overlap a real reconnect; stable ID and
    // exact ACK semantics protect all queued text. Unit test discards real ACK
    // deliberately for the stronger lost-ACK dedup case.
    for i in 0..4 {
        let msg = format!("reconnect-{i}");
        guest.try_send_chat(msg.clone()).map_err(err)?;
        accepted.push(msg);
    }
    guest.reconnect_for_test()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let v = guest.view();
        if v.unconfirmed_chat > 0 {
            return Err("Stable-seat reconnect lost admission".into());
        }
        if v.generation > initial.generation
            && v.id == stable_id
            && v.pending_chat == 0
            && v.snapshot.as_ref().is_some_and(|s| {
                accepted
                    .iter()
                    .all(|msg| s.chat.iter().filter(|l| &l.text == msg).count() == 1)
            })
        {
            println!("PASS real TLS chat: {} accepted exactly once, {} rejected burst drafts never sent, pacing no initial disconnect, playback under chat load, stable ID reconnect",accepted.len(),rejected.len());
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("Chat reconnect did not acknowledge / dedup all accepted texts".into());
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn backend_smoke() -> Result<(), String> {
    use std::net::TcpListener;
    let id = "0".repeat(64);
    let mut max_release_ms = 0;
    for _ in 0..10 {
        let (host, invite) =
            LocalRoomBackend::create("127.0.0.1:0", "Lifecycle host".into(), id.clone(), 12000)?;
        let addr = Invite::parse(&invite)?.addr;
        let until = Instant::now() + Duration::from_secs(5);
        while host.view().snapshot.is_none() {
            if Instant::now() > until {
                return Err("Host startup timed out".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
        let guest = LocalRoomBackend::join(&invite, "Lifecycle guest".into(), id.clone(), 12000)?;
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let v = guest.view();
            if v.role == Some(RoomRole::Viewer)
                && v.snapshot.as_ref().is_some_and(|s| s.members.len() == 2)
            {
                break;
            }
            if Instant::now() > until {
                return Err("Guest startup timed out".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
        if guest.set_playback(1000, true) != Err(room::RoomCommandError::NotHost) {
            return Err("Viewer unexpectedly controlled playback".into());
        }
        drop(guest);
        drop(host);
        let released = Instant::now();
        loop {
            match TcpListener::bind(addr) {
                Ok(listener) => {
                    drop(listener);
                    break;
                }
                Err(_) if released.elapsed() < Duration::from_secs(3) => {
                    thread::sleep(Duration::from_millis(15));
                }
                Err(e) => return Err(format!("Listener not released after Leave: {e}")),
            }
        }
        max_release_ms = max_release_ms.max(released.elapsed().as_millis());
    }
    println!(
        "PASS 10 backend create/join/leave cycles; max listener rebind wait={max_release_ms} ms"
    );
    Ok(())
}

fn verify_aspect() -> Result<(), String> {
    let viewport = (gui::video_metric(0), gui::video_metric(1));
    let fitted = (gui::video_metric(2), gui::video_metric(3));
    let media = (gui::video_metric(4), gui::video_metric(5));
    if viewport.0 <= 0
        || viewport.1 <= 0
        || fitted.0 <= 0
        || fitted.1 <= 0
        || media.0 < 32
        || media.1 < 32
    {
        return Err("Missing native video geometry".into());
    }
    let expected = media.0 as f64 / media.1 as f64;
    let actual = fitted.0 as f64 / fitted.1 as f64;
    if fitted.0 > viewport.0 || fitted.1 > viewport.1 || (actual / expected - 1.0).abs() > 0.018 {
        return Err(format!(
            "Video aspect mismatch expected={expected:.4} actual={actual:.4}"
        ));
    }
    println!(
        "PASS aspect: media {}x{}, viewport {}x{}, fitted {}x{}",
        media.0, media.1, viewport.0, viewport.1, fitted.0, fitted.1
    );
    Ok(())
}
#[cfg(test)]
mod ui_time_tests {
    use super::stamp;
    #[test]
    fn time_readout_supports_hours() {
        assert_eq!(stamp(0), "00:00");
        assert_eq!(stamp(61000), "01:01");
        assert_eq!(stamp(3661000), "1:01:01");
    }
}
