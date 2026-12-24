//! Pure invitation routing, before media parsing or connecting.
use crate::{handoff, protocol::Invite};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Kind {
    Empty = 0,
    Own = 1,
    Official = 2,
    Invalid = 3,
}
pub fn classify(value: &str) -> Kind {
    if value.is_empty() {
        Kind::Empty
    } else if Invite::parse(value).is_ok() {
        Kind::Own
    } else if handoff::validate(value).is_ok() {
        Kind::Official
    } else {
        Kind::Invalid
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_before_media_or_network() {
        assert_eq!(classify(""), Kind::Empty);
        let invite = Invite {
            addr: "127.0.0.1:39652".parse().unwrap(),
            token: "00".repeat(24),
            pin: [0; 32],
        }
        .encode();
        assert_eq!(classify(&invite), Kind::Own);
        for host in ["rave.watch", "rave.link"] {
            assert_eq!(
                classify(&format!("https://{host}/example-not-a-real-room")),
                Kind::Official
            );
        }
        for raw in [
            "https://rave.watch.evil.example/X",
            "https://rave.link.evil.example/X",
            "https://rave.link/",
            "https://rave.link:443/X",
            "https://rave.link/__/auth/handler/",
            "https://rave.link/.well-known/assetlinks.json",
            "rave-rust://join/invalid",
            "https://rave.watch/",
            "https://rave.watch/__/auth/handler/",
            "https://rave.watch/_/service-example",
            "https://example.com/file.mp4",
            "rave://room",
        ] {
            assert_eq!(classify(raw), Kind::Invalid);
        }
    }
}
