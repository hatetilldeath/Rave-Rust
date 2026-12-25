//! Transport-neutral state consumed by the UI and playback synchronizer.
//! Adapters must not expose their wire messages, credentials or sockets here.
pub use crate::chat_outbox::{ChatSendError, UnconfirmedChat, CHAT_CAPACITY};
use std::{sync::Arc, time::Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomRole {
    Host,
    Viewer,
}

// IDs are stable within a session. Future adapters can map remote IDs to opaque local IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: u64,
    pub name: String,
    pub host: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub id: u64,
    pub from: u64,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct RoomSnapshot {
    pub rev: u64,
    pub pos: u64,
    pub play: bool,
    pub dur: u64,
    pub members: Vec<Member>,
    pub chat: Vec<ChatLine>,
    pub received: Instant,
    pub age_ms: u64,
    pub rtt: u64,
}
impl RoomSnapshot {
    pub fn target(&self) -> u64 {
        self.target_at(Instant::now())
    }
    pub fn target_at(&self, now: Instant) -> u64 {
        self.pos
            .saturating_add(if self.play {
                self.age_ms
                    .saturating_add(now.saturating_duration_since(self.received).as_millis() as u64)
            } else {
                0
            })
            .min(self.dur)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomStatus {
    Connecting,
    Connected,
    Reconnecting,
    MediaMismatch,
    InvitationRejected,
    CertificateMismatch,
    WaitingForHost,
    Other(String),
}

#[derive(Debug, Clone)]
pub struct RoomView {
    pub status: RoomStatus,
    pub role: Option<RoomRole>,
    pub id: Option<u64>,
    pub snapshot: Option<Arc<RoomSnapshot>>,
    pub generation: u64,
    pub pending_chat: usize,
    pub unconfirmed_chat: usize,
    pub chat_accepting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomCommandError {
    NotConnected,
    NotHost,
    QueueUnavailable,
}

impl std::fmt::Display for RoomCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotConnected => "Not connected to room",
            Self::NotHost => "Only the host can control room playback",
            Self::QueueUnavailable => "Room command queue unavailable",
        })
    }
}

/// A connected (or reconnecting) room session. All methods are nonblocking with
/// respect to network I/O. Dropping the session leaves the room; the adapter
/// owns any local server and background workers. A new session starts a new
/// playback generation and must not reuse the previous session's UI state.
pub trait RoomBackend {
    fn view(&self) -> RoomView;
    fn is_connected(&self) -> bool;
    fn set_playback(&self, pos: u64, play: bool) -> Result<(), RoomCommandError>;
    fn try_send_chat(&self, text: String) -> Result<(), ChatSendError>;
    fn send_chat(&self, text: String) -> bool {
        self.try_send_chat(text).is_ok()
    }
    fn unconfirmed_chat_texts(&self) -> Vec<UnconfirmedChat> {
        vec![]
    }
}

pub fn text_ok(x: &str, max: usize) -> bool {
    !x.trim().is_empty()
        && x.chars().count() <= max
        && x.len() <= max * 4
        && !x.chars().any(|c| c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_snapshot_target_does_not_advance() {
        let now = Instant::now();
        let snap = RoomSnapshot {
            rev: 0,
            pos: 700,
            play: false,
            dur: 1200,
            members: vec![],
            chat: vec![],
            received: now,
            age_ms: 500,
            rtt: 100,
        };
        assert_eq!(snap.target(), 700);
        let playing = RoomSnapshot { play: true, ..snap };
        assert_eq!(playing.target(), 1200);
    }
}
