use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    net::SocketAddr,
    time::Instant,
};
use subtle::ConstantTimeEq;
pub const FRAME: usize = 32768;
pub const PPL: usize = 8;
pub const CHAT: usize = 24;
pub const MAX_DUR: u64 = 24 * 60 * 60 * 1000;
pub fn secret() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut b = [0; 24];
    SystemRandom::new()
        .fill(&mut b)
        .expect("Windows system random");
    hex::encode(b)
}
fn good_secret(x: &str) -> bool {
    x.len() == 48 && x.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn equal(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}
pub fn media_ok(x: &str, d: u64) -> bool {
    x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit()) && d > 0 && d <= MAX_DUR
}
pub fn text_ok(x: &str, max: usize) -> bool {
    !x.trim().is_empty()
        && x.chars().count() <= max
        && x.len() <= max * 4
        && !x.chars().any(|c| c.is_control())
}
pub fn fingerprint(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}
#[derive(Clone)]
pub struct Invite {
    pub addr: SocketAddr,
    pub token: String,
    pub pin: [u8; 32],
}
impl std::fmt::Debug for Invite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Invite")
            .field("addr", &self.addr)
            .field("token", &"[redacted]")
            .finish()
    }
}
impl Invite {
    pub fn encode(&self) -> String {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
        format!(
            "rave-rust://join/{}/{}/{}",
            self.addr,
            B64.encode(hex::decode(&self.token).expect("internal token")),
            B64.encode(self.pin)
        )
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
        let s = s.trim();
        if s.len() > 220 {
            return Err("Invitation is too long or from an old version".into());
        }
        let mut parts = s
            .strip_prefix("rave-rust://join/")
            .ok_or("Invalid Rave-Rust 0.5 invitation")?
            .split('/');
        let addr: SocketAddr = parts
            .next()
            .ok_or("Address missing")?
            .parse()
            .map_err(|_| "Invalid invitation address")?;
        if addr.ip().is_unspecified() || addr.ip().is_multicast() || addr.port() == 0 {
            return Err("Invitation address is not reachable".into());
        }
        let token = B64
            .decode(parts.next().ok_or("Token missing")?)
            .map_err(|_| "Malformed invitation token")?;
        let pin = B64
            .decode(parts.next().ok_or("Fingerprint missing")?)
            .map_err(|_| "Malformed certificate fingerprint")?;
        if parts.next().is_some() || token.len() != 24 || pin.len() != 32 {
            return Err("Invalid invitation length".into());
        }
        Ok(Self {
            addr,
            token: hex::encode(token),
            pin: pin.try_into().map_err(|_| "Invalid fingerprint")?,
        })
    }
}
pub const WIRE_VERSION: u8 = 5;
pub fn valid_session(value: &str) -> bool {
    good_secret(value)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Hello {
        version: u8,
        session: String,
        token: String,
        name: String,
        media: String,
        dur: u64,
    },
    Poll {
        q: u64,
    },
    Set {
        pos: u64,
        play: bool,
    },
    Say {
        tag: u64,
        text: String,
    },
    Bye,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Person {
    pub id: u64,
    pub name: String,
    pub host: bool,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Line {
    pub id: u64,
    pub from: u64,
    pub name: String,
    pub text: String,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Welcome {
        id: u64,
        host: bool,
    },
    State {
        q: u64,
        rev: u64,
        pos: u64,
        play: bool,
        dur: u64,
        clock_ms: u64,
        members: Vec<Person>,
        chat: Vec<Line>,
    },
    Ack {
        tag: u64,
    },
    Error {
        message: String,
    },
}
pub struct Reader {
    pending: Vec<u8>,
}
impl Reader {
    pub fn new() -> Self {
        Self {
            pending: Vec::with_capacity(4096),
        }
    }
    pub fn next<T: serde::de::DeserializeOwned, R: Read>(
        &mut self,
        r: &mut R,
    ) -> io::Result<Option<T>> {
        loop {
            if let Some(i) = self.pending.iter().position(|b| *b == b'\n') {
                if i >= FRAME {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "oversize frame"));
                }
                let value = serde_json::from_slice(&self.pending[..i])
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                self.pending.drain(..=i);
                return Ok(Some(value));
            }
            if self.pending.len() >= FRAME {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "oversize frame"));
            }
            let mut b = [0u8; 4096];
            let nmax = b.len().min(FRAME - self.pending.len());
            match r.read(&mut b[..nmax]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "connection closed",
                    ))
                }
                Ok(n) => self.pending.extend_from_slice(&b[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e),
            }
        }
    }
}
pub fn send<T: Serialize, W: Write>(w: &mut W, x: &T) -> io::Result<()> {
    let mut b = serde_json::to_vec(x)?;
    if b.len() >= FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "oversize frame"));
    }
    b.push(b'\n');
    w.write_all(&b)?;
    w.flush()
}
#[derive(Clone)]
pub struct Timeline {
    pub dur: u64,
    pub position: u64,
    pub play: bool,
    pub revision: u64,
    pub when: Instant,
}
impl Timeline {
    pub fn new(d: u64) -> Self {
        Self {
            dur: d,
            position: 0,
            play: false,
            revision: 0,
            when: Instant::now(),
        }
    }
    pub fn at(&self, now: Instant) -> u64 {
        let elapsed = now.saturating_duration_since(self.when).as_millis() as u64;
        self.position
            .saturating_add(if self.play { elapsed } else { 0 })
            .min(self.dur)
    }
    pub fn set(&mut self, pos: u64, play: bool) {
        self.position = pos.min(self.dur);
        self.play = play && self.position < self.dur;
        self.when = Instant::now();
        self.revision = self.revision.wrapping_add(1)
    }
    pub fn playing(&self, now: Instant) -> bool {
        self.play && self.at(now) < self.dur
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, time::Duration};
    #[test]
    fn bounded_reader() {
        let mut r = Reader::new();
        let mut bytes = Cursor::new(vec![b'x'; FRAME + 20]);
        assert_eq!(
            r.next::<Request, _>(&mut bytes).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
    #[test]
    fn lines() {
        let mut r = Reader::new();
        let mut b = Vec::new();
        send(&mut b, &Request::Poll { q: 7 }).unwrap();
        send(&mut b, &Request::Bye).unwrap();
        let mut c = Cursor::new(b);
        assert!(matches!(
            r.next::<Request, _>(&mut c).unwrap(),
            Some(Request::Poll { q: 7 })
        ));
        assert!(matches!(
            r.next::<Request, _>(&mut c).unwrap(),
            Some(Request::Bye)
        ));
    }
    #[test]
    fn timeline() {
        let mut t = Timeline::new(1000);
        t.set(200, true);
        assert_eq!(t.at(t.when + Duration::from_millis(100)), 300);
        assert!(!t.playing(t.when + Duration::from_secs(2)));
        t.set(1500, true);
        assert_eq!(t.position, 1000);
        assert!(!t.play);
    }
    #[test]
    fn validation() {
        assert!(!text_ok("abc\nx", 24));
        assert!(text_ok("Привет", 24));
        assert!(!media_ok(&"x".repeat(64), 10));
        assert!(!media_ok(&"a".repeat(64), 0));
        assert!(!equal("x", "y"));
    }
    #[test]
    fn invite() {
        let x = Invite {
            addr: "127.0.0.1:39".parse().unwrap(),
            token: secret(),
            pin: [7; 32],
        };
        assert_eq!(Invite::parse(&x.encode()).unwrap().pin, [7; 32]);
        assert!(Invite::parse(&x.encode().replace("127.0.0.1", "0.0.0.0")).is_err());
    }
}
