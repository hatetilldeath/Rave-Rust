//! A source is selected explicitly by each viewer;
//! the room never receives file paths, URLs, or media bytes.
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::Read,
    path::PathBuf,
};
use url::{Host, Url};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Local(PathBuf),
    Direct(String),
}
fn err(x: impl ToString) -> String {
    x.to_string()
}
impl Source {
    pub fn parse(s: &OsStr) -> Result<Self, String> {
        if let Some(t) = s.to_str() {
            let test = t.trim();
            let lower = test.to_ascii_lowercase();
            if lower.starts_with("https://") || lower.starts_with("http://") {
                if test.len() > 3500 {
                    return Err("Media URL is too long".into());
                }
                let u = Url::parse(test).map_err(|_| "Malformed media URL")?;
                let local = matches!(u.host(),Some(Host::Ipv4(a)) if a.is_loopback())
                    || matches!(u.host(),Some(Host::Ipv6(a)) if a.is_loopback());
                if u.scheme() != "https" && !(u.scheme() == "http" && local) {
                    return Err("Use HTTPS media; HTTP only on this local test computer".into());
                }
                if u.host().is_none()
                    || !u.username().is_empty()
                    || u.password().is_some()
                    || u.fragment().is_some()
                {
                    return Err("Media URL must not contain credentials or a fragment".into());
                }
                let p = u.path().to_ascii_lowercase();
                if !(p.ends_with(".mp4") || p.ends_with(".m4v") || p.ends_with(".wmv")) {
                    return Err("Use a direct authorized MP4, M4V or WMV video URL; web pages and DRM services are not supported".into());
                }
                return Ok(Self::Direct(u.to_string()));
            }
        }
        let path = fs::canonicalize(s).map_err(err)?;
        let p = path.to_string_lossy();
        let cleaned = p.strip_prefix(r"\\?\").unwrap_or(&p);
        if cleaned.starts_with("UNC\\") || cleaned.starts_with(r"\\") {
            return Err("Select a local video file, not a network share".into());
        }
        if !path.is_file() {
            return Err("Select a local video file".into());
        }
        Ok(Self::Local(PathBuf::from(cleaned)))
    }
    pub fn id(&self) -> Result<String, String> {
        match self {
            Self::Direct(u) => {
                let mut h = Sha256::new();
                h.update(b"rave-rust-direct-url-v1\0");
                h.update(u.as_bytes());
                Ok(hex::encode(h.finalize()))
            }
            Self::Local(path) => {
                let mut f = File::open(path).map_err(err)?;
                let m = f.metadata().map_err(err)?;
                let modified = m.modified().map_err(err)?;
                let mut hash = Sha256::new();
                let mut buf = vec![0; 128 * 1024];
                loop {
                    let n = f.read(&mut buf).map_err(err)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buf[..n]);
                }
                let after = f.metadata().map_err(err)?;
                if m.len() != after.len() || modified != after.modified().map_err(err)? {
                    return Err("Video changed while reading it".into());
                }
                Ok(hex::encode(hash.finalize()))
            }
        }
    }
    pub fn label(&self) -> OsString {
        match self {
            Self::Local(p) => p.as_os_str().to_owned(),
            Self::Direct(u) => OsString::from(u),
        }
    }
    pub fn open(&self, hidden: bool) -> Result<(), String> {
        match self {
            Self::Local(p) => crate::gui::open(p, hidden),
            Self::Direct(u) => crate::gui::open_url(u, hidden),
        }
    }
    pub fn direct(&self) -> bool {
        matches!(self, Self::Direct(_))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_policy() {
        assert!(Source::parse(OsStr::new("https://example.com/movie.mp4")).is_ok());
        assert!(Source::parse(OsStr::new("http://127.0.0.1:9000/sample.mp4")).is_ok());
        for x in [
            "http://example.com/a.mp4",
            "https://u:p@example.com/a.mp4",
            "https://example.com/a.mp4#secret",
            "https://youtube.com/watch?v=x",
            "http://192.0.2.1/test.mp4",
        ] {
            assert!(Source::parse(OsStr::new(x)).is_err(), "{x}");
        }
    }
    #[test]
    fn canonical_identity() {
        let a = Source::parse(OsStr::new("https://EXAMPLE.COM:443/M.mp4?quality=2")).unwrap();
        let b = Source::parse(OsStr::new("https://example.com/M.mp4?quality=2")).unwrap();
        let c = Source::parse(OsStr::new("https://example.com/M.mp4?quality=3")).unwrap();
        assert_eq!(a.id().unwrap(), b.id().unwrap());
        assert_ne!(a.id().unwrap(), c.id().unwrap());
    }
}
