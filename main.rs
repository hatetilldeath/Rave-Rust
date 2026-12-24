#![allow(clippy::needless_return)]
mod client;
mod gui;
mod handoff;
mod local_backend;
mod netlab;
mod protocol;
mod room;
mod server;
mod source;
mod trust;
use crate::{
    gui::*,
    local_backend::LocalRoomBackend,
    protocol::Invite,
    room::{text_ok, ChatLine, Member, RoomBackend, RoomRole, RoomSnapshot, RoomStatus},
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

struct Syncer {
    last: Option<(u64, u64)>,
    fix: Instant,
    transition: Instant,
    rate: f64,
    rate_when: Instant,
}
impl Syncer {
    fn new() -> Self {
        Self {
            last: None,
            fix: Instant::now() - Duration::from_secs(1),
            transition: Instant::now(),
            rate: 1.0,
            rate_when: Instant::now(),
        }
    }
    fn adjust(&mut self, v: Option<&RoomSnapshot>, generation: u64) -> Result<(), String> {
        let Some(v) = v.filter(|snapshot| snapshot.received.elapsed() <= Duration::from_secs(2))
        else {
            if playing() {
                play(false)?;
            }
            if self.rate != 1.0 {
                gui::rate(1.0);
                self.rate = 1.0;
                self.rate_when = Instant::now();
            }
            self.last = None;
            return Ok(());
        };
        let changed = self.last != Some((generation, v.rev));
        let target = v.target();
        let delta = pos().abs_diff(target);
        let now = Instant::now();
        if changed {
            self.transition = now;
        }
        let gap = if v.play {
            if changed {
                140
            } else {
                210
            }
        } else {
            100
        };
        let correction = delta > gap
            && !gui::seeking()
            && (changed || now.duration_since(self.fix) > Duration::from_millis(500));
        if !v.play && playing() {
            play(false)?;
        }
        if correction {
            let aim = if v.play {
                target.saturating_add(65).min(v.dur)
            } else {
                target
            };
            seek(aim)?;
            self.fix = now;
        }
        if v.play && !playing() && !gui::seeking() && target + 100 < v.dur {
            play(true)?;
        }
        let rate = if v.play && !correction {
            let diff = target as i64 - pos() as i64;
            if diff.unsigned_abs() < 75 {
                1.0
            } else {
                (1.0 + diff as f64 / 4500.0).clamp(0.94, 1.06)
            }
        } else {
            1.0
        };
        if (self.rate - rate).abs() > 0.025
            && now.duration_since(self.rate_when) > Duration::from_millis(350)
        {
            gui::rate(rate);
            self.rate = rate;
            self.rate_when = now;
        }
        self.last = Some((generation, v.rev));
        Ok(())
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
    last_chat: Vec<ChatLine>,
    last_members: Vec<Member>,
}
impl App {
    fn new(hidden: bool) -> Result<Self, String> {
        Ok(Self {
            gui: Gui::new(hidden)?,
            loaded: None,
            loading: None,
            session: None,
            sync: Syncer::new(),
            last_chat: vec![],
            last_members: vec![],
        })
    }
    fn status(&self, x: impl AsRef<OsStr>) {
        self.gui.write(STATUS, x);
    }
    fn close_room(&mut self) {
        self.session.take();
        self.sync = Syncer::new();
        self.last_chat.clear();
        self.last_members.clear();
        self.gui.write(MEMBERS, "");
        self.gui.write(CHAT, "");
        self.loaded = None;
        self.loading = None;
        gui::close();
        if playing() {
            let _ = play(false);
        }
        self.gui.screen(0);
        self.status("Вы вышли из комнаты");
    }
    fn begin(&mut self, next: Action) -> Result<(), String> {
        if self.session.is_some() {
            return Err("Leave the current room before selecting media".into());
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
        self.status(if direct {
            "Открываем разрешённую медиассылку…"
        } else {
            "Открываем видео и проверяем SHA-256…"
        });
        Ok(())
    }
    fn activate(&mut self, action: Action) -> Result<(), String> {
        let Some((_, media, dur)) = &self.loaded else {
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
            return Err("Enter a display name (1–24 characters)".into());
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
        self.session = Some(Box::new(session));
        self.sync = Syncer::new();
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
        self.status("Ссылка передана системе. Завершите вход в оригинальном Rave.");
        Ok(())
    }
    fn command(&mut self, e: i32) -> Result<(), String> {
        match e {
            HOME_NEW | HOME_RECENT => {
                self.gui.screen(1);
                self.status("");
            }
            LOCAL => {
                self.gui.screen(1);
                self.status("");
                gui::choose();
            }
            DIRECT_URL => {
                self.gui.screen(1);
                self.gui.write(PATH, "");
                self.status(
                    "Вставьте прямую HTTPS-ссылку на разрешённое MP4, не страницу видеосервиса.",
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
                    self.status(
                        "Не найден частный IPv4; подключите Wi-Fi или укажите LAN-адрес вручную.",
                    );
                }
            }
            HOME_JOIN => {
                self.gui.screen(2);
                self.status("");
            }
            HOME_SAMPLE => {
                self.gui.screen(1);
                let f = env::current_exe()
                    .map_err(err)?
                    .with_file_name("watch-demo.mp4");
                self.gui.write(PATH, f.as_os_str());
                self.status("Выбран демонстрационный ролик");
            }
            CANCEL => {
                if self.loading.is_some() {
                    self.loading = None;
                    self.loaded = None;
                    gui::close();
                }
                self.gui.screen(0);
                self.status("");
            }
            BROWSE => self.begin(Action::Choose)?,
            CREATE => self.begin(Action::Create)?,
            JOIN => self.begin(Action::Join)?,
            OPEN_OFFICIAL => self.open_official_with(gui::open_official)?,
            LEAVE => self.close_room(),
            PLAY | BACK | FWD | SEEK => {
                let p = pos();
                let d = dur();
                let q = match e {
                    BACK => p.saturating_sub(10_000),
                    FWD => p.saturating_add(10_000).min(d),
                    SEEK => self.gui.seek_value().saturating_mul(d) / 1000,
                    _ => p,
                };
                if let Some(room) = &self.session {
                    room.set_playback(q, if e == PLAY { !playing() } else { playing() })
                        .map_err(err)?;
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
                let s = self.gui.read(MESSAGE).to_string_lossy().trim().to_owned();
                if text_ok(&s, 180) && self.session.as_ref().is_some_and(|c| c.send_chat(s)) {
                    self.gui.write(MESSAGE, "");
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn tick(&mut self) -> Result<(), String> {
        if self.loading.is_some() {
            if let Err(e) = self.load_tick() {
                self.loading = None;
                self.loaded = None;
                gui::close();
                self.status(format!("Не удалось открыть видео: {e}"));
                return Ok(());
            }
        }
        let mut active = false;
        let mut authority = false;
        if let Some(c) = &self.session {
            let v = c.view();
            active = v.role.is_some();
            authority = v.role == Some(RoomRole::Host);
            let shown = match &v.status {
                RoomStatus::MediaMismatch => "Выбран другой видеоролик".into(),
                RoomStatus::InvitationRejected => "Приглашение неверно".into(),
                RoomStatus::CertificateMismatch => "Не совпал сертификат комнаты".into(),
                RoomStatus::WaitingForHost => "Ожидаем ведущего…".into(),
                _ if v.pending_chat > 0 => format!("Чат: отправка {}", v.pending_chat),
                _ if v.role == Some(RoomRole::Host) => "Ведущий".into(),
                _ if v.role == Some(RoomRole::Viewer) => "В комнате".into(),
                RoomStatus::Reconnecting => "Переподключение…".into(),
                RoomStatus::Connecting => "Подключаемся…".into(),
                RoomStatus::Other(text) => text.clone(),
            };
            self.status(shown);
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
                    self.gui.write(CHAT, t);
                    self.last_chat = s.chat.clone();
                }
            }
            self.sync.adjust(v.snapshot.as_deref(), v.generation)?;
        }
        self.gui
            .enable(CREATE, self.session.is_none() && self.loading.is_none());
        self.gui
            .enable(JOIN, self.session.is_none() && self.loading.is_none());
        self.gui.enable(
            OPEN_OFFICIAL,
            self.session.is_none() && self.loading.is_none(),
        );
        self.gui
            .enable(BROWSE, self.session.is_none() && self.loading.is_none());
        self.gui.enable(LEAVE, self.session.is_some());
        for id in [PLAY, BACK, FWD, SEEK] {
            self.gui.enable(id, authority && active);
        }
        self.gui.enable(SEND, active);
        self.gui.write(
            PLAY,
            if playing() {
                "Пауза"
            } else {
                "Играть"
            },
        );
        let d = dur();
        let p = pos();
        self.gui.progress(p, d);
        self.gui
            .write(TIME, format!("{}  /  {}", stamp(p), stamp(d)));
        Ok(())
    }
    fn run(&mut self) {
        loop {
            let cmd = self.gui.pump();
            if cmd < 0 {
                break;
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
                .wait(if self.session.is_some() || self.loading.is_some() {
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
    format!("{:02}:{:02}", s / 60, s % 60)
}
fn serve(bind: &str, output: Option<&Path>, advertise: Option<&str>) -> Result<(), String> {
    let mut s = server::start(bind.parse().map_err(|_| "Use numeric IP:port")?)?;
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
            if s.chat.iter().any(|l| l.text == "Hello from guest") {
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
                    if paused && peers && chat_seen && latest_gen >= 2 && samples.len() >= 10 {
                        samples.sort();
                        let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
                        if max_frames <= 0 {
                            return Err("Guest reported no rendered frames".into());
                        }
                        println!("PASS guest: SHA-256, TLS room, chat, reconnect generation={latest_gen}, stable ID, RTT max={latency}ms, states={seen:06b}, final pause at {} ms; samples={} p95={} ms; rendered frames={}",pos(),samples.len(),p95,max_frames);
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
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().collect();
    match args.get(1).and_then(|x| x.to_str()) {
        None => App::new(false)?.run(),
        Some("--review") if args.len() == 4 => {
            return review(Path::new(&args[2]), Path::new(&args[3]))
        }
        Some("--ui-smoke") if args.len() == 3 => return ui_smoke(Path::new(&args[2])),
        Some("--backend-smoke") if args.len() == 2 => return backend_smoke(),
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
fn main() {
    if let Err(e) = run() {
        let _ = writeln!(std::io::stderr(), "{e}");
        std::process::exit(1)
    }
}

fn ui_smoke(file: &Path) -> Result<(), String> {
    let mut app = App::new(true)?;
    app.gui.write(SEARCH, "not found test");
    if gui::shown(HOME_SAMPLE) {
        return Err("Search filter did not hide nonmatching demo".into());
    }
    app.gui.write(SEARCH, "");
    if !gui::shown(HOME_SAMPLE) {
        return Err("Search clear did not restore demo".into());
    }
    gui::click(HOME_JOIN);
    let e = app.gui.pump();
    if e != HOME_JOIN {
        return Err("Native lobby Join event failed".into());
    }
    app.command(e)?;
    if !gui::shown(OPEN_OFFICIAL) {
        return Err("Official handoff button not shown".into());
    }
    let sample = "https://rave.watch/example-not-a-real-room?test=a%2Fb";
    app.gui.write(INVITE, sample);
    gui::click(OPEN_OFFICIAL);
    if app.gui.pump() != OPEN_OFFICIAL {
        return Err("Official handoff button event failed".into());
    }
    let mut called = false;
    app.open_official_with(|url| {
        if url != sample {
            return Err("Official invitation not forwarded unchanged".into());
        }
        called = true;
        Ok(())
    })?;
    if !called || app.session.is_some() || app.loaded.is_some() || app.loading.is_some() {
        return Err("Official handoff must not create a native room or load media".into());
    }
    app.gui.write(INVITE, "");
    gui::click(CANCEL);
    if app.gui.pump() != CANCEL {
        return Err("Official handoff form Back event failed".into());
    }
    app.command(CANCEL)?;
    println!("PASS explicit official-link handoff (fake opener, no network, no media load)");
    gui::click(HOME_NEW);
    let e = app.gui.pump();
    if e != HOME_NEW {
        return Err("Native lobby Create event failed".into());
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
    app.gui.write(NAME, "UI smoke");
    app.gui.write(ADDRESS, "127.0.0.1:0");
    gui::click(CREATE);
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
            gui::click(FULL);
            if gui::is_full() {
                return Err("Fullscreen exit failed".into());
            }
            gui::click(LEAVE);
            step = 3;
        } else if step == 3 && app.session.is_none() && app.gui.read(MEMBERS).is_empty() {
            println!("PASS GUI event path: local search, native lobby, create room, member, Play, mute, fullscreen and exit, Leave");
            return Ok(());
        }
        app.gui.wait(35)
    }
}

fn review(file: &Path, folder: &Path) -> Result<(), String> {
    let mut app = App::new(false)?;
    app.gui.write(NAME, "Тестовый ведущий");
    app.gui.pump();
    app.gui.wait(150);
    app.gui.pump();
    app.gui.capture(&folder.join("lobby.png"))?;
    app.gui.screen(1);
    app.gui.write(PATH, file.as_os_str());
    app.gui.write(ADDRESS, "127.0.0.1:0");
    app.gui.pump();
    app.gui.wait(100);
    app.gui.pump();
    app.gui.capture(&folder.join("create-room.png"))?;
    gui::click(CREATE);
    let start = Instant::now();
    let mut viewer = None;
    let mut guest_sent = false;
    let mut playing_sent = false;
    loop {
        let e = app.gui.pump();
        if e < 0 {
            break;
        }
        if e > 0 {
            app.command(e)?
        }
        app.tick()?;
        if start.elapsed() > Duration::from_secs(18) {
            return Err("Review timed out".into());
        }
        if viewer.is_none() {
            if let Some((_, id, d)) = &app.loaded {
                if app.session.as_ref().is_some_and(|room| room.is_connected()) {
                    viewer = Some(LocalRoomBackend::join(
                        &app.gui.read(INVITE).to_string_lossy(),
                        "Тестовый гость".into(),
                        id.clone(),
                        *d,
                    )?);
                }
            }
        }
        if let Some(v) = &viewer {
            if !guest_sent && v.is_connected() {
                if !v.send_chat("Проверка чата: сообщение доставлено!".into())
                {
                    return Err("Unable to queue review chat".into());
                }
                guest_sent = true;
            }
            if guest_sent
                && !playing_sent
                && app.gui.read(CHAT).to_string_lossy().contains("доставлено")
            {
                gui::click(PLAY);
                playing_sent = true;
            }
        }
        if playing_sent && gui::playing() && gui::pos() > 1500 {
            app.gui.capture(&folder.join("watch-room.png"))?;
            println!("PASS own-window captures: lobby, create, actual TLS watch room");
            return Ok(());
        }
        app.gui.wait(40)
    }
    Ok(())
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
