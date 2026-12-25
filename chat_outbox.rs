//! Proposed isolated v0.14+ chat admission module.
//! Integrate only with Rave-Rust's own backend. No I/O under the containing Mutex.
//! All queue admission is linearized by the caller's single Mutex<ChatOutbox>.
//! The oldest outstanding item keeps its tag across reconnects until an exact ACK.
use crate::{protocol::Request, room::text_ok};
use std::{
    collections::VecDeque,
    fmt,
    time::{Duration, Instant},
};

pub const CHAT_CAPACITY: usize = 8;
const ATTEMPT_WINDOW: Duration = Duration::from_millis(1050);

/// Single network worker, monotonic timestamps. No sleeping or I/O.
/// Use one lasting instance (limit 8) across ALL generations for Say attempts,
/// including replay. A per-stream command instance (limit 28) covers Set/Say,
/// leaving 10 Poll + Hello + Bye headroom against the current 40/s server cap.
pub(crate) struct AttemptBudget {
    max: usize,
    attempts: VecDeque<Instant>,
}
impl AttemptBudget {
    pub(crate) fn new(max: usize) -> Self {
        assert!(max > 0);
        Self {
            max,
            attempts: VecDeque::new(),
        }
    }
    pub(crate) fn ready(&mut self, now: Instant) -> bool {
        while self
            .attempts
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= ATTEMPT_WINDOW)
        {
            self.attempts.pop_front();
        }
        self.attempts.len() < self.max
    }
    /// Only call for an actual next request, immediately BEFORE socket write.
    /// An ambiguous failed write conservatively consumes the attempt.
    pub(crate) fn mark(&mut self, now: Instant) {
        debug_assert!(self.ready(now));
        self.attempts.push_back(now);
    }
}

pub(crate) fn same_participant(previous: Option<u64>, current: u64) -> bool {
    current != 0 && previous.is_none_or(|id| id == current)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSendError {
    InvalidText,
    NotConnected,
    Full,
    SessionEnded,
    TagExhausted,
}
impl fmt::Display for ChatSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidText => "Message must contain 1-180 characters",
            Self::NotConnected => "Chat is reconnecting",
            Self::Full => "Chat queue is full",
            Self::SessionEnded => "Room session has ended",
            Self::TagExhausted => "Room chat sequence exhausted",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Offline,
    Online(u64),
    Terminal,
}

