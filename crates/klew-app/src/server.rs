//! A loopback server, alive only while the window is.
//!
//! Why this exists, since it is a deviation from `CONSTRAINTS.md` C1 and has to
//! be defensible:
//!
//! A page a browser opened from a `file://` path is an *opaque origin*, and
//! browsers forbid opaque origins from touching the disk. So a report opened by
//! double-clicking cannot save anything; the most it can do is download a copy
//! into the Downloads folder, which is not the file the next run reads. Served
//! from `127.0.0.1` the same page is an ordinary origin and can hand its
//! decisions back, and this process — which holds the audit — writes the report
//! and its JSON where they already live.
//!
//! What that costs, stated plainly for whoever reviews this:
//!
//!   - It **listens**, on a port. It binds `127.0.0.1` explicitly, never
//!     `0.0.0.0`, so nothing off this machine can reach it.
//!   - The port is whatever the operating system hands out, and it is gone when
//!     the window closes.
//!   - Every request must carry a token generated at startup, so another
//!     program on the same machine cannot read a study's code or overwrite a
//!     report by guessing the port.
//!   - It makes no outbound connection of any kind. Nothing leaves the machine,
//!     which is the property C1 exists to protect.
//!
//! Written on `std::net` — no crate, nothing async, one thread per request and
//! a handful at a time, because it serves one reader looking at one report.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use klew_model::AuditResult;

/// What the server and the window share.
pub struct Shared {
    /// The audit behind the report being served. The page sends decisions; the
    /// report is rebuilt from this, so nothing large ever crosses the wire.
    pub audit: Mutex<Option<AuditResult>>,
    /// The file being served, and written back to.
    pub report: Mutex<Option<PathBuf>>,
}

impl Shared {
    pub fn new() -> Arc<Shared> {
        Arc::new(Shared {
            audit: Mutex::new(None),
            report: Mutex::new(None),
        })
    }
}

pub struct Serving {
    pub port: u16,
    pub token: String,
}

/// Starts the server and returns how to reach it.
///
/// Binding to port 0 asks the operating system for a free one, so two copies of
/// Klew never fight over a fixed number.
pub fn start(shared: Arc<Shared>) -> Result<Serving, String> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .map_err(|e| format!("cannot open a local port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("cannot read the port: {e}"))?
        .port();
    let token = token();
    let guard = token.clone();

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let shared = shared.clone();
            let guard = guard.clone();
            // A thread per request. The alternative is a runtime, and this
            // serves one person reading one report.
            std::thread::spawn(move || {
                let _ = answer(stream, &shared, &guard);
            });
        }
    });

    Ok(Serving { port, token })
}

fn answer(mut stream: TcpStream, shared: &Arc<Shared>, guard: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;

    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();

    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }

    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (target.as_str(), ""),
    };

    // Every request, including the page itself. A token in the URL is what
    // stops anything else on this machine reading the study's source out of a
    // report or writing over one.
    if !carries(query, guard) {
        return reply(&mut stream, "403 Forbidden", "text/plain", b"no");
    }

    match method.as_str() {
        "GET" => serve_file(&mut stream, shared, path),
        "PUT" | "POST" if path == "/save" => {
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body)?;
            let said = match String::from_utf8(body) {
                Ok(decisions) => crate::save::write_back(shared, &decisions),
                Err(_) => "The decisions were not readable text.".to_string(),
            };
            reply(
                &mut stream,
                "200 OK",
                "text/plain; charset=utf-8",
                said.as_bytes(),
            )
        }
        _ => reply(&mut stream, "404 Not Found", "text/plain", b"no"),
    }
}

fn carries(query: &str, guard: &str) -> bool {
    query
        .split('&')
        .filter_map(|pair| pair.strip_prefix("t="))
        .any(|value| value == guard)
}

/// Serves a file from the report's own folder, and nothing else.
fn serve_file(stream: &mut TcpStream, shared: &Arc<Shared>, path: &str) -> std::io::Result<()> {
    let Some(report) = shared.report.lock().ok().and_then(|held| held.clone()) else {
        return reply(stream, "404 Not Found", "text/plain", b"nothing to serve");
    };
    let Some(folder) = report.parent() else {
        return reply(stream, "404 Not Found", "text/plain", b"nothing to serve");
    };

    let name = path.trim_start_matches('/');
    let wanted = if name.is_empty() {
        report.clone()
    } else {
        folder.join(name)
    };

    // The folder and nothing above it. `..` in a URL is the oldest trick there
    // is, and this process can read every file the user can.
    if !inside(folder, &wanted) {
        return reply(stream, "403 Forbidden", "text/plain", b"no");
    }

    match std::fs::read(&wanted) {
        Ok(bytes) => {
            let kind = if wanted
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                "application/json"
            } else {
                "text/html; charset=utf-8"
            };
            reply(stream, "200 OK", kind, &bytes)
        }
        Err(_) => reply(stream, "404 Not Found", "text/plain", b"no such file"),
    }
}

/// Whether a path stays inside a folder once `..` has been resolved.
fn inside(folder: &Path, wanted: &Path) -> bool {
    let folder = folder.canonicalize().ok();
    let wanted = wanted.canonicalize().ok();
    match (folder, wanted) {
        (Some(folder), Some(wanted)) => wanted.starts_with(folder),
        _ => false,
    }
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// A token nobody can guess by trying.
///
/// Built from the operating system's own randomness, not from the clock: a
/// token derived from the time is one a program that knows roughly when Klew
/// started can search in a moment.
fn token() -> String {
    let mut bytes = [0u8; 16];
    getrandom(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
fn getrandom(into: &mut [u8]) {
    // SAFETY: the buffer is valid for its own length, which is what is passed.
    unsafe {
        winapi::um::ntsecapi::RtlGenRandom(
            into.as_mut_ptr() as *mut winapi::ctypes::c_void,
            into.len() as u32,
        );
    }
}

#[cfg(not(windows))]
fn getrandom(into: &mut [u8]) {
    use std::io::Read;
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        let _ = file.read_exact(into);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_without_the_token_is_refused() {
        assert!(carries("t=abc", "abc"));
        assert!(carries("x=1&t=abc", "abc"));
        assert!(!carries("", "abc"));
        assert!(!carries("t=", "abc"));
        assert!(!carries("t=abd", "abc"));
    }

    #[test]
    fn the_token_is_not_predictable() {
        // Two tokens in a row must not match, and must not be empty — a
        // constant token is the same as no token.
        let one = token();
        let two = token();
        assert_eq!(one.len(), 32);
        assert_ne!(one, two);
        assert!(one.chars().any(|c| c != '0'), "randomness did not arrive");
    }

    #[test]
    fn a_url_cannot_climb_out_of_the_report_folder() {
        // The oldest trick there is, and this process can read every file the
        // person running it can.
        let dir = std::env::temp_dir().join("klew_server_test");
        let _ = std::fs::create_dir_all(dir.join("inner"));
        std::fs::write(dir.join("inner/audit.html"), "<html></html>").expect("write");
        std::fs::write(dir.join("secret.txt"), "not yours").expect("write");

        let folder = dir.join("inner");
        assert!(inside(&folder, &folder.join("audit.html")));
        assert!(!inside(&folder, &folder.join("../secret.txt")));
    }
}
