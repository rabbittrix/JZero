//! Minimal HTTP/1.1 helpers for native hosts (Phase 5).

use std::io::{Read, Write};
use std::net::TcpListener;

/// Parsed request line: `GET /path HTTP/1.1`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestLine {
    pub method: String,
    pub path: String,
}

impl RequestLine {
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        let method = parts.next()?.to_string();
        let path = parts.next()?.to_string();
        Some(Self { method, path })
    }
}

pub fn write_response(
    mut stream: impl Write,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

/// Accept one connection, read headers until blank line, invoke `handler`, then close.
pub fn serve_one(
    listener: TcpListener,
    handler: impl Fn(&RequestLine) -> (u16, String, Vec<u8>),
) -> std::io::Result<()> {
    let (mut stream, _) = listener.accept()?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
    let first = req.lines().next().unwrap_or("");
    let line = RequestLine::parse(first).unwrap_or(RequestLine {
        method: "GET".into(),
        path: "/".into(),
    });
    let (code, reason, body) = handler(&line);
    let ty = if body.starts_with(b"{") {
        "application/json"
    } else {
        "text/plain; charset=utf-8"
    };
    write_response(&mut stream, code, &reason, ty, &body)
}

/// Bind `addr` and handle a single HTTP request (demo / smoke tests).
pub fn listen_once(
    addr: &str,
    handler: impl Fn(&RequestLine) -> (u16, String, Vec<u8>),
) -> std::io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    serve_one(listener, handler)
}

#[cfg(test)]
mod tests {
    use super::RequestLine;

    #[test]
    fn parse_get() {
        let line = RequestLine::parse("GET /ping HTTP/1.1").expect("parse");
        assert_eq!(line.method, "GET");
        assert_eq!(line.path, "/ping");
    }
}
