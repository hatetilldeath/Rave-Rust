//! Adapter for our existing TLS protocol, not an implementation of Rave's API.
use crate::{
    client::{self, Client},
    protocol::Invite,
    room::{
        ChatSendError, RoomBackend, RoomCommandError, RoomRole, RoomStatus, RoomView,
        UnconfirmedChat,
    },
    server,
};
use std::net::SocketAddr;

pub struct LocalRoomBackend {
    // Drop the client first, then the owned server (if hosting).
    client: Client,
    _server: Option<server::Server>,
}

impl LocalRoomBackend {
    pub fn create(
        bind: &str,
        name: String,
        media: String,
        dur: u64,
    ) -> Result<(Self, String), String> {
        let addr: SocketAddr = bind
            .trim()
            .parse()
            .map_err(|_| "Use a numeric IP:port, for example 127.0.0.1:39652")?;
        let server = server::start(addr).map_err(|e| format!("Create room: {e}"))?;
        let invitation = server.guest.encode();
        let client = client::connect(server.host.clone(), name, media, dur);
        Ok((
            Self {
                client,
                _server: Some(server),
            },
            invitation,
        ))
    }

    pub fn join(invite: &str, name: String, media: String, dur: u64) -> Result<Self, String> {
        Ok(Self::join_typed(Invite::parse(invite)?, name, media, dur))
    }

    // The wire-level security tests can deliberately mutate our own invitation.
    pub(crate) fn join_typed(invite: Invite, name: String, media: String, dur: u64) -> Self {
        Self {
            client: client::connect(invite, name, media, dur),
            _server: None,
        }
    }

    // Used by the isolated loopback reconnect test only; user Leave drops the backend.
    pub(crate) fn reconnect_for_test(&self) -> Result<(), String> {
        self.client.reconnect_for_test()
    }
}

fn status(text: String) -> RoomStatus {
    // Wire-specific error translation stays in this adapter, not in the UI.
    if text.contains("Video differs") {
        RoomStatus::MediaMismatch
    } else if text.contains("Invalid invitation") {
        RoomStatus::InvitationRejected
    } else if text.contains("certificate mismatch") {
        RoomStatus::CertificateMismatch
    } else if text.contains("Host has not") {
        RoomStatus::WaitingForHost
    } else if text.contains("reconnecting") {
        RoomStatus::Reconnecting
    } else if text == "Connecting..." {
        RoomStatus::Connecting
    } else if text.starts_with("Connected host") || text.starts_with("Connected viewer") {
        RoomStatus::Connected
    } else {
        RoomStatus::Other(text)
    }
}

impl RoomBackend for LocalRoomBackend {
    fn view(&self) -> RoomView {
        let view = self.client.view();
        RoomView {
            status: status(view.status),
            role: view.role.map(|host| {
                if host {
                    RoomRole::Host
                } else {
                    RoomRole::Viewer
                }
            }),
            id: view.id,
            snapshot: view.snapshot,
            generation: view.generation,
            pending_chat: view.pending_chat,
            unconfirmed_chat: view.unconfirmed_chat,
            chat_accepting: view.chat_accepting,
        }
    }
    fn is_connected(&self) -> bool {
        self.client.is_connected()
    }
    fn set_playback(&self, pos: u64, play: bool) -> Result<(), RoomCommandError> {
        self.client.set_playback(pos, play)
    }
    fn try_send_chat(&self, text: String) -> Result<(), ChatSendError> {
        self.client.try_say(text)
    }
    fn unconfirmed_chat_texts(&self) -> Vec<UnconfirmedChat> {
        self.client.unconfirmed_chat_texts()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_translates_wire_statuses() {
        for (wire, expected) in [
            ("Connecting...", RoomStatus::Connecting),
            ("Network failed - reconnecting", RoomStatus::Reconnecting),
            (
                "Host has not selected a video yet - reconnecting",
                RoomStatus::WaitingForHost,
            ),
            ("Video differs from the host", RoomStatus::MediaMismatch),
            ("Invalid invitation", RoomStatus::InvitationRejected),
            (
                "Invitation certificate mismatch (TLS identity)",
                RoomStatus::CertificateMismatch,
            ),
        ] {
            assert_eq!(status(wire.into()), expected);
        }
    }
    #[test]
    fn external_link_is_not_a_local_invite() {
        for host in ["rave.watch", "rave.link"] {
            assert!(LocalRoomBackend::join(
                &format!("https://{host}/example-not-a-real-room"),
                "Test".into(),
                "0".repeat(64),
                12000
            )
            .is_err());
        }
    }
}
