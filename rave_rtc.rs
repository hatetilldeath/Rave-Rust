//! Mercury / mediasoup WebRTC signaling builders & response parsers (Rave 1.19.1 protocol).
//!
//! This module implements the exact `protoo` signaling payloads observed in Rave Desktop 1.19.1
//! without adding external WebRTC/RTP crate dependencies so offline builds remain intact.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RtcTransportInfo {
    pub id: String,
    pub ice_parameters: Value,
    pub ice_candidates: Value,
    pub dtls_parameters: Value,
    pub sctp_parameters: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[allow(dead_code)]
pub enum RtcMediaKind {
    Audio,
    Video,
}

impl RtcMediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
}

#[allow(dead_code)]
pub fn router_rtp_capabilities_request() -> (&'static str, Value) {
    ("getRouterRtpCapabilities", json!({}))
}

#[allow(dead_code)]
pub fn create_transport_request(
    producing: bool,
    consuming: bool,
    sctp_capabilities: &Value,
) -> (&'static str, Value) {
    (
        "createWebRtcTransport",
        json!({
            "forceTcp": false,
            "producing": producing,
            "consuming": consuming,
            "sctpCapabilities": sctp_capabilities,
        }),
    )
}

#[allow(dead_code)]
pub fn connect_transport_request(
    transport_id: &str,
    dtls_parameters: &Value,
) -> (&'static str, Value) {
    (
        "connectWebRtcTransport",
        json!({
            "transportId": transport_id,
            "dtlsParameters": dtls_parameters,
        }),
    )
}

#[allow(dead_code)]
pub fn produce_request(
    transport_id: &str,
    kind: RtcMediaKind,
    rtp_parameters: &Value,
) -> (&'static str, Value) {
    (
        "produce",
        json!({
            "transportId": transport_id,
            "kind": kind.as_str(),
            "rtpParameters": rtp_parameters,
        }),
    )
}

#[allow(dead_code)]
pub fn parse_transport_info(data: &Value) -> Option<RtcTransportInfo> {
    let id = data.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    Some(RtcTransportInfo {
        id: id.to_owned(),
        ice_parameters: data.get("iceParameters")?.clone(),
        ice_candidates: data.get("iceCandidates")?.clone(),
        dtls_parameters: data.get("dtlsParameters")?.clone(),
        sctp_parameters: data.get("sctpParameters").cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_mercury_transport_and_produce_requests() {
        let (rm, rd) = router_rtp_capabilities_request();
        assert_eq!(rm, "getRouterRtpCapabilities");
        assert_eq!(rd, json!({}));
        let sctp = json!({ "numStreams": { "OS": 1024, "MIS": 1024 } });
        let (method, data) = create_transport_request(true, false, &sctp);
        assert_eq!(method, "createWebRtcTransport");
        assert_eq!(data["producing"], true);
        assert_eq!(data["consuming"], false);
        assert_eq!(data["forceTcp"], false);

        let dtls = json!({ "role": "client", "fingerprints": [] });
        let (cm, cd) = connect_transport_request("tr-1", &dtls);
        assert_eq!(cm, "connectWebRtcTransport");
        assert_eq!(cd["transportId"], "tr-1");

        let (pm, pd) = produce_request("tr-1", RtcMediaKind::Audio, &json!({ "codecs": [] }));
        assert_eq!(pm, "produce");
        assert_eq!(pd["kind"], "audio");
    }

    #[test]
    fn parses_transport_info_response() {
        let resp = json!({
            "id": "tr-abc",
            "iceParameters": { "usernameFragment": "u", "password": "p" },
            "iceCandidates": [{ "foundation": "1", "ip": "1.2.3.4", "port": 40000 }],
            "dtlsParameters": { "role": "auto", "fingerprints": [] }
        });
        let info = parse_transport_info(&resp).unwrap();
        assert_eq!(info.id, "tr-abc");
        assert!(info.sctp_parameters.is_none());
        assert_eq!(info.ice_candidates.as_array().unwrap().len(), 1);
        assert!(parse_transport_info(&json!({ "id": "" })).is_none());
    }
}
