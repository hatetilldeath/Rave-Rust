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
struct Room {
    start: Instant,
    media: Option<String>,
    timeline: Timeline,
    members: Vec<Person>,
    chat: VecDeque<Line>,
    next: u64,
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
            members: vec![],
            chat: VecDeque::new(),
            next: 1,
            lines: 1,
            host_token: h,
            guest_token: g,
        }
    }
    fn enter(
        &mut self,
        token: &str,
        name: String,
        media: String,
        dur: u64,
    ) -> Result<Person, &'static str> {
        let host = equal(token, &self.host_token);
        if !host && !equal(token, &self.guest_token) {
            return Err("Invalid invitation");
        }
        if !text_ok(&name, 24) || !media_ok(&media, dur) {
            return Err("Invalid participant or media");
        }
        if self.members.len() >= PPL {
            return Err("Room full");
        }
        if host && self.members.iter().any(|p| p.host) {
            return Err("Host already connected. Reconnecting...");
        }
        if self.media.is_none() {
            if !host {
                return Err("Host has not selected a video yet");
            }
            self.media = Some(media.clone());
            self.timeline = Timeline::new(dur);
        }
        if self.media.as_ref() != Some(&media) || self.timeline.dur.abs_diff(dur) > 500 {
            return Err("Video differs from the host (SHA-256 or duration)");
        }
        let p = Person {
            id: self.next,
            name,
            host,
        };
        self.next += 1;
        self.members.push(p.clone());
        Ok(p)
    }
    fn leave(&mut self, p: &Person) {
        self.members.retain(|x| x.id != p.id);
        if p.host {
            let now = self.timeline.at(Instant::now());
            self.timeline.set(now, false);
        }
    }
    fn request(&mut self, p: &Person, cmd: Request) -> Option<Reply> {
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
                    members: self.members.clone(),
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
                None
            }
            Request::Say { text } => {
                if !text_ok(&text, 180) {
                    return Some(Reply::Error {
                        message: "Message must be 1-180 characters".into(),
                    });
                }
                self.chat.push_back(Line {
                    id: self.lines,
                    name: p.name.clone(),
                    text: text.trim().to_owned(),
                });
                self.lines += 1;
                while self.chat.len() > CHAT {
                    self.chat.pop_front();
                }
                None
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
        self.stop.store(true, Ordering::Release);
    }
}
fn err(x: impl ToString) -> String {
    x.to_string()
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
pub fn start(bind: SocketAddr) -> Result<Server, String> {
    let mut cert = vec![0u8; 4096];
    let mut key = vec![0u8; 4096];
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

    let config = Arc::new(
        ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
            )
            .map_err(err)?,
    );
    let listener = TcpListener::bind(bind).map_err(err)?;
    let addr = listener.local_addr().map_err(err)?;
    if addr.ip().is_unspecified() {
        return Err("Bind to a concrete local IP, not 0.0.0.0 / ::".into());
    }
    listener.set_nonblocking(true).map_err(err)?;
    let h = secret();
    let g = secret();
    let host = Invite {
        addr,
        token: h.clone(),
        cert: cert.clone(),
    };
    let guest = Invite {
        addr,
        token: g.clone(),
        cert,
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
    t.set_read_timeout(Some(Duration::from_millis(180)))?;
    t.set_write_timeout(Some(Duration::from_secs(2)))?;
    let conn = ServerConnection::new(cfg).map_err(io::Error::other)?;
    let mut stream = StreamOwned::new(conn, t);
    let mut r = Reader::new();
    let deadline = Instant::now() + Duration::from_secs(6);
    let p = loop {
        if stop.load(Ordering::Relaxed) || Instant::now() > deadline {
            return Ok(());
        }
        if let Some(q) = r.next::<Request, _>(&mut stream)? {
            if let Request::Hello {
                token,
                name,
                media,
                dur,
            } = q
            {
                let result = room.lock().unwrap().enter(&token, name, media, dur);
                match result {
                    Ok(p) => break p,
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
    let out = (|| {
        send(
            &mut stream,
            &Reply::Welcome {
                id: p.id,
                host: p.host,
            },
        )?;
        let mut last = Instant::now();
        let mut next_group = last;
        let mut count = 0;
        let mut last_chat = Instant::now() - Duration::from_secs(1);
        loop {
            if stop.load(Ordering::Relaxed) || last.elapsed() > Duration::from_secs(6) {
                return Ok(());
            }
            if let Some(q) = r.next::<Request, _>(&mut stream)? {
                last = Instant::now();
                if last.duration_since(next_group) > Duration::from_secs(1) {
                    count = 0;
                    next_group = last
                }
                count += 1;
                if count > 30 {
                    return Ok(());
                }
                match q {
                    Request::Bye => return Ok(()),
                    Request::Say { .. }
                        if last.duration_since(last_chat) < Duration::from_millis(350) =>
                    {
                        continue
                    }
                    Request::Say { .. } => last_chat = last,
                    _ => {}
                }
                let response = room.lock().unwrap().request(&p, q);
                if let Some(resp) = response {
                    send(&mut stream, &resp)?
                }
            }
        }
    })();
    room.lock().unwrap().leave(&p);
    stream.conn.send_close_notify();
    let _ = stream.conn.write_tls(&mut stream.sock);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_media_limits() {
        let mut r = Room::new("host".into(), "guest".into());
        let a = "a".repeat(64);
        assert!(r.enter("guest", "G".into(), a.clone(), 1000).is_err());
        let h = r.enter("host", "H".into(), a.clone(), 1000).unwrap();
        assert!(r.enter("wrong", "X".into(), a.clone(), 1000).is_err());
        assert!(r.enter("guest", "G".into(), "b".repeat(64), 1000).is_err());
        let g = r.enter("guest", "G".into(), a.clone(), 1000).unwrap();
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
        r.leave(&h);
        assert!(!r.timeline.play);
    }
}