#[derive(Debug)]
struct Entry {
    tag: u64,
    text: String,
    attempted_epoch: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChatCounts {
    /// Accepted from the user but without a matching server ACK.
    /// Includes messages not yet handed to the socket.
    pub pending: usize,
    /// Session terminated before confirmation. These are not automatically retried.
    pub unconfirmed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnconfirmedChat {
    pub text: String,
    /// If true, delivery may have happened and a manual resend could duplicate it.
    pub may_have_delivered: bool,
}

#[derive(Debug)]
pub(crate) struct ChatOutbox {
    phase: Phase,
    last_epoch: u64,
    next_tag: Option<u64>,
    queue: VecDeque<Entry>,
}

impl Default for ChatOutbox {
    fn default() -> Self {
        Self {
            phase: Phase::Offline,
            last_epoch: 0,
            next_tag: Some(1),
            queue: VecDeque::new(),
        }
    }
}

impl ChatOutbox {
    /// Reserve a slot AND save its text in the same critical section.
    /// No independent pending counter and no second fallible channel enqueue.
    pub(crate) fn admit(&mut self, text: String) -> Result<(), ChatSendError> {
        if !text_ok(&text, 180) {
            return Err(ChatSendError::InvalidText);
        }
        match self.phase {
            Phase::Offline => return Err(ChatSendError::NotConnected),
            Phase::Terminal => return Err(ChatSendError::SessionEnded),
            Phase::Online(_) => {}
        }
        if self.queue.len() >= CHAT_CAPACITY {
            return Err(ChatSendError::Full);
        }
        let tag = self.next_tag.ok_or(ChatSendError::TagExhausted)?;
        self.next_tag = tag.checked_add(1);
        self.queue.push_back(Entry {
            tag,
            text,
            attempted_epoch: None,
        });
        Ok(())
    }

    /// Only after authenticated Welcome and the stable participant-ID check.
    /// Return false for a stale generation or terminal session.
    pub(crate) fn open_epoch(&mut self, epoch: u64) -> bool {
        if self.phase != Phase::Offline || epoch <= self.last_epoch {
            return false;
        }
        self.last_epoch = epoch;
        self.phase = Phase::Online(epoch);
        true
    }

    /// Stop admission on disconnect; all existing entries remain in FIFO order.
    pub(crate) fn disconnect(&mut self, epoch: u64) {
        if self.phase == Phase::Online(epoch) {
            self.phase = Phase::Offline;
        }
    }

    /// Call with the mutex held, release mutex, THEN send this Request.
    /// Mark before socket write: an ambiguous failure must retain its original tag.
    /// New epochs naturally replay all unacknowledged entries in FIFO order.
    pub(crate) fn next_attempt(&mut self, epoch: u64) -> Option<Request> {
        if self.phase != Phase::Online(epoch) {
            return None;
        }
        let entry = self
            .queue
            .iter_mut()
            .find(|e| e.attempted_epoch != Some(epoch))?;
        entry.attempted_epoch = Some(epoch);
        Some(Request::Say {
            tag: entry.tag,
            text: entry.text.clone(),
        })
    }

    /// Duplicate, unknown, premature or wrong-epoch ACK releases no capacity.
    /// An acknowledged tag is removed exactly once.
    pub(crate) fn ack(&mut self, epoch: u64, tag: u64) -> bool {
        if self.phase != Phase::Online(epoch) {
            return false;
        }
        let Some(pos) = self
            .queue
            .iter()
            .position(|e| e.tag == tag && e.attempted_epoch == Some(epoch))
        else {
            return false;
        };
        self.queue.remove(pos);
        true
    }

    /// Worker exited permanently (including terminal authentication failure).
    /// Keep outstanding text for explicit user recovery until session is dropped.
    /// Never claim it delivered and never auto replay it into another session.
    pub(crate) fn finish(&mut self) {
        self.phase = Phase::Terminal;
    }

    pub(crate) fn accepting(&self) -> bool {
        matches!(self.phase, Phase::Online(_))
    }

    pub(crate) fn counts(&self) -> ChatCounts {
        if self.phase == Phase::Terminal {
            ChatCounts {
                pending: 0,
                unconfirmed: self.queue.len(),
            }
        } else {
            ChatCounts {
                pending: self.queue.len(),
                unconfirmed: 0,
            }
        }
    }

    /// Clone only on explicit user recovery/copy, not every UI tick.
    pub(crate) fn unconfirmed_texts(&self) -> Vec<UnconfirmedChat> {
        if self.phase != Phase::Terminal {
            return vec![];
        }
        self.queue
            .iter()
            .map(|e| UnconfirmedChat {
                text: e.text.clone(),
                may_have_delivered: e.attempted_epoch.is_some(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn say(req: Request) -> (u64, String) {
        if let Request::Say { tag, text } = req {
            (tag, text)
        } else {
            panic!("expected chat request")
        }
    }

    #[test]
    fn nine_rapid_attempts_reserve_only_eight_even_before_worker_runs() {
        let mut q = ChatOutbox::default();
        assert!(q.open_epoch(1));
        for n in 1..=CHAT_CAPACITY {
            assert_eq!(q.admit(format!("m{n}")), Ok(()));
        }
        assert_eq!(q.admit("ninth draft".into()), Err(ChatSendError::Full));
        assert_eq!(q.counts().pending, CHAT_CAPACITY);
        // Premature or unknown ACK never frees a slot.
        assert!(!q.ack(1, 1));
        assert!(!q.ack(1, 99));
        assert_eq!(q.counts().pending, CHAT_CAPACITY);
        for n in 1..=CHAT_CAPACITY {
            assert_eq!(say(q.next_attempt(1).unwrap()), (n as u64, format!("m{n}")));
        }
        assert!(q.next_attempt(1).is_none());
        assert!(q.ack(1, 1));
        assert!(!q.ack(1, 1));
        assert_eq!(q.counts().pending, CHAT_CAPACITY - 1);
        assert_eq!(q.admit("ninth draft".into()), Ok(()));
        assert_eq!(say(q.next_attempt(1).unwrap()), (9, "ninth draft".into()));
        for n in 2..=9 {
            assert!(q.ack(1, n));
        }
        assert_eq!(q.counts(), ChatCounts::default());
    }

    #[test]
    fn concurrent_producers_cannot_overbook() {
        let q = Arc::new(Mutex::new(ChatOutbox::default()));
        assert!(q.lock().unwrap().open_epoch(1));
        let joins = (0..32)
            .map(|n| {
                let q = q.clone();
                std::thread::spawn(move || q.lock().unwrap().admit(format!("m{n}")).is_ok())
            })
            .collect::<Vec<_>>();
        let accepted = joins
            .into_iter()
            .map(|j| j.join().unwrap() as usize)
            .sum::<usize>();
        assert_eq!(accepted, CHAT_CAPACITY);
        assert_eq!(q.lock().unwrap().counts().pending, CHAT_CAPACITY);
    }

    #[test]
    fn reconnect_keeps_original_tags_and_ignores_stale_ack() {
        let mut q = ChatOutbox::default();
        assert_eq!(q.admit("draft".into()), Err(ChatSendError::NotConnected));
        assert!(q.open_epoch(3));
        for text in ["m1", "m2", "m3"] {
            q.admit(text.into()).unwrap();
        }
        let first = say(q.next_attempt(3).unwrap());
        let second = say(q.next_attempt(3).unwrap());
        // Receiver accepted m1 but its ACK was lost; m2 may also be in flight,
        // and m3 has not been sent at all.
        q.disconnect(3);
        assert_eq!(
            q.admit("disconnected draft".into()),
            Err(ChatSendError::NotConnected)
        );
        assert_eq!(q.counts().pending, 3);
        assert!(q.next_attempt(3).is_none());
        assert!(!q.ack(3, first.0));
        assert!(q.open_epoch(4));
        assert!(!q.ack(3, first.0));
        assert!(!q.ack(4, first.0)); // not attempted in epoch 4 yet
        assert_eq!(say(q.next_attempt(4).unwrap()), first);
        assert_eq!(say(q.next_attempt(4).unwrap()), second);
        assert_eq!(say(q.next_attempt(4).unwrap()), (3, "m3".into()));
        assert!(q.next_attempt(4).is_none());
        assert!(q.ack(4, 1));
        assert!(!q.ack(4, 1));
        assert!(q.ack(4, 2));
        assert!(q.ack(4, 3));
        assert_eq!(q.counts(), ChatCounts::default());
        assert!(!q.open_epoch(4));
    }

    #[test]
    fn permanent_failure_closes_admission_and_preserves_unconfirmed_text() {
        let mut q = ChatOutbox::default();
        assert!(q.open_epoch(1));
        q.admit("might have reached host".into()).unwrap();
        q.admit("still local".into()).unwrap();
        let _ = q.next_attempt(1).unwrap();
        q.finish();
        assert_eq!(
            q.counts(),
            ChatCounts {
                pending: 0,
                unconfirmed: 2
            }
        );
        assert_eq!(
            q.admit("rejected draft".into()),
            Err(ChatSendError::SessionEnded)
        );
        assert!(!q.open_epoch(2));
        assert!(q.next_attempt(1).is_none());
        assert!(!q.ack(1, 1));
        assert_eq!(
            q.unconfirmed_texts(),
            vec![
                UnconfirmedChat {
                    text: "might have reached host".into(),
                    may_have_delivered: true
                },
                UnconfirmedChat {
                    text: "still local".into(),
                    may_have_delivered: false
                },
            ]
        );
    }

    #[test]
    fn fast_acks_do_not_bypass_say_rate_budget() {
        let mut q = ChatOutbox::default();
        let mut rate = AttemptBudget::new(CHAT_CAPACITY);
        let at = Instant::now();
        assert!(q.open_epoch(1));
        // ACKs free outbox capacity immediately, but not network attempt budget.
        for n in 1..=8 {
            q.admit(format!("m{n}")).unwrap();
            assert!(rate.ready(at));
            rate.mark(at);
            assert_eq!(say(q.next_attempt(1).unwrap()).0, n);
            assert!(q.ack(1, n));
        }
        q.admit("ninth accepted locally".into()).unwrap();
        assert_eq!(q.counts().pending, 1);
        assert!(!rate.ready(at + Duration::from_millis(1049)));
        // Worker must not call next_attempt until rate.ready: accepted text stays queued.
        let after = at + ATTEMPT_WINDOW;
        assert!(rate.ready(after));
        rate.mark(after);
        assert_eq!(
            say(q.next_attempt(1).unwrap()),
            (9, "ninth accepted locally".into())
        );
        assert!(q.ack(1, 9));
    }

    #[test]
    fn reconnect_uses_same_rate_window_and_same_participant_or_stops() {
        let mut q = ChatOutbox::default();
        let mut rate = AttemptBudget::new(CHAT_CAPACITY);
        let at = Instant::now();
        assert!(q.open_epoch(1));
        for n in 1..=8 {
            q.admit(format!("m{n}")).unwrap();
            assert!(rate.ready(at));
            rate.mark(at);
            assert_eq!(say(q.next_attempt(1).unwrap()).0, n);
        }
        assert!(q.ack(1, 1));
        q.disconnect(1);
        assert!(same_participant(Some(42), 42));
        assert!(!same_participant(Some(42), 43));
        assert!(!same_participant(None, 0));
        assert!(q.open_epoch(2));
        assert!(!rate.ready(at + Duration::from_millis(120)));
        assert!(!q.ack(1, 2));
        let after = at + ATTEMPT_WINDOW;
        assert!(rate.ready(after));
        rate.mark(after);
        assert_eq!(say(q.next_attempt(2).unwrap()).0, 2);
        assert!(q.ack(2, 2));
        // On changed Welcome ID, worker calls finish before opening next epoch.
        q.disconnect(2);
        if !same_participant(Some(42), 43) {
            q.finish();
        }
        assert!(!q.open_epoch(3));
        assert!(q.next_attempt(3).is_none());
        assert_eq!(q.counts().unconfirmed, 6);
    }

    #[test]
    fn invalid_text_and_tag_exhaustion_neither_consume_slot_nor_wrap() {
        let mut q = ChatOutbox::default();
        assert!(q.open_epoch(1));
        assert_eq!(q.admit(" ".into()), Err(ChatSendError::InvalidText));
        assert_eq!(q.admit("bad\ntext".into()), Err(ChatSendError::InvalidText));
        assert_eq!(q.counts().pending, 0);
        q.next_tag = Some(u64::MAX);
        assert_eq!(q.admit("last tag".into()), Ok(()));
        assert_eq!(
            q.admit("must not wrap".into()),
            Err(ChatSendError::TagExhausted)
        );
        assert_eq!(say(q.next_attempt(1).unwrap()).0, u64::MAX);
        assert!(q.ack(1, u64::MAX));
        assert_eq!(q.counts().pending, 0);
    }
}
