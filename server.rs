use crate::protocol::*;
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    ServerConfig, ServerConnection, StreamOwned,
};
use std::{
    collections::VecDeque,
    io,
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const REMEMBERED: usize = 32;
#[derive(Clone)]
struct Lease {
    person: Person,
    lease: u64,
}
struct Seat {
    key: String,
    person: Person,
    lease: u64,
    active: bool,
    last: Instant,
    tags: VecDeque<u64>,
}
struct Room {
    start: Instant,
    media: Option<String>,
    timeline: Timeline,
    seats: Vec<Seat>,
    chat: VecDeque<Line>,
    next: u64,
    leases: u64,
    lines: u64,
    host_token: String,
    guest_token: String,
}
impl Room {
    fn new(h: String, g: String) -> Self {
        Self {
            start: Instant::now(),
            media: None,
            timeline: Timeline::new(1),
            seats: vec![],
            chat: VecDeque::new(),
            next: 1,
            leases: 1,
            lines: 1,
            host_token: h,
            guest_token: g,
        }
    }
    fn enter(
        &mut self,
        token: &str,
        key: &str,
        name: String,
        media: String,
        dur: u64,
    ) -> Result<Lease, &'static str> {
        let host = equal(token, &self.host_token);
        if !host && !equal(token, &self.guest_token) {
            return Err("Invalid invitation");
        }
        if !valid_session(key) || !text_ok(&name, 24) || !media_ok(&media, dur) {
            return Err("Invalid participant or media");
        }
        let index = self.seats.iter().position(|s| equal(&s.key, key));
        if let Some(i) = index {
            if self.seats[i].person.host != host {
                return Err("Session role mismatch");
            }
        }
        if host
            && self
                .seats
                .iter()
                .enumerate()
                .any(|(i, x)| x.active && x.person.host && Some(i) != index)
        {
            return Err("Host already connected");
        }
        let active = self.seats.iter().filter(|x| x.active).count();
        if active >= PPL && !index.is_some_and(|i| self.seats[i].active) {
            return Err("Room full");
        }
        if self.media.is_none() {
            if !host {
                return Err("Host has not selected a video yet");
            }
            self.media = Some(media.clone());
            self.timeline = Timeline::new(dur);
        }
        if self.media.as_ref() != Some(&media) || self.timeline.dur.abs_diff(dur) > 500 {
            return Err("Video differs from the host (identity or duration)");
        }
        self.leases += 1;
        let lease = self.leases;
        if let Some(i) = index {
            let x = &mut self.seats[i];
            x.lease = lease;
            x.active = true;
            x.last = Instant::now();
            x.person.name = name;
            return Ok(Lease {
                person: x.person.clone(),
                lease,
            });
        }
        if self.seats.len() >= REMEMBERED {
            if let Some((i, _)) = self
                .seats
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.active)
                .min_by_key(|(_, s)| s.last)
            {
                self.seats.remove(i);
            } else {
                return Err("Room full");
            }
        }
        let p = Person {
            id: self.next,
            name,
            host,
        };
        self.next += 1;
        self.seats.push(Seat {
            key: key.into(),
            person: p.clone(),
            lease,
            active: true,
            last: Instant::now(),
            tags: VecDeque::new(),
        });
        Ok(Lease { person: p, lease })
    }
    fn current(&self, l: &Lease) -> bool {
        self.seats
            .iter()
            .any(|x| x.active && x.person.id == l.person.id && x.lease == l.lease)
    }
    fn leave(&mut self, l: &Lease) {
        if let Some(s) = self
            .seats
            .iter_mut()
            .find(|s| s.active && s.lease == l.lease && s.person.id == l.person.id)
        {
            s.active = false;
            s.last = Instant::now();
            if s.person.host {
                let now = self.timeline.at(Instant::now());
                self.timeline.set(now, false);
            }
        }
    }
    fn request(&mut self, l: &Lease, cmd: Request) -> Option<Reply> {
        if !self.current(l) {
            return Some(Reply::Error {
                message: "Session replaced by a newer connection".into(),
            });
        }
        let p = &l.person;
        match cmd {
            Request::Poll { q } => {
                let now = Instant::now();
                Some(Reply::State {
                    q,
                    rev: self.timeline.revision,
                    pos: self.timeline.at(now),
                    play: self.timeline.playing(now),
                    dur: self.timeline.dur,
                    clock_ms: now.duration_since(self.start).as_millis() as u64,
                    members: self
                        .seats
                        .iter()
                        .filter(|s| s.active)
                        .map(|s| s.person.clone())
                        .collect(),
                    chat: self.chat.iter().cloned().collect(),
                })
            }
            Request::Set { pos, play } => {
                if !p.host {
                    return Some(Reply::Error {
                        message: "Only the host controls playback".into(),
                    });
                }
                self.timeline.set(pos, play);
                #[cfg(feature = "sync-bench")]
                crate::bench::record_commit(&self.timeline);
                None
            }
            Request::Say { text, tag } => {
                if tag == 0 || !text_ok(&text, 180) {
                    return Some(Reply::Error {
                        message: "Message must be 1-180 characters".into(),
                    });
                }
                let seat = self.seats.iter_mut().find(|s| s.lease == l.lease).unwrap();
                if seat.tags.contains(&tag) {
                    return Some(Reply::Ack { tag });
                }
                seat.tags.push_back(tag);
                while seat.tags.len() > 64 {
                    seat.tags.pop_front();
                }
                self.chat.push_back(Line {
                    id: self.lines,
                    from: p.id,
                    name: p.name.clone(),
                    text: text.trim().to_owned(),
                });
                self.lines += 1;
                while self.chat.len() > CHAT {
                    self.chat.pop_front();
                }
                Some(Reply::Ack { tag })
            }
            _ => Some(Reply::Error {
                message: "Unexpected request".into(),
            }),
        }
    }
}
pub struct Server {
    pub host: Invite,
    pub guest: Invite,
    stop: Arc<AtomicBool>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
extern "C" {
    fn temporary_identity(
        c: *mut u8,
        cl: u32,
        co: *mut u32,
        k: *mut u8,
        kl: u32,
        ko: *mut u32,
    ) -> i32;
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
pub fn start(bind: SocketAddr) -> Result<Server, String> {
    if bind.ip().is_unspecified() || bind.ip().is_multicast() {
        return Err("Bind to a specific local IP".into());
    }
    let (mut cert, mut key) = (vec![0u8; 4096], vec![0u8; 4096]);
    let (mut cl, mut kl) = (0, 0);
    let r = unsafe {
        temporary_identity(
            cert.as_mut_ptr(),
            4096,
            &mut cl,
            key.as_mut_ptr(),
            4096,
            &mut kl,
        )
    };
    if r < 0 || cl == 0 || kl == 0 || cl > 4096 || kl > 4096 {
        return Err(format!("Ephemeral TLS identity failed: 0x{:08x}", r as u32));
    }
    cert.truncate(cl as usize);
    key.truncate(kl as usize);
    let pin = fingerprint(&cert);
    let config = Arc::new(
        ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(cert)],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
            )
            .map_err(err)?,
    );
    let listener = TcpListener::bind(bind).map_err(err)?;
    let addr = listener.local_addr().map_err(err)?;
    listener.set_nonblocking(true).map_err(err)?;
    let h = secret();
    let g = secret();
    let host = Invite {
        addr,
        token: h.clone(),
        pin,
    };
    let guest = Invite {
        addr,
        token: g.clone(),
        pin,
    };
    let room = Arc::new(Mutex::new(Room::new(h, g)));
    let stop = Arc::new(AtomicBool::new(false));
    let halt = stop.clone();
    let count = Arc::new(AtomicUsize::new(0));
    thread::spawn(move || {
        while !halt.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((s, _)) => {
                    if count.fetch_add(1, Ordering::AcqRel) >= PPL + 4 {
                        count.fetch_sub(1, Ordering::AcqRel);
                        continue;
                    }
                    let cfg = config.clone();
                    let room = room.clone();
                    let stop = halt.clone();
                    let c = count.clone();
                    thread::spawn(move || {
                        let _ = peer(s, cfg, room, stop);
                        c.fetch_sub(1, Ordering::AcqRel);
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40))
                }
                Err(_) => break,
            }
        }
    });
    Ok(Server { host, guest, stop })
}
fn peer(
    t: TcpStream,
    cfg: Arc<ServerConfig>,
    room: Arc<Mutex<Room>>,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    t.set_nodelay(true)?;
    t.set_read_timeout(Some(Duration::from_millis(140)))?;
    t.set_write_timeout(Some(Duration::from_secs(2)))?;
    let conn = ServerConnection::new(cfg).map_err(io::Error::other)?;
    let mut stream = StreamOwned::new(conn, t);
    let mut rd = Reader::new();
    let deadline = Instant::now() + Duration::from_secs(6);
    let lease = loop {
        if stop.load(Ordering::Relaxed) || Instant::now() > deadline {
            return Ok(());
        }
        if let Some(q) = rd.next::<Request, _>(&mut stream)? {
            if let Request::Hello {
                version,
                session,
                token,
                name,
                media,
                dur,
            } = q
            {
                if version != WIRE_VERSION {
                    send(
                        &mut stream,
                        &Reply::Error {
                            message: "Upgrade both clients to version 0.5".into(),
                        },
                    )?;
                    return Ok(());
                }
                let result = room
                    .lock()
                    .unwrap()
                    .enter(&token, &session, name, media, dur);
                match result {
                    Ok(l) => break l,
                    Err(e) => {
                        send(&mut stream, &Reply::Error { message: e.into() })?;
                        return Ok(());
                    }
                }
            } else {
                return Ok(());
            }
        }
    };
    let result = (|| {
        send(
            &mut stream,
            &Reply::Welcome {
                id: lease.person.id,
                host: lease.person.host,
            },
        )?;
        let mut last = Instant::now();
        let mut window = last;
        let mut n = 0;
        let mut chat_window = last;
        let mut chats = 0;
        loop {
            if stop.load(Ordering::Relaxed)
                || last.elapsed() > Duration::from_secs(6)
                || !room.lock().unwrap().current(&lease)
            {
                return Ok(());
            }
            if let Some(q) = rd.next::<Request, _>(&mut stream)? {
                last = Instant::now();
                if last.duration_since(window) > Duration::from_secs(1) {
                    window = last;
                    n = 0
                }
                n += 1;
                if n > 40 {
                    return Ok(());
                }
                if matches!(q, Request::Bye) {
                    return Ok(());
                }
                if matches!(q, Request::Say { .. }) {
                    if last.duration_since(chat_window) > Duration::from_secs(1) {
                        chat_window = last;
                        chats = 0
                    }
                    chats += 1;
                    if chats > 8 {
                        return Ok(());
                    }
                }
                let resp = room.lock().unwrap().request(&lease, q);
                if let Some(x) = resp {
                    send(&mut stream, &x)?
                }
            }
        }
    })();
    room.lock().unwrap().leave(&lease);
    stream.conn.send_close_notify();
    let _ = stream.conn.write_tls(&mut stream.sock);
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_media_and_lease() {
        let mut r = Room::new("host".into(), "guest".into());
        let a = "a".repeat(64);
        let ks = secret();
        let gs = secret();
        assert!(r.enter("guest", &gs, "G".into(), a.clone(), 1000).is_err());
        let h = r.enter("host", &ks, "H".into(), a.clone(), 1000).unwrap();
        assert!(r.enter("bad", &gs, "G".into(), a.clone(), 1000).is_err());
        assert!(r
            .enter("guest", &gs, "G".into(), "b".repeat(64), 1000)
            .is_err());
        let g = r.enter("guest", &gs, "G".into(), a.clone(), 1000).unwrap();
        assert!(matches!(
            r.request(
                &g,
                Request::Set {
                    pos: 90,
                    play: true
                }
            ),
            Some(Reply::Error { .. })
        ));
        r.request(
            &h,
            Request::Set {
                pos: 90,
                play: true,
            },
        );
        assert!(r.timeline.play);
        let h2 = r.enter("host", &ks, "H".into(), a.clone(), 1000).unwrap();
        assert_eq!(h.person.id, h2.person.id);
        assert!(!r.current(&h));
        r.leave(&h);
        assert!(r.timeline.play);
        assert!(r.current(&h2));
        r.leave(&h2);
        assert!(!r.timeline.play);
        assert!(r.enter("host", &gs, "H".into(), a, 1000).is_err());
    }
    #[test]
    fn chat_dedup_across_reconnect() {
        let mut r = Room::new("h".into(), "g".into());
        let media = "a".repeat(64);
        let key = secret();
        let _h = r
            .enter("h", &secret(), "Host".into(), media.clone(), 2000)
            .unwrap();
        let g = r
            .enter("g", &key, "Guest".into(), media.clone(), 2000)
            .unwrap();
        let q = Request::Say {
            text: "test".into(),
            tag: 10,
        };
        assert!(matches!(
            r.request(&g, q.clone()),
            Some(Reply::Ack { tag: 10 })
        ));
        r.leave(&g);
        let g2 = r.enter("g", &key, "Guest".into(), media, 2000).unwrap();
        assert_eq!(g.person.id, g2.person.id);
        assert!(matches!(r.request(&g2, q), Some(Reply::Ack { tag: 10 })));
        assert_eq!(r.chat.len(), 1);
    }
    #[test]
    fn accepted_outbox_lost_ack_replays_once_into_same_seat() {
        use crate::chat_outbox::ChatOutbox;
        let mut r = Room::new("h".into(), "g".into());
        let media = "a".repeat(64);
        let key = secret();
        let _h = r
            .enter("h", &secret(), "Host".into(), media.clone(), 2000)
            .unwrap();
        let g = r
            .enter("g", &key, "Guest".into(), media.clone(), 2000)
            .unwrap();
        let mut outbox = ChatOutbox::default();
        assert!(outbox.open_epoch(1));
        outbox.admit("first".into()).unwrap();
        outbox.admit("second".into()).unwrap();
        // Server received first message, but the client never receives this ACK.
        assert!(matches!(
            r.request(&g, outbox.next_attempt(1).unwrap()),
            Some(Reply::Ack { tag: 1 })
        ));
        r.leave(&g);
        outbox.disconnect(1);
        let g2 = r.enter("g", &key, "Guest".into(), media, 2000).unwrap();
        assert_eq!(g.person.id, g2.person.id);
        assert!(outbox.open_epoch(2));
        let replay = outbox.next_attempt(2).unwrap();
        assert!(matches!(
            r.request(&g2, replay),
            Some(Reply::Ack { tag: 1 })
        ));
        assert!(outbox.ack(2, 1));
        assert!(!outbox.ack(2, 1));
        assert_eq!(r.chat.len(), 1);
        assert!(matches!(
            r.request(&g2, outbox.next_attempt(2).unwrap()),
            Some(Reply::Ack { tag: 2 })
        ));
        assert!(outbox.ack(2, 2));
        assert_eq!(outbox.counts().pending, 0);
        assert_eq!(r.chat.len(), 2);
        assert_ne!(r.chat[0].id, r.chat[1].id);
    }
}
