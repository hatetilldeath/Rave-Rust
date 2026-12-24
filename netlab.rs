//! Test-only transport delay: forwards opaque TLS bytes between loopback endpoints.
//! It cannot listen on or relay to a non-loopback address.
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    thread,
    time::Duration,
};
fn flow(mut from: TcpStream, mut to: TcpStream, delay: u64, jitter: u64) {
    let mut b = [0u8; 16384];
    let mut n = 0u64;
    loop {
        match from.read(&mut b) {
            Ok(0) => break,
            Ok(sz) => {
                n += 1;
                let d = delay
                    + if jitter == 0 {
                        0
                    } else {
                        (n * 13) % (jitter + 1)
                    };
                thread::sleep(Duration::from_millis(d));
                if to.write_all(&b[..sz]).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = to.shutdown(Shutdown::Both);
    let _ = from.shutdown(Shutdown::Both);
}
pub fn proxy(
    bind: SocketAddr,
    target: SocketAddr,
    delay: u64,
    jitter: u64,
    drop_first: u64,
) -> io::Result<()> {
    if !bind.ip().is_loopback()
        || !target.ip().is_loopback()
        || delay > 500
        || jitter > 300
        || drop_first > 15000
    {
        return Err(io::Error::other(
            "netlab is limited to bounded loopback experiments",
        ));
    }
    let l = TcpListener::bind(bind)?;
    let mut count = 0;
    println!("netlab ready; base per-direction {delay} ms, jitter 0..{jitter} ms");
    for accepted in l.incoming() {
        let client = accepted?;
        let server = TcpStream::connect(target)?;
        client.set_nodelay(true)?;
        server.set_nodelay(true)?;
        count += 1;
        let a = client.try_clone()?;
        let b = server.try_clone()?;
        if count == 1 && drop_first > 0 {
            let c = client.try_clone()?;
            let s = server.try_clone()?;
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(drop_first));
                #[cfg(feature = "sync-bench")]
                println!("BENCH_DROP {}", crate::bench::clock_ms());
                let _ = c.shutdown(Shutdown::Both);
                let _ = s.shutdown(Shutdown::Both);
            });
        }
        thread::spawn(move || flow(a, server, delay, jitter));
        thread::spawn(move || flow(b, client, delay, jitter));
    }
    Ok(())
}

/// Serves one explicitly supplied, bounded, authorized test file on loopback.
pub fn media(bind: SocketAddr, file: &std::path::Path) -> io::Result<()> {
    if !bind.ip().is_loopback() {
        return Err(io::Error::other("test media server is loopback-only"));
    }
    let metadata = std::fs::metadata(file)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > 32 * 1024 * 1024 {
        return Err(io::Error::other("test media size must be 1..32 MiB"));
    }
    let bytes = std::sync::Arc::new(std::fs::read(file)?);
    let listener = TcpListener::bind(bind)?;
    println!("media test ready; {}", listener.local_addr()?);
    for stream in listener.incoming() {
        let mut s = stream?;
        let f = bytes.clone();
        thread::spawn(move || {
            let _ = http_video(&mut s, &f);
        });
    }
    Ok(())
}
fn http_video(s: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut req = Vec::with_capacity(2048);
    let mut b = [0; 1024];
    while !req.windows(4).any(|x| x == b"\r\n\r\n") {
        let n = s.read(&mut b)?;
        if n == 0 {
            return Ok(());
        }
        req.extend_from_slice(&b[..n]);
        if req.len() > 8192 {
            return Ok(());
        }
    }
    let Ok(text) = std::str::from_utf8(&req) else {
        return Ok(());
    };
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or("").split_ascii_whitespace();
    let method = first.next().unwrap_or("");
    let path = first.next().unwrap_or("");
    if path != "/sample.mp4" || !matches!(method, "GET" | "HEAD") {
        s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(());
    }
    let mut begin = 0usize;
    let mut end = bytes.len() - 1;
    let mut partial = false;
    if let Some(value) = lines.find_map(|l| {
        let (name, v) = l.split_once(':')?;
        name.eq_ignore_ascii_case("range").then_some(v.trim())
    }) {
        let result = (|| {
            let (a, b) = value.strip_prefix("bytes=")?.split_once('-')?;
            if a.is_empty() {
                let n = b.parse::<usize>().ok()?;
                if n == 0 {
                    return None;
                }
                begin = bytes.len().saturating_sub(n)
            } else {
                begin = a.parse().ok()?;
            }
            if !b.is_empty() && !a.is_empty() {
                end = b.parse::<usize>().ok()?.min(bytes.len() - 1)
            }
            if begin > end || begin >= bytes.len() {
                return None;
            }
            Some(())
        })();
        if result.is_none() {
            write!(s,"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",bytes.len())?;
            return Ok(());
        }
        partial = true;
    }
    let n = end - begin + 1;
    write!(s,"HTTP/1.1 {}\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n",if partial{"206 Partial Content"}else{"200 OK"},n)?;
    if partial {
        write!(
            s,
            "Content-Range: bytes {}-{}/{}\r\n",
            begin,
            end,
            bytes.len()
        )?;
    }
    s.write_all(b"\r\n")?;
    if method == "GET" {
        s.write_all(&bytes[begin..=end])?
    }
    Ok(())
}
