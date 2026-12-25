//! Generation-scoped host input projection. Keep user intent separate from
//! decoder lag. A pending expectation is never replayed across a disconnect.
use crate::room::{RoomCommandError, RoomRole, RoomView};
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
pub enum Control {
    Toggle,
    Back,
    Forward,
    Seek(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct Intent {
    generation: u64,
    revision: u64,
    pub pos: u64,
    pub play: bool,
    dur: u64,
    at: Instant,
}

impl Intent {
    fn projected(self, now: Instant) -> (u64, bool) {
        let elapsed = now.saturating_duration_since(self.at).as_millis() as u64;
        let pos = self
            .pos
            .saturating_add(if self.play { elapsed } else { 0 })
            .min(self.dur);
        (pos, self.play && pos < self.dur)
    }
}

#[derive(Default)]
pub struct HostControls {
    pending: Option<Intent>,
}

impl HostControls {
    // A host is not ready on Welcome alone; wait for a fresh room snapshot.
    // A successful queue entry predicts a revision floor, not a server ACK.
    fn base(&mut self, view: &RoomView, connected: bool, now: Instant) -> Option<Intent> {
        let snapshot = view
            .snapshot
            .as_ref()
            .filter(|s| now.saturating_duration_since(s.received) <= FRESH);
        let Some(s) = snapshot.filter(|_| connected && view.role == Some(RoomRole::Host)) else {
            self.pending = None;
            return None;
        };
        if let Some(p) = self.pending {
            if p.generation == view.generation && s.rev < p.revision {
                // Until we observe the expected revision, project the last
                // accepted queue intent. A fresh post-deadline snapshot may
                // rebase an unconfirmed command; we never replay it.
                if s.received.saturating_duration_since(p.at) <= FRESH {
                    return Some(p);
                }
            }
            self.pending = None;
        }
        Some(Intent {
            generation: view.generation,
            revision: s.rev,
            pos: s.target_at(now),
            play: s.play && s.target_at(now) < s.dur,
            dur: s.dur,
            at: now,
        })
    }

    pub fn display(
        &mut self,
        view: &RoomView,
        connected: bool,
        now: Instant,
    ) -> Option<(u64, bool)> {
        self.base(view, connected, now).map(|i| i.projected(now))
    }

    /// Call after display reconciles the current snapshot/role/epoch.
    /// This is a local pending prediction, explicitly not an ACK.
    pub fn pending_display(&self, now: Instant) -> Option<(u64, u64)> {
        self.pending.map(|i| (i.projected(now).0, i.dur))
    }

    pub fn propose(
        &mut self,
        view: &RoomView,
        connected: bool,
        control: Control,
        now: Instant,
    ) -> Result<Intent, RoomCommandError> {
        if connected && view.role == Some(RoomRole::Viewer) {
            self.pending = None;
            return Err(RoomCommandError::NotHost);
        }
        let base = self
            .base(view, connected, now)
            .ok_or(RoomCommandError::NotConnected)?;
        let (mut pos, mut play) = base.projected(now);
        match control {
            Control::Toggle => {
                play = !play;
                if play && pos == base.dur {
                    pos = 0;
                }
            }
            Control::Back => pos = pos.saturating_sub(10_000),
            Control::Forward => pos = pos.saturating_add(10_000).min(base.dur),
            Control::Seek(requested) => pos = requested.min(base.dur),
        }
        play = play && pos < base.dur;
        Ok(Intent {
            generation: base.generation,
            revision: base
                .revision
                .checked_add(1)
                .ok_or(RoomCommandError::QueueUnavailable)?,
            pos,
            play,
            dur: base.dur,
            at: now,
        })
    }

    // Only call after the real backend queue accepted this exact intent.
    pub fn queued(&mut self, intent: Intent) {
        self.pending = Some(intent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::{RoomSnapshot, RoomStatus};
    use std::sync::Arc;
    fn view(generation: u64, rev: u64, pos: u64, play: bool, at: Instant) -> RoomView {
        RoomView {
            status: RoomStatus::Connected,
            role: Some(RoomRole::Host),
            id: Some(1),
            snapshot: Some(Arc::new(RoomSnapshot {
                rev,
                pos,
                play,
                dur: 30_000,
                members: vec![],
                chat: vec![],
                received: at,
                age_ms: 0,
                rtt: 0,
            })),
            generation,
            pending_chat: 0,
            unconfirmed_chat: 0,
            chat_accepting: true,
        }
    }
    #[test]
    fn repeated_toggle_and_relative_seek_use_queued_intent() {
        let at = Instant::now();
        let v = view(1, 0, 1000, false, at);
        let mut c = HostControls::default();
        let play = c.propose(&v, true, Control::Toggle, at).unwrap();
        assert!(play.play);
        c.queued(play);
        let t = at + Duration::from_millis(40);
        let pause = c.propose(&v, true, Control::Toggle, t).unwrap();
        assert!(!pause.play);
        assert_eq!(pause.pos, 1040);
        c.queued(pause);
        let jump = c.propose(&v, true, Control::Forward, t).unwrap();
        c.queued(jump);
        let next = c.propose(&v, true, Control::Forward, t).unwrap();
        assert_eq!(next.pos, 21040);
        assert_eq!(next.revision, 4);
        c.queued(next);
        let ack = view(1, 4, 21100, false, t);
        let b = c.propose(&ack, true, Control::Back, t).unwrap();
        assert_eq!(b.pos, 11100);
        assert_eq!(b.revision, 5);
    }
    #[test]
    fn generation_reconnect_and_failed_queue_never_replay() {
        let at = Instant::now();
        let v = view(1, 5, 1000, false, at);
        let mut c = HostControls::default();
        let unqueued = c.propose(&v, true, Control::Forward, at).unwrap();
        assert_eq!(unqueued.pos, 11000);
        assert_eq!(
            c.propose(&v, true, Control::Forward, at).unwrap().pos,
            11000
        );
        c.queued(unqueued);
        assert!(c.display(&v, false, at).is_none());
        let newer = view(2, 6, 500, false, at);
        let next = c.propose(&newer, true, Control::Forward, at).unwrap();
        assert_eq!(next.pos, 10500);
        assert_eq!(next.revision, 7);
        c.queued(next);
        let mut welcome = newer.clone();
        welcome.generation = 3;
        welcome.snapshot = None;
        assert_eq!(
            c.propose(&welcome, true, Control::Toggle, at).unwrap_err(),
            RoomCommandError::NotConnected
        );
        let mut guest = view(3, 6, 500, false, at);
        guest.role = Some(RoomRole::Viewer);
        assert_eq!(
            c.propose(&guest, true, Control::Toggle, at).unwrap_err(),
            RoomCommandError::NotHost
        );
    }
    #[test]
    fn eos_restart_and_stale_snapshot() {
        let t = Instant::now();
        let v = view(1, 1, 30_000, false, t);
        let mut c = HostControls::default();
        let p = c.propose(&v, true, Control::Toggle, t).unwrap();
        assert_eq!((p.pos, p.play), (0, true));
        let stale = t + Duration::from_secs(3);
        assert!(c.display(&v, true, stale).is_none());
    }
}
