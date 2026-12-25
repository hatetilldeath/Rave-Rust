use crate::{
    chat_outbox::{
        same_participant, AttemptBudget, ChatOutbox, ChatSendError, UnconfirmedChat, CHAT_CAPACITY,
    },
    protocol::*,
    room::{ChatLine, Member, RoomCommandError, RoomSnapshot},
    trust,
};
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, StreamOwned};
use std::{
    collections::VecDeque,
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
#[derive(Clone)]
pub struct View {
    pub status: String,
    pub role: Option<bool>,
    pub id: Option<u64>,
    pub snapshot: Option<Arc<RoomSnapshot>>,
    pub generation: u64,
    pub pending_chat: usize,
    pub unconfirmed_chat: usize,
    pub chat_accepting: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            status: "Connecting...".into(),
            role: None,
            id: None,
            snapshot: None,
            generation: 0,
            pending_chat: 0,
            unconfirmed_chat: 0,
            chat_accepting: false,
        }
    }
}
struct Queued {
    request: Request,
    generation: Option<u64>,
}
pub struct Client {
    view: Arc<Mutex<View>>,
    tx: SyncSender<Queued>,
    stop: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    chat: Arc<Mutex<ChatOutbox>>,
}
impl Client {
    pub(crate) fn view(&self) -> View {
        // Do not lock both state and outbox at once; never hold either over I/O.
        let mut result = self.view.lock().unwrap().clone();
        let chat = self.chat.lock().unwrap();
        let counts = chat.counts();
        result.pending_chat = counts.pending;
        result.unconfirmed_chat = counts.unconfirmed;
        result.chat_accepting = chat.accepting();
        result
    }
    pub(crate) fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }
    pub(crate) fn set_playback(&self, pos: u64, play: bool) -> Result<(), RoomCommandError> {
        if !self.is_connected() {
            return Err(RoomCommandError::NotConnected);
        }
        let generation = {
            let view = self.view.lock().unwrap();
            if !self.is_connected() {
                return Err(RoomCommandError::NotConnected);
            }
            if view.role != Some(true) {
                return Err(RoomCommandError::NotHost);
            }
            if !view
                .snapshot
                .as_ref()
                .is_some_and(|s| s.received.elapsed() <= Duration::from_secs(2))
            {
                return Err(RoomCommandError::NotConnected);
            }
            view.generation
        };
        self.tx
            .try_send(Queued {
                request: Request::Set { pos, play },
                generation: Some(generation),
            })
            .map_err(|_| RoomCommandError::QueueUnavailable)
    }
    pub(crate) fn reconnect_for_test(&self) -> Result<(), String> {
        let generation = self.view.lock().unwrap().generation;
        self.tx
            .try_send(Queued {
                request: Request::Bye,
                generation: Some(generation),
            })
            .map_err(|e| e.to_string())
    }
    pub fn try_say(&self, text: String) -> Result<(), ChatSendError> {
        self.chat.lock().unwrap().admit(text)
    }
    pub(crate) fn unconfirmed_chat_texts(&self) -> Vec<UnconfirmedChat> {
        self.chat.lock().unwrap().unconfirmed_texts()
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.chat.lock().unwrap().finish();
        self.stop.store(true, Ordering::Release);
    }
}
// Replies must advance poll sequence; equal revision at a new sample is
// valid, but an older revision in the same authenticated generation is not.
#[derive(Default)]
struct RevisionFence {
    q: u64,
    rev: Option<u64>,
}
impl RevisionFence {
    fn accept(&mut self, q: u64, rev: u64) -> bool {
        if q <= self.q || self.rev.is_some_and(|prev| rev < prev) {
            return false;
        }
        self.q = q;
        self.rev = Some(rev);
        true
    }
}
struct Clock {
    origin: Instant,
    history: VecDeque<(u64, i64)>,
    offset: Option<i64>,
    rtt: u64,
}
impl Clock {
    fn new() -> Self {
        Self {
            origin: Instant::now(),
            history: VecDeque::new(),
            offset: None,
            rtt: 0,
        }
    }
    fn reply(&mut self, sent: Instant, now: Instant, server: u64) -> (u64, u64) {
        let local = now.saturating_duration_since(self.origin).as_millis() as i64;
        let rtt = now.saturating_duration_since(sent).as_millis() as u64;
        let estimate = server as i64 + rtt as i64 / 2 - local;
        self.history.push_back((rtt, estimate));
        if self.history.len() > 24 {
            self.history.pop_front();
        }
        let best = self.history.iter().min_by_key(|x| x.0).unwrap().1;
        self.offset = Some(match self.offset {
            None => best,
            Some(old) if (old - best).abs() > 100 => best,
            Some(old) => (old * 3 + best) / 4,
        });
        self.rtt = if self.rtt == 0 {
            rtt
        } else {
            (self.rtt * 3 + rtt) / 4
        };
        let age = (local + self.offset.unwrap() - server as i64).clamp(0, 1500) as u64;
        (age, self.rtt)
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
    let chat = Arc::new(Mutex::new(ChatOutbox::default()));
    let worker_chat = chat.clone();
    thread::spawn(move || {
        let cfg = match trust::config(inv.pin) {
            Ok(x) => Arc::new(x),
            Err(e) => {
                view.lock().unwrap().status = format!("TLS configuration error: {e}");
                worker_chat.lock().unwrap().finish();
                return;
            }
        };
        let session_key = secret();
        let mut generation = 0;
        let mut delay = 250u64;
        let mut last_fast_retry: Option<Instant> = None;
        let mut chat_rate = AttemptBudget::new(CHAT_CAPACITY);
        while !exiting.load(Ordering::Acquire) {
            generation += 1;
            let result = session(
                &inv,
                &session_key,
                &name,
                &media,
                dur,
                cfg.clone(),
                &rx,
                &view,
                &exiting,
                &c,
                generation,
                &worker_chat,
                &mut chat_rate,
            );
            worker_chat.lock().unwrap().disconnect(generation);
            let had_connection = c.swap(false, Ordering::AcqRel);
            // A previously healthy socket can be retried promptly once.
            // Failed TLS/Hello/no-snapshot attempts and rapid flaps retain
            // bounded exponential backoff; never replay playback controls.
            let healthy = had_connection
                && view
                    .lock()
                    .unwrap()
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| s.received.elapsed() <= Duration::from_secs(2));
            let now = Instant::now();
            if healthy
                && last_fast_retry.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(3))
            {
                delay = 120;
                last_fast_retry = Some(now);
            } else if had_connection {
                delay = delay.max(250);
            }
            while rx.try_recv().is_ok() {} // only stale playback commands, never chat
            let mut state = view.lock().unwrap();
            state.role = None;
            state.snapshot = None;
            state.generation = generation;
            state.status = match &result {
                Err(e) => format!("{e} - reconnecting"),
                Ok(()) => "Disconnected".into(),
            };
            drop(state);
            if exiting.load(Ordering::Relaxed) {
                break;
            }
            if let Err(Failure::Fatal(e)) = result {
                view.lock().unwrap().status = e;
                break;
            }
            let until = Instant::now() + Duration::from_millis(delay);
            while Instant::now() < until && !exiting.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(40))
            }
            delay = (delay * 2).clamp(250, 2200);
        }
        worker_chat.lock().unwrap().finish();
        c.store(false, Ordering::Release);
    });
    Client {
        view: v,
        tx,
        stop,
        connected,
        chat,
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
        if e.get_ref()
            .and_then(|x| x.downcast_ref::<rustls::Error>())
            .is_some_and(|x| matches!(x, rustls::Error::InvalidCertificate(_)))
        {
            return Self::Fatal("Invitation certificate mismatch (TLS identity)".into());
        }
        Self::Retry(e.to_string())
    }
}
#[allow(clippy::too_many_arguments)]
fn session(
    i: &Invite,
    session_key: &str,
    name: &str,
    media: &str,
    dur: u64,
    cfg: Arc<ClientConfig>,
    rx: &Receiver<Queued>,
    view: &Arc<Mutex<View>>,
    stop: &AtomicBool,
    connected: &AtomicBool,
    generation: u64,
    chat: &Arc<Mutex<ChatOutbox>>,
    chat_rate: &mut AttemptBudget,
) -> Result<(), Failure> {
    let mut sock = TcpStream::connect_timeout(&i.addr, Duration::from_secs(2))?;
    sock.set_nodelay(true)?;
    sock.set_read_timeout(Some(Duration::from_millis(900)))?;
    sock.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut conn =
        ClientConnection::new(cfg, ServerName::try_from("room.rave-rust.invalid").unwrap())
            .map_err(|e| Failure::Fatal(e.to_string()))?;
    let deadline = Instant::now() + Duration::from_secs(6);
    while conn.is_handshaking() {
        if stop.load(Ordering::Relaxed) || Instant::now() > deadline {
            return Err(Failure::Retry("TLS handshake timeout".into()));
        }
        conn.complete_io(&mut sock)?;
    }
    sock.set_read_timeout(Some(Duration::from_millis(35)))?;
    let mut stream = StreamOwned::new(conn, sock);
    let mut rd = Reader::new();
    send(
        &mut stream,
        &Request::Hello {
            version: WIRE_VERSION,
            session: session_key.into(),
            token: i.token.clone(),
            name: name.into(),
            media: media.into(),
            dur,
        },
    )?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let (id, host) = loop {
        if Instant::now() > deadline || stop.load(Ordering::Relaxed) {
            return Err(Failure::Retry("Room authentication timeout".into()));
        }
        match rd.next::<Reply, _>(&mut stream)? {
            Some(Reply::Welcome { id, host }) => break (id, host),
            Some(Reply::Error { message })
                if message.contains("Host has not") || message.contains("already connected") =>
            {
                return Err(Failure::Retry(message))
            }
            Some(Reply::Error { message }) => return Err(Failure::Fatal(message)),
            Some(_) => return Err(Failure::Fatal("Bad room handshake".into())),
            None => {}
        }
    };
    {
        let previous_id = view.lock().unwrap().id;
        if !same_participant(previous_id, id) {
            return Err(Failure::Fatal("Room session expired; join again".into()));
        }
    }
    if !chat.lock().unwrap().open_epoch(generation) {
        return Err(Failure::Fatal("Chat session ended".into()));
    }
    {
        let mut v = view.lock().unwrap();
        v.role = Some(host);
        v.id = Some(id);
        v.status = if host {
            "Connected host".into()
        } else {
            "Connected viewer".into()
        };
        v.generation = generation;
        v.snapshot = None;
    }
    connected.store(true, Ordering::Release);
    let mut last = Instant::now();
    let mut next = last;
    let mut seq = 0u64;
    let mut fence = RevisionFence::default();
    let mut pings: VecDeque<(u64, Instant)> = VecDeque::new();
    let mut clock = Clock::new();
    // Leave headroom for 10 Poll/s + one Hello and Bye against server cap 40.
    let mut command_rate = AttemptBudget::new(28);
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = send(&mut stream, &Request::Bye);
            return Ok(());
        }
        if last.elapsed() > Duration::from_secs(3) {
            return Err(Failure::Retry("Room timed out".into()));
        }
        for _ in 0..12 {
            if stop.load(Ordering::Acquire) {
                let _ = send(&mut stream, &Request::Bye);
                return Ok(());
            }
            if !command_rate.ready(Instant::now()) {
                break;
            }
            match rx.try_recv() {
                Ok(q) => {
                    if q.generation.is_some_and(|epoch| epoch != generation) {
                        continue;
                    }
                    // Mixed command channel is exclusively Set/Bye.
                    debug_assert!(matches!(q.request, Request::Set { .. } | Request::Bye));
                    command_rate.mark(Instant::now());
                    send(&mut stream, &q.request)?
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if Instant::now() >= next {
            let now = Instant::now();
            seq += 1;
            send(&mut stream, &Request::Poll { q: seq })?;
            pings.push_back((seq, now));
            while pings.len() > 24 {
                pings.pop_front();
            }
            next = now + Duration::from_millis(110);
        }
        // Playback and due Poll always get their turn first. Do not sleep
        // for a chat rate limit or consume an untransmitted outbox item.
        for _ in 0..4 {
            if stop.load(Ordering::Acquire) {
                break;
            }
            let now = Instant::now();
            if !chat_rate.ready(now) || !command_rate.ready(now) {
                break;
            }
            let attempt = { chat.lock().unwrap().next_attempt(generation) };
            let Some(request) = attempt else { break };
            let now = Instant::now();
            chat_rate.mark(now);
            command_rate.mark(now);
            // Even ambiguous send failure leaves the exact original tag queued.
            send(&mut stream, &request)?;
        }
        match rd.next::<Reply, _>(&mut stream)? {
            Some(Reply::State {
                q,
                rev,
                pos,
                play,
                dur,
                clock_ms,
                members,
                chat,
            }) => {
                if members.len() > PPL
                    || chat.len() > CHAT
                    || dur == 0
                    || dur > MAX_DUR
                    || pos > dur
                    || clock_ms > 365 * 24 * 60 * 60 * 1000
                {
                    return Err(Failure::Fatal("Invalid room snapshot".into()));
                }
                let Some(ind) = pings.iter().position(|x| x.0 == q) else {
                    continue;
                };
                let (_, sent) = pings.remove(ind).unwrap();
                if sent.elapsed() > Duration::from_secs(2) || !fence.accept(q, rev) {
                    continue;
                }
                let now = Instant::now();
                let (age, rtt) = clock.reply(sent, now, clock_ms);
                last = now;
                let mut v = view.lock().unwrap();
                v.status = format!(
                    "Connected {} {} ms",
                    if host { "host" } else { "viewer" },
                    rtt
                );
                v.snapshot = Some(Arc::new(RoomSnapshot {
                    rev,
                    pos,
                    play,
                    dur,
                    members: members
                        .into_iter()
                        .map(|p| Member {
                            id: p.id,
                            name: p.name,
                            host: p.host,
                        })
                        .collect(),
                    chat: chat
                        .into_iter()
                        .map(|l| ChatLine {
                            id: l.id,
                            from: l.from,
                            name: l.name,
                            text: l.text,
                        })
                        .collect(),
                    received: now,
                    age_ms: age,
                    rtt,
                }));
            }
            Some(Reply::Ack { tag }) => {
                chat.lock().unwrap().ack(generation, tag);
            }
            Some(Reply::Error { message }) => {
                // Wire v5 errors carry no chat tag. Never release an outbox
                // entry on such a reply, and never replay after a replaced seat.
                if message == "Session replaced by a newer connection"
                    || message == "Message must be 1-180 characters"
                    || message == "Unexpected request"
                {
                    return Err(Failure::Fatal(message));
                }
                view.lock().unwrap().status = message;
            }
            Some(_) => return Err(Failure::Fatal("Invalid room message".into())),
            None => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_low_rtt_offset_deweights_jitter() {
        let start = Instant::now();
        let mut c = Clock {
            origin: start,
            history: VecDeque::new(),
            offset: None,
            rtt: 0,
        };
        let (age, _) = c.reply(start, start + Duration::from_millis(80), 500);
        assert_eq!(age, 40);
        let (age, _) = c.reply(
            start + Duration::from_millis(110),
            start + Duration::from_millis(260),
            610,
        );
        assert_eq!(age, 110); // server clock at snapshot, not at receive
    }
}

#[cfg(test)]
mod revision_fence_tests {
    use super::*;
    #[test]
    fn rejects_stale_and_accepts_fresh_equal_revision() {
        let mut f = RevisionFence::default();
        assert!(f.accept(1, 2));
        assert!(!f.accept(1, 9));
        assert!(!f.accept(2, 1));
        assert!(f.accept(3, 2));
        assert!(f.accept(4, 3));
        let mut next = RevisionFence::default();
        assert!(next.accept(1, 0));
    }
}
