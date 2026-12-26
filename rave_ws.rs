//! Minimal RFC 6455 WebSocket + Protoo client for Rave's `mercury` room server.
//! Uses the existing `rustls` + `ring` dependencies without external crates.
use crate::rave_api::{parse_mesh_user, MeshUser};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, ClientConnection, DigitallySignedStruct, Error as TlsError, SignatureScheme,
    StreamOwned,
};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_FRAME_BYTES: usize = 2 * 1024 * 1024;
const PARTIAL_FRAME_TIMEOUT: Duration = Duration::from_secs(10);

fn mercury_tls_config() -> Result<Arc<ClientConfig>, String> {
    static CFG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(c) = CFG.get() {
        return Ok(c.clone());
    }
    let provider = rustls::crypto::ring::default_provider();
    let config = ClientConfig::builder_with_provider(provider.clone().into())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AcceptAnyMercuryCert(provider)))
        .with_no_client_auth();
    let arc = Arc::new(config);
    let _ = CFG.set(arc.clone());
    Ok(arc)
}

fn has_header_ctl(s: &str) -> bool {
    s.bytes().any(|b| b < 0x20 || b == 0x7f)
}

/// Strictly scoped to Rave's `mercury` WebSocket transport, matching the official
/// Electron client's `rejectUnauthorized: false` option on `WebSocketTransport`.
/// Never used for `client.rs` / `trust.rs` / `rave_auth.rs`.
#[derive(Debug)]
struct AcceptAnyMercuryCert(rustls::crypto::CryptoProvider);

impl ServerCertVerifier for AcceptAnyMercuryCert {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

pub fn ws_accept_key(sec_ws_key: &str) -> String {
    let mut ctx = digest::Context::new(&digest::SHA1_FOR_LEGACY_USE_ONLY);
    ctx.update(sec_ws_key.trim().as_bytes());
    ctx.update(WS_GUID.as_bytes());
    B64.encode(ctx.finish().as_ref())
}

fn random_ws_key() -> String {
    let mut b = [0u8; 16];
    let _ = SystemRandom::new().fill(&mut b);
    B64.encode(b)
}

fn random_mask() -> [u8; 4] {
    let mut m = [0u8; 4];
    let _ = SystemRandom::new().fill(&mut m);
    m
}

pub fn encode_ws_frame(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 14);
    out.push(0x80 | (opcode & 0x0f));
    let len = payload.len();
    if len < 126 {
        out.push(0x80 | (len as u8));
    } else if len <= 0xffff {
        out.push(0x80 | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    for (i, &b) in payload.iter().enumerate() {
        out.push(b ^ mask[i & 3]);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsFrame {
    pub fin: bool,
    pub opcode: u8,
    pub payload: Vec<u8>,
}

fn read_exact_timeout(stream: &mut impl Read, buf: &mut [u8], deadline: Instant) -> io::Result<()> {
    let mut done = 0;
    while done < buf.len() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "WS partial frame timed out",
            ));
        }
        match stream.read(&mut buf[done..]) {
            Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "WS EOF")),
            Ok(n) => done += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e)
                if done > 0
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn read_ws_frame(stream: &mut impl Read) -> io::Result<Option<WsFrame>> {
    let mut head = [0u8; 2];
    match stream.read(&mut head[0..1]) {
        Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "WS EOF")),
        Ok(_) => {}
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e),
    }
    let deadline = Instant::now() + PARTIAL_FRAME_TIMEOUT;
    read_exact_timeout(stream, &mut head[1..2], deadline)?;
    let fin = (head[0] & 0x80) != 0;
    let opcode = head[0] & 0x0f;
    let masked = (head[1] & 0x80) != 0;
    let len_code = head[1] & 0x7f;
    let payload_len: usize = match len_code {
        0..=125 => len_code as usize,
        126 => {
            let mut ext = [0u8; 2];
            read_exact_timeout(stream, &mut ext, deadline)?;
            u16::from_be_bytes(ext) as usize
        }
        127 => {
            let mut ext = [0u8; 8];
            read_exact_timeout(stream, &mut ext, deadline)?;
            usize::try_from(u64::from_be_bytes(ext))
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "WS frame too large"))?
        }
        _ => unreachable!(),
    };
    if payload_len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "WS frame exceeds cap",
        ));
    }
    let mut mask = [0u8; 4];
    if masked {
        read_exact_timeout(stream, &mut mask, deadline)?;
    }
    let mut payload = vec![0u8; payload_len];
    if payload_len > 0 {
        read_exact_timeout(stream, &mut payload, deadline)?;
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i & 3];
            }
        }
    }
    Ok(Some(WsFrame {
        fin,
        opcode,
        payload,
    }))
}

