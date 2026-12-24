//! Opening an original Rave invitation is a user-initiated OS handoff,
//! not a room backend. No network requests, tracing or URL rewriting here.
const MAX_URL: usize = 2048;
const PREFIX: &str = "https://rave.watch/";
const INVALID: &str = "Нужна несистемная HTTPS-ссылка с rave.watch.";

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

fn forbidden(c: u8) -> bool {
    c.is_ascii_control()
        || c.is_ascii_whitespace()
        || matches!(c, b'\\' | b'"' | b'\'' | b'<' | b'>')
}

// Public Apple Universal Links association excludes /__/auth/action/,
// /__/auth/handler/ and /_/*. These are service paths, not room candidates.
// Decode escaped path segments only for exclusion checks; never rewrite the URL.
// https://rave.watch/.well-known/apple-app-site-association
fn excluded_service_path(path: &str) -> bool {
    let mut value = path.as_bytes().to_vec();
    for _ in 0..4 {
        let mut decoded = Vec::with_capacity(value.len());
        let mut i = 0;
        while i < value.len() {
            if value[i] == b'%' {
                if let Some((hi, lo)) = value
                    .get(i + 1)
                    .copied()
                    .and_then(hex_digit)
                    .zip(value.get(i + 2).copied().and_then(hex_digit))
                {
                    decoded.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
            }
            decoded.push(value[i]);
            i += 1;
        }
        if decoded == value {
            break;
        }
        value = decoded;
    }
    let components: Vec<_> = value
        .split(|&c| c == b'/')
        .filter(|s| !s.is_empty())
        .collect();
    let first = components.first().copied();
    first.is_some_and(|s| s.eq_ignore_ascii_case(b"_") || s.eq_ignore_ascii_case(b".well-known"))
        || (first.is_some_and(|s| s.eq_ignore_ascii_case(b"__"))
            && components
                .get(1)
                .is_some_and(|s| s.eq_ignore_ascii_case(b"auth"))
            && components.get(2).is_some_and(|s| {
                s.eq_ignore_ascii_case(b"action") || s.eq_ignore_ascii_case(b"handler")
            }))
}

/// Validate a user-provided HTTPS handoff candidate and return the same bytes.
/// This does not identify a room or validate a private room ID. Custom URI
/// grammars, known service paths and other hosts are deliberately not accepted.
pub(crate) fn validate(raw: &str) -> Result<&str, String> {
    if raw.len() > MAX_URL || !raw.is_ascii() || !raw.starts_with(PREFIX) {
        return Err(INVALID.into());
    }
    let bytes = raw.as_bytes();
    if bytes.iter().copied().any(forbidden) {
        return Err(INVALID.into());
    }
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let decoded = bytes
                .get(i + 1)
                .copied()
                .and_then(hex_digit)
                .zip(bytes.get(i + 2).copied().and_then(hex_digit))
                .map(|(hi, lo)| (hi << 4) | lo)
                .ok_or(INVALID)?;
            if forbidden(decoded) {
                return Err(INVALID.into());
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    let parsed = url::Url::parse(raw).map_err(|_| INVALID)?;
    if parsed.scheme() != "https"
        || parsed.host_str() != Some("rave.watch")
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.path() == "/"
        || excluded_service_path(parsed.path())
        || parsed.as_str() != raw
    {
        return Err(INVALID.into());
    }
    Ok(raw)
}

/// The launch callback is invoked only after validation, and exactly once.
/// The callback never receives a synthetic or guessed room identifier.
pub fn open_with(raw: &str, launch: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
    launch(validate(raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_exact_invitation_without_network() {
        // Synthetic shape for a unit test only, never opened by the OS.
        let link = "https://rave.watch/example-not-a-real-room?a=b%2Fc#fragment";
        let mut opened = 0;
        open_with(link, |passed| {
            opened += 1;
            assert_eq!(passed, link);
            Ok(())
        })
        .unwrap();
        assert_eq!(opened, 1);
    }

    #[test]
    fn hostile_or_ambiguous_links_never_launch() {
        for link in [
            "http://rave.watch/X",
            "https://rave.watch/",
            "https://rave.watch.evil.example/X",
            "https://rave.watch@evil.example/X",
            "https://evil@rave.watch/X",
            "https://rave.watch:443/X",
            "https://rave.watch:444/X",
            "https://rave.watch\\@evil.example/X",
            "https://rave.watch./X",
            " https://rave.watch/X",
            "https://rave.watch/X\n",
            "https://rave.watch/X\u{0}",
            "https://rave.watch/X%00",
            "https://rave.watch/X%0a",
            "https://rave.watch/X%5c",
            "https://rave.watch/X%2",
            "https://rave.watch/X%zz",
            "https://rave.watch/X\"",
            "https://rave.watch/X\u{202e}",
            "https://rаve.watch/X",
            "https://rave.watch/X/../",
            "rave://example",
            "rave-rust://join/example",
            "file:///example",
            "javascript:example",
            "//rave.watch/X",
        ] {
            assert!(open_with(link, |_| panic!("invalid URI reached opener")).is_err());
        }
        let long = format!("https://rave.watch/{}", "X".repeat(MAX_URL));
        assert!(open_with(&long, |_| panic!("oversized URI reached opener")).is_err());
    }

    #[test]
    fn public_service_paths_never_launch() {
        for uri in [
            "https://rave.watch/__/auth/action/",
            "https://rave.watch/__/auth/action?example=1",
            "https://rave.watch/__/auth/handler/",
            "https://rave.watch/_/service-example",
            "https://rave.watch/.well-known/assetlinks.json",
            "https://rave.watch/.well-known/apple-app-site-association",
            "https://rave.watch/%5F%5F/auth/%68andler/",
            "https://rave.watch/%5f%2fservice-example",
            "https://rave.watch/%255f%252fservice-example",
        ] {
            assert!(open_with(uri, |_| panic!("service path reached opener")).is_err());
        }
        // Do not guess the private room identifier grammar or exclude unrelated paths.
        assert!(validate("https://rave.watch/example-not-a-real-room?test=a%2Fb").is_ok());
    }

    #[test]
    fn handoff_failure_is_not_a_join() {
        let e = open_with("https://rave.watch/example-not-a-real-room", |_| {
            Err("No associated application".into())
        });
        assert_eq!(e, Err("No associated application".into()));
    }
}
