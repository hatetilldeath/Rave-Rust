use crate::protocol::*;
use rustls::{
    pki_types::{CertificateDer, ServerName},
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
};
use std::{
    io,
    net::TcpStream,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender, TryRecvError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub rev: u64,
    pub pos: u64,
    pub play: bool,
    pub dur: u64,
    pub members: Vec<Person>,
    pub chat: Vec<Line>,
    pub received: Instant,
    pub rtt: u64,
}
impl Snapshot {
    pub fn target(&self) -> u64 {
        self.pos
            .saturating_add(if self.play {
                self.rtt / 2 + self.received.elapsed().as_millis() as u64
            } else {
                0
            })
            .min(self.dur)
    }
}
#[derive(Clone)]
pub struct View {
    pub status: String,
    pub role: Option<bool>,
    pub snapshot: Option<Snapshot>,
    pub generation: u64,
}
impl Default for View {
    fn default() -> Self {
        Self {
            status: "Connecting...".into(),
            role: None,
            snapshot: None,
            generation: 0,
        }
    }
}
pub struct Client {
    pub view: Arc<Mutex<View>>,
    pub tx: SyncSender<Request>,
    stop: Arc<AtomicBool>,
    pub connected: Arc<AtomicBool>,
}
impl Drop for Client {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
pub fn connect(inv: Invite, name: String, media: String, dur: u64) -> Client {
    let (tx, rx) = sync_channel(24);
    let v = Arc::new(Mutex::new(View::default()));
    let view = v.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let exiting = stop.clone();
    let connected = Arc::new(AtomicBool::new(false));
    let c = connected.clone();
    thread::spawn(move || {
        let mut roots = RootCertStore::empty();
        if roots.add(CertificateDer::from(inv.cert.clone())).is_err() {
            view.lock().unwrap().status = "Invalid invitation certificate".into();
            return;
        }
        let cfg = Arc::new(
            ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let mut delay = 250;
        let mut generation = 0;
        while !exiting.load(Ordering::Acquire) {
            generation += 1;
            let result = session(
                &inv,
                &name,
                &media,
                dur,
                cfg.clone(),
                &rx,
                &view,
                &exiting,
                &c,
                generation,
            );
            c.store(false, Ordering::Release);
            while rx.try_recv().is_ok() {} // stale controls must not replay after reconnect
            let mut v = view.lock().unwrap();
            v.role = None;
            v.snapshot = None;
            v.generation = generation;
            v.status = match &result {
                Err(e) => format!("{} — reconnecting", e),
                Ok(()) => "Disconnected".into(),
            };
            drop(v);
            if exiting.load(Ordering::Relaxed) {
                break;
            }
            if let Err(Failure::Fatal(e)) = result {
                view.lock().unwrap().status = e;
                break;
            }
            let until = Instant::now() + Duration::from_millis(delay);
            while Instant::now() < until && !exiting.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(50))
            }
            delay = (delay * 2).min(2200);
        }
    });
    Client {
        view: v,
        tx,
        stop,
        connected,
    }
}
#[derive(Debug)]
enum Failure {
    Retry(String),
    Fatal(String),
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Retry(s) | Self::Fatal(s) => write!(f, "{s}"),
        }
    }
}
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Retry(e.to_string())
    }
}
#[allow(clippy::too_many_arguments)]
fn session(
    i: &Invite,
    name: &str,
    media: &str,
    dur: u64,
    cfg: Arc<ClientConfig>,
    rx: &Receiver<Request>,
    view: &Arc<Mutex<View>>,
    stop: &AtomicBool,
    connected: &AtomicBool,
    generation: u64,
) -> Result<(), Failure> {
    let sock = TcpStream::connect_timeout(&i.addr, Duration::from_millis(1700))?;
    sock.set_nodelay(true)?;
    sock.set_read_timeout(Some(Duration::from_millis(160)))?;
    sock.set_write_timeout(Some(Duration::from_secs(2)))?;
    let conn = ClientConnection::new(cfg, ServerName::try_from("room.rave-rust.invalid").unwrap())
        .map_err(|e| Failure::Fatal(e.to_string()))?;
    let mut s = StreamOwned::new(conn, sock);
    let mut r = Reader::new();
    send(
        &mut s,
        &Request::Hello {
            token: i.token.clone(),
            name: name.into(),
            media: media.into(),
            dur,
        },
    )?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let (id, host) = loop {
        if Instant::now() > deadline || stop.load(Ordering::Relaxed) {
            return Err(Failure::Retry("Authentication timeout".into()));
        }
        match r.next::<Reply, _>(&mut s)? {
            Some(Reply::Welcome { id, host }) => break (id, host),
            Some(Reply::Error { message }) => {
                if message.contains("Host has not") || message.contains("already connected") {
                    return Err(Failure::Retry(message));
                }
                return Err(Failure::Fatal(message));
            }
            Some(_) => return Err(Failure::Fatal("Bad room handshake".into())),
            None => {}
        }
    };
    connected.store(true, Ordering::Release);
    {
        let mut v = view.lock().unwrap();
        v.role = Some(host);
        v.status = if host {
            "Connected · host".into()
        } else {
            "Connected · viewer".into()
        };
        v.snapshot = None;
        v.generation = generation;
    }
    let _ = id;
    let mut last = Instant::now();
    let mut next = last;
    let mut seq = 0;
    let mut ping: Option<(u64, Instant)> = None;
    let mut rtt = 0u64;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = send(&mut s, &Request::Bye);
            return Ok(());
        }
        if last.elapsed() > Duration::from_secs(3) {
            return Err(Failure::Retry("Room timed out".into()));
        }
        for _ in 0..12 {
            match rx.try_recv() {
                Ok(x) => send(&mut s, &x)?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if Instant::now() >= next {
            seq += 1;
            let now = Instant::now();
            send(&mut s, &Request::Poll { q: seq })?;
            ping = Some((seq, now));
            next = now + Duration::from_millis(125);
        }
        match r.next::<Reply, _>(&mut s)? {
            Some(Reply::State {
                q,
                rev,
                pos,
                play,
                dur,
                clock_ms: _,
                members,
                chat,
            }) => {
                if members.len() > PPL || chat.len() > CHAT || dur == 0 || pos > dur {
                    return Err(Failure::Fatal("Invalid room snapshot".into()));
                }
                if let Some((expected, t)) = ping {
                    if q == expected {
                        let current = t.elapsed().as_millis() as u64;
                        rtt = if rtt == 0 {
                            current
                        } else {
                            (rtt * 3 + current) / 4
                        };
                        ping = None;
                    }
                }
                last = Instant::now();
                let mut v = view.lock().unwrap();
                v.status = format!(
                    "Connected · {} · {} ms",
                    if host { "host" } else { "viewer" },
                    rtt
                );
                v.snapshot = Some(Snapshot {
                    rev,
                    pos,
                    play,
                    dur,
                    members,
                    chat,
                    received: last,
                    rtt: rtt.min(1000),
                });
            }
            Some(Reply::Error { message }) => view.lock().unwrap().status = message,
            Some(_) => return Err(Failure::Fatal("Invalid room message".into())),
            None => {}
        }
    }
}