pub struct MercurySocket {
    stream: BufReader<StreamOwned<ClientConnection, TcpStream>>,
    frag_opcode: Option<u8>,
    frag_buf: Vec<u8>,
    next_id: u32,
}

impl MercurySocket {
    pub fn connect(
        server: &str,
        room_id: &str,
        peer_id: &str,
        bearer_token: &str,
        api_version: u8,
    ) -> Result<Self, String> {
        if has_header_ctl(server)
            || has_header_ctl(room_id)
            || has_header_ctl(peer_id)
            || has_header_ctl(bearer_token)
        {
            return Err("Invalid control characters in Mercury handshake params".into());
        }
        let addr_str = format!("{server}:443");
        let sock_addr = addr_str
            .to_socket_addrs()
            .map_err(|e| format!("DNS {server}: {e}"))?
            .next()
            .ok_or_else(|| format!("DNS {server}: no addresses"))?;
        let tcp = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(10))
            .map_err(|e| format!("TCP {server}:443: {e}"))?;
        let _ = tcp.set_nodelay(true);
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));

        let config = mercury_tls_config()?;
        let sni = ServerName::try_from(server.to_owned())
            .map_err(|_| format!("Invalid mercury server name: {server}"))?;
        let conn = ClientConnection::new(config, sni).map_err(|e| e.to_string())?;
        let mut raw = StreamOwned::new(conn, tcp);

        let key = random_ws_key();
        let expected_accept = ws_accept_key(&key);
        let q_room: String = url::form_urlencoded::byte_serialize(room_id.as_bytes()).collect();
        let q_peer: String = url::form_urlencoded::byte_serialize(peer_id.as_bytes()).collect();
        let req = format!(
            "GET /?roomId={q_room}&peerId={q_peer} HTTP/1.1\r\n\
             Host: {server}:443\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}\r\n\
             Sec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Protocol: protoo\r\n\
             Authorization: Bearer {bearer_token}\r\n\
             API-Version: {api_version}\r\n\
             User-Agent: Rave-Desktop/1.19.1\r\n\
             \r\n"
        );
        raw.write_all(req.as_bytes())
            .map_err(|e| format!("WS upgrade write: {e}"))?;
        raw.flush().map_err(|e| format!("WS upgrade flush: {e}"))?;

        let mut reader = BufReader::with_capacity(8192, raw);
        let mut hdr_text = String::with_capacity(512);
        loop {
            let mut line = String::new();
            let n = reader
                .read_line(&mut line)
                .map_err(|e| format!("WS upgrade read: {e}"))?;
            if n == 0 {
                return Err("WS upgrade EOF".into());
            }
            hdr_text.push_str(&line);
            if hdr_text.len() > 16_384 {
                return Err("WS upgrade header too large".into());
            }
            if line == "\r\n" || line == "\n" {
                break;
            }
        }
        let first_line = hdr_text.lines().next().unwrap_or("");
        if !(first_line.starts_with("HTTP/1.1 101 ") || first_line.starts_with("HTTP/1.0 101 ")) {
            return Err(format!("Mercury WS upgrade rejected: {first_line}"));
        }
        let accept_ok = hdr_text.lines().any(|line| {
            let Some((k, v)) = line.split_once(':') else {
                return false;
            };
            k.trim().eq_ignore_ascii_case("sec-websocket-accept")
                && v.trim() == expected_accept
        });
        if !accept_ok {
            return Err("Mercury WS Sec-WebSocket-Accept mismatch".into());
        }

        // Low read timeout keeps outbound chat/control commands responsive.
        let _ = reader
            .get_mut()
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(40)));

        Ok(Self {
            stream: reader,
            frag_opcode: None,
            frag_buf: Vec::new(),
            next_id: 1,
        })
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        let frame = encode_ws_frame(0x1, text.as_bytes(), random_mask());
        let raw = self.stream.get_mut();
        raw.write_all(&frame)
            .and_then(|_| raw.flush())
            .map_err(|e| format!("WS send: {e}"))
    }

    pub fn send_protoo_request(&mut self, method: &str, data: Value) -> Result<u32, String> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let msg = json!({
            "request": true,
            "id": id,
            "method": method,
            "data": data,
        });
        self.send_text(&msg.to_string())?;
        Ok(id)
    }

    pub fn send_protoo_notify(&mut self, method: &str, data: Value) -> Result<(), String> {
        let msg = json!({
            "notification": true,
            "method": method,
            "data": data,
        });
        self.send_text(&msg.to_string())
    }

    pub fn accept_server_request(&mut self, id: u64, data: Value) -> Result<(), String> {
        let msg = json!({
            "response": true,
            "id": id,
            "ok": true,
            "data": data,
        });
        self.send_text(&msg.to_string())
    }

    pub fn reject_server_request(&mut self, id: u64, code: u16, reason: &str) -> Result<(), String> {
        let msg = json!({
            "response": true,
            "id": id,
            "ok": false,
            "errorCode": code,
            "errorReason": reason,
        });
        self.send_text(&msg.to_string())
    }

    pub fn send_close(&mut self) {
        let frame = encode_ws_frame(0x8, &1000u16.to_be_bytes(), random_mask());
        let raw = self.stream.get_mut();
        let _ = raw.write_all(&frame).and_then(|_| raw.flush());
        let _ = raw.get_mut().shutdown(Shutdown::Both);
    }

    pub fn poll_protoo(&mut self) -> Result<Option<ProtooMessage>, String> {
        loop {
            let Some(frame) = read_ws_frame(&mut self.stream).map_err(|e| e.to_string())? else {
                return Ok(None);
            };
            match frame.opcode {
                0x8 => return Err("WS closed by server".into()),
                0x9 => {
                    // Ping -> Pong
                    let pong = encode_ws_frame(0xA, &frame.payload, random_mask());
                    let raw = self.stream.get_mut();
                    let _ = raw.write_all(&pong).and_then(|_| raw.flush());
                }
                0xA => {} // Pong
                0x1 => {
                    if frame.fin {
                        let text = String::from_utf8_lossy(&frame.payload);
                        return Ok(parse_protoo_message(&text));
                    } else {
                        self.frag_opcode = Some(0x1);
                        self.frag_buf.clear();
                        self.frag_buf.extend_from_slice(&frame.payload);
                    }
                }
                0x0 => {
                    if self.frag_opcode == Some(0x1) {
                        if self.frag_buf.len() + frame.payload.len() > MAX_FRAME_BYTES {
                            return Err("Fragmented WS message too large".into());
                        }
                        self.frag_buf.extend_from_slice(&frame.payload);
                        if frame.fin {
                            self.frag_opcode = None;
                            let text = String::from_utf8_lossy(&self.frag_buf);
                            let parsed = parse_protoo_message(&text);
                            self.frag_buf.clear();
                            if self.frag_buf.capacity() > 64 * 1024 {
                                self.frag_buf.shrink_to(16 * 1024);
                            }
                            return Ok(parsed);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProtooMessage {
    Response {
        id: u64,
        ok: bool,
        data: Value,
        error_reason: Option<String>,
    },
    Notification {
        method: String,
        data: Value,
    },
    Request {
        id: u64,
        method: String,
        data: Value,
    },
}

pub fn parse_protoo_message(text: &str) -> Option<ProtooMessage> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("response").and_then(|x| x.as_bool()) == Some(true) {
        let id = v.get("id").and_then(|x| x.as_u64())?;
        let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let error_reason = v
            .get("errorReason")
            .and_then(|x| x.as_str())
            .map(ToOwned::to_owned);
        return Some(ProtooMessage::Response {
            id,
            ok,
            data,
            error_reason,
        });
    }
    if v.get("notification").and_then(|x| x.as_bool()) == Some(true) {
        let method = v.get("method").and_then(|x| x.as_str())?.to_owned();
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        return Some(ProtooMessage::Notification { method, data });
    }
    if v.get("request").and_then(|x| x.as_bool()) == Some(true) {
        let id = v.get("id").and_then(|x| x.as_u64())?;
        let method = v.get("method").and_then(|x| x.as_str())?.to_owned();
        let data = v.get("data").cloned().unwrap_or_else(|| json!({}));
        return Some(ProtooMessage::Request { id, method, data });
    }
    None
}

#[derive(Debug, Clone)]
pub struct StateMessageEvent {
    pub sequence: u64,
    #[allow(dead_code)]
    pub server: Option<String>,
    pub status: String,
    pub position_s: f64,
    pub time_s: f64,
    pub playback_speed: f64,
    pub video_url: Option<String>,
    pub url: Option<String>,
    pub users: Vec<MeshUser>,
}

pub fn parse_state_notification(data: &Value) -> Option<StateMessageEvent> {
    let inner_str = data.get("message").and_then(|x| x.as_str())?;
    let v: Value = serde_json::from_str(inner_str).ok()?;
    let ms = v.get("mesh_state")?;
    let sequence = v
        .pointer("/__metadata/sequence")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let str_opt = |k: &str| {
        ms.get(k)
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };
    let status = str_opt("status").unwrap_or_else(|| "UNKNOWN".into());
    let position_s = ms
        .get("position")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(0.0);
    let time_s = ms
        .get("time")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite())
        .unwrap_or(0.0);
    let playback_speed = ms
        .get("playback_speed")
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite() && *x > 0.0)
        .unwrap_or(1.0);
    let users = v
        .get("users")
        .and_then(|x| x.as_array())
        .map(|arr| arr.iter().filter_map(parse_mesh_user).collect())
        .unwrap_or_default();
    Some(StateMessageEvent {
        sequence,
        server: str_opt("server"),
        status,
        position_s,
        time_s,
        playback_speed,
        video_url: str_opt("video_url"),
        url: str_opt("url"),
        users,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessageEvent {
    pub id: String,
    pub from_user_id: u64,
    pub text: String,
    pub media_url: Option<String>,
    pub reply_id: Option<String>,
}

fn extract_chat_media_url(data: &Value) -> Option<String> {
    let arr = data.get("media").and_then(|x| x.as_array())?;
    for item in arr {
        let candidate = item
            .as_str()
            .or_else(|| item.get("url").and_then(|u| u.as_str()))
            .or_else(|| item.get("gif_url").and_then(|u| u.as_str()))
            .or_else(|| item.get("thumb_url").and_then(|u| u.as_str()));
        if let Some(raw) = candidate {
            let trimmed = raw.trim();
            if trimmed.starts_with("https://") {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

pub fn parse_chat_notification(data: &Value) -> Option<ChatMessageEvent> {
    let media_url = extract_chat_media_url(data);
    let text = data
        .get("chat")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned();
    if text.is_empty() && media_url.is_none() {
        return None;
    }
    let id = data
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned();
    let reply_id = data
        .get("reply")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let from_raw = data.get("from").and_then(|x| x.as_str()).unwrap_or("");
    let from_user_id = from_raw
        .split('_')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    Some(ChatMessageEvent {
        id,
        from_user_id,
        text,
        media_url,
        reply_id,
    })
}

pub fn parse_typing_notification(method: &str, data: &Value) -> Option<(u64, bool)> {
    let is_typing = match method {
        "typing" => true,
        "typing_pause" | "typing_stop" => false,
        _ => return None,
    };
    let peer = data.get("peerId").and_then(|x| x.as_str()).unwrap_or("");
    let uid = peer.split('_').next()?.parse::<u64>().ok()?;
    Some((uid, is_typing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn rfc6455_accept_vector() {
        assert_eq!(
            ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn ws_frame_encode_decode_roundtrip() {
        let short_msg = b"hello protoo";
        let encoded = encode_ws_frame(0x1, short_msg, [1, 2, 3, 4]);
        let decoded = read_ws_frame(&mut Cursor::new(encoded))
            .unwrap()
            .unwrap();
        assert!(decoded.fin);
        assert_eq!(decoded.opcode, 0x1);
        assert_eq!(decoded.payload, short_msg);

        let med_msg = vec![b'A'; 300];
        let encoded2 = encode_ws_frame(0x1, &med_msg, [9, 8, 7, 6]);
        let decoded2 = read_ws_frame(&mut Cursor::new(encoded2))
            .unwrap()
            .unwrap();
        assert_eq!(decoded2.payload, med_msg);
    }

    #[test]
    fn parses_protoo_state_and_chat_notifications() {
        let raw_state = json!({
            "notification": true,
            "method": "stateMessage",
            "data": {
                "message": json!({
                    "__metadata": { "sequence": 14 },
                    "mesh_state": {
                        "server": "m2.rave.test",
                        "status": "PLAY",
                        "position": 55.25,
                        "time": 1798218900.0,
                        "playback_speed": 1.0,
                        "video_url": "https://example.com/v.mp4"
                    },
                    "users": [
                        { "user_id": 1001, "is_leader": true },
                        { "user_id": 2002, "is_leader": false }
                    ]
                }).to_string()
            }
        })
        .to_string();
        match parse_protoo_message(&raw_state).unwrap() {
            ProtooMessage::Notification { method, data } => {
                assert_eq!(method, "stateMessage");
                let st = parse_state_notification(&data).unwrap();
                assert_eq!(st.sequence, 14);
                assert_eq!(st.status, "PLAY");
                assert!((st.position_s - 55.25).abs() < 1e-6);
                assert_eq!(st.users.len(), 2);
                assert!(st.users[0].is_leader);
            }
            _ => panic!("expected Notification"),
        }

        let raw_chat = json!({
            "from": "2002_ravedesktop-abc",
            "id": "msg-1",
            "chat": "Привет!",
            "reply": "msg-0",
            "media": [{ "url": "https://cdn.example/pic.gif" }]
        });
        let chat = parse_chat_notification(&raw_chat).unwrap();
        assert_eq!(chat.from_user_id, 2002);
        assert_eq!(chat.id, "msg-1");
        assert_eq!(chat.text, "Привет!");
        assert_eq!(chat.reply_id.as_deref(), Some("msg-0"));
        assert_eq!(chat.media_url.as_deref(), Some("https://cdn.example/pic.gif"));

        // Media-only message without text should parse cleanly.
        let media_only = json!({
            "from": "3003_dev",
            "id": "msg-2",
            "media": ["https://cdn.example/meme.png"]
        });
        let mo = parse_chat_notification(&media_only).unwrap();
        assert!(mo.text.is_empty());
        assert_eq!(mo.media_url.as_deref(), Some("https://cdn.example/meme.png"));

        assert_eq!(
            parse_typing_notification("typing", &json!({ "peerId": "12345_ravedesktop-1" })),
            Some((12345, true))
        );
        assert_eq!(
            parse_typing_notification("typing_stop", &json!({ "peerId": "12345_ravedesktop-1" })),
            Some((12345, false))
        );
        assert_eq!(parse_typing_notification("other", &json!({})), None);
    }
}
