// Observer-local and deliberately not on the chat wire. A new connection
// generation is a baseline, not evidence of intervening join/leave events.
use crate::room::{Member, RoomRole, RoomSnapshot, RoomStatus, RoomView};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Presence {
    generation: Option<u64>,
    received: Option<Instant>,
    members: BTreeMap<u64, Member>,
    notices: VecDeque<String>,
    initial_observed: bool,
    created: bool,
}
impl Presence {
    pub fn new(created: bool) -> Self {
        Self {
            created,
            ..Self::default()
        }
    }
    fn push(&mut self, text: String) {
        if self.notices.len() == 2 {
            self.notices.pop_front();
        }
        self.notices.push_back(text);
    }
    pub fn latest(&self) -> &str {
        self.notices.back().map(String::as_str).unwrap_or("")
    }
    fn unobserve(&mut self) {
        self.generation = None;
        self.received = None;
        self.members.clear();
        // Do not re-display a pre-disconnection event as new on reconnection.
        self.notices.clear();
    }
    pub fn update(&mut self, view: &RoomView, connected: bool, now: Instant) -> bool {
        let before = self.latest().to_owned();
        let observed = if connected && matches!(view.status, RoomStatus::Connected) {
            view.snapshot.as_ref().zip(view.id).filter(|(s, id)| {
                view.role.is_some()
                    && now.saturating_duration_since(s.received) <= Duration::from_secs(2)
                    && s.members.iter().any(|m| m.id == *id)
            })
        } else {
            None
        };
        match observed {
            Some((snap, self_id)) => {
                if self.generation != Some(view.generation) {
                    self.generation = Some(view.generation);
                    self.received = Some(snap.received);
                    self.members = roster(snap);
                    self.notices.clear();
                    if !self.initial_observed {
                        self.initial_observed = true;
                        let first = if self.created && view.role == Some(RoomRole::Host) {
                            "Комната создана"
                        } else {
                            "Вы в комнате"
                        };
                        self.push(first.into());
                    }
                } else if self.received.is_none_or(|old| snap.received > old) {
                    let next = roster(snap);
                    // Compare stable IDs, never names or playback revisions.
                    let mut changes = self
                        .members
                        .iter()
                        .filter(|(id, _)| **id != self_id && !next.contains_key(id))
                        .map(|(_, p)| format!("{} больше не в комнате", p.name))
                        .collect::<Vec<_>>();
                    changes.extend(
                        next.iter()
                            .filter(|(id, _)| **id != self_id && !self.members.contains_key(id))
                            .map(|(_, p)| format!("{} теперь в комнате", p.name)),
                    );
                    self.received = Some(snap.received);
                    self.members = next;
                    for change in changes {
                        self.push(change);
                    }
                }
            }
            None => self.unobserve(),
        }
        self.latest() != before
    }
}
fn roster(snap: &RoomSnapshot) -> BTreeMap<u64, Member> {
    snap.members.iter().map(|p| (p.id, p.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::RoomSnapshot;
    use std::sync::Arc;
    fn member(id: u64, name: &str) -> Member {
        Member { id, name: name.into(), host: id == 1 }
    }
    fn view(gen: u64, at: Instant, members: Vec<Member>) -> RoomView {
        RoomView {
            status: RoomStatus::Connected, role: Some(RoomRole::Host), id: Some(1),
            snapshot: Some(Arc::new(RoomSnapshot {
                rev: 1, pos: 0, play: false, dur: 1000, members, chat: vec![],
                received: at, age_ms: 0, rtt: 0,
            })),
            generation: gen, pending_chat: 0, unconfirmed_chat: 0, chat_accepting: true,
        }
    }
    #[test]
    fn initial_baseline_does_not_invent_joins_and_same_rev_changes_count() {
        let at = Instant::now();
        let mut p = Presence::new(true);
        let initial = view(1, at, vec![member(1,"Саша"), member(2,"Маша")]);
        assert!(p.update(&initial, true, at));
        assert_eq!(p.latest(),"Комната создана");
        let later=at+Duration::from_millis(100);
        let next=view(1,later,vec![member(1,"Саша"),member(2,"Маша"),member(3,"Маша")]);
        assert!(p.update(&next,true,later));
        assert_eq!(p.latest(),"Маша теперь в комнате");
        assert!(!p.update(&next,true,later));
        assert!(!p.update(&initial,true,later));
    }
    #[test]
    fn loss_or_generation_change_never_invents_departures_or_replayed_joins() {
        let at=Instant::now();let mut p=Presence::new(false);
        let initial=view(1,at,vec![member(1,"A"),member(2,"B")]);
        assert!(p.update(&initial,true,at));
        assert_eq!(p.latest(),"Вы в комнате");
        assert!(p.update(&initial,false,at));
        assert_eq!(p.latest(),"");
        let later=at+Duration::from_millis(100);
        let fresh=view(2,later,vec![member(1,"A"),member(3,"C")]);
        assert!(!p.update(&fresh,true,later));
        assert_eq!(p.latest(),"");
    }
    #[test]
    fn rename_order_and_stale_snapshot_do_not_produce_presence_events() {
        let at=Instant::now();let mut p=Presence::new(true);
        let _=p.update(&view(1,at,vec![member(1,"A"),member(2,"B")]),true,at);
        let later=at+Duration::from_millis(100);
        assert!(!p.update(&view(1,later,vec![member(2,"new"),member(1,"A")]),true,later));
        assert_eq!(p.latest(),"Комната создана");
        assert!(p.update(&view(1,later,vec![member(1,"A")]),true,later+Duration::from_secs(3)));
        assert_eq!(p.latest(),"");
    }
    #[test]
    fn observed_absence_is_not_claim_of_voluntary_leave() {
        let at=Instant::now();let mut p=Presence::new(true);
        let _=p.update(&view(1,at,vec![member(1,"A"),member(2,"B")]),true,at);
        let later=at+Duration::from_millis(100);
        assert!(p.update(&view(1,later,vec![member(1,"A")]),true,later));
        assert_eq!(p.latest(),"B больше не в комнате");
        assert!(p.notices.len()<=2);
    }
}
