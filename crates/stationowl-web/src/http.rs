// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A small HTTP/1.1 server (D-039). One request per connection, everything bounded, loopback
//! only. It knows nothing about plants.

#![expect(
    clippy::disallowed_methods,
    reason = "a browser may stop in the middle of a request"
)]

use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Connections at once; further ones are told to come back later.
pub const MAX_CONNECTIONS: usize = 64;
/// Request line and headers together.
pub const MAX_HEAD: usize = 8 * 1024;
pub const MAX_BODY: usize = 4 * 1024;
/// A model may be longer than everything else.
pub const MAX_MODEL: usize = 8 * 1024 * 1024;
const MODEL: &str = "/api/model";
/// A whole request must arrive within this time.
pub const ARRIVE: Duration = Duration::from_secs(2);
/// A reader that takes nothing for this long is dropped.
const TAKE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: String,
    /// Decoded, without the query.
    pub path: String,
    pub query: HashMap<String, String>,
    /// Names in lower case.
    pub headers: HashMap<String, String>,
    pub body: String,
}

/// Writes an endless answer until it fails or the server stops.
pub type Stream = Box<dyn FnOnce(&mut dyn Write, &AtomicBool) -> io::Result<()> + Send>;

pub enum Answer {
    Whole {
        status: u16,
        kind: &'static str,
        body: String,
    },
    /// JSON that sets a cookie.
    Cookie {
        cookie: String,
        body: String,
    },
    /// A picture.
    Picture {
        kind: &'static str,
        body: Vec<u8>,
    },
    Stream {
        kind: &'static str,
        write: Stream,
    },
}

impl Answer {
    pub fn text(status: u16, text: &str) -> Answer {
        Answer::Whole {
            status,
            kind: "text/plain; charset=utf-8",
            body: format!("{text}\n"),
        }
    }
}

pub type Handler = Arc<dyn Fn(&Request) -> Answer + Send + Sync>;

/// A running server; dropping it stops it.
pub struct Server {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Server {
    /// Listens on this computer only. Port 0 takes a free one.
    pub fn start(port: u16, handler: Handler) -> io::Result<Server> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = listener.local_addr()?;
        // accept must return now and then to notice the stop
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let accept =
            std::thread::Builder::new().spawn(move || accept(&listener, &handler, &seen))?;
        Ok(Server {
            address,
            stop,
            accept: Some(accept),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(accept) = self.accept.take() {
            // a panic in it has nothing left to break
            let _ = accept.join();
        }
    }
}

/// Counts a connection for as long as it lives.
struct Seat(Arc<AtomicUsize>);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn accept(listener: &TcpListener, handler: &Handler, stop: &Arc<AtomicBool>) {
    let open = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        let Ok((mut stream, _)) = listener.accept() else {
            // nobody there, or out of handles: both pass
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let full = open.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS;
        let seat = Seat(open.clone());
        if full {
            // a few bytes into an empty buffer: this does not wait
            let _ = stream.set_nonblocking(true);
            let _ = answer(&mut stream, Answer::text(503, "too many connections"), stop);
            continue;
        }
        let (handler, stop) = (handler.clone(), stop.clone());
        // when no thread can be made the closure is dropped, and with it the seat and the stream
        let _ = std::thread::Builder::new().spawn(move || {
            let _seat = seat;
            // a connection that fails just ends
            let _ = serve(stream, &handler, &stop);
        });
    }
}

fn serve(mut stream: TcpStream, handler: &Handler, stop: &AtomicBool) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(TAKE))?;
    let reply = match receive(&mut stream)? {
        Ok(request) => handler(&request),
        Err((status, text)) => Answer::text(status, text),
    };
    answer(&mut stream, reply, stop)?;
    // closing with unread bytes would throw the answer away on the other side
    stream.shutdown(std::net::Shutdown::Write)?;
    let until = Instant::now() + Duration::from_millis(500);
    let mut rest = Vec::new();
    while rest.len() < 64 * 1024 && more(&mut stream, &mut rest, usize::MAX, until)? {}
    Ok(())
}

type Refused = (u16, &'static str);

/// Reads up to `limit` bytes more; false at the end of the stream.
fn more(
    stream: &mut TcpStream,
    bytes: &mut Vec<u8>,
    limit: usize,
    until: Instant,
) -> io::Result<bool> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(ErrorKind::TimedOut.into());
    }
    stream.set_read_timeout(Some(left))?;
    let mut chunk = [0; 2048];
    let size = limit.min(chunk.len());
    match stream.read(&mut chunk[..size]) {
        Ok(n) => {
            bytes.extend(&chunk[..n]);
            Ok(n > 0)
        }
        Err(e) if e.kind() == ErrorKind::Interrupted => Ok(true),
        Err(e) if e.kind() == ErrorKind::WouldBlock => Err(ErrorKind::TimedOut.into()),
        Err(e) => Err(e),
    }
}

fn receive(stream: &mut TcpStream) -> io::Result<Result<Request, Refused>> {
    let until = Instant::now() + ARRIVE;
    let late = Ok(Err((408, "the request took too long")));
    let mut bytes = Vec::new();
    let head = loop {
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if bytes.len() >= MAX_HEAD {
            return Ok(Err((431, "the headers are too long")));
        }
        let limit = MAX_HEAD - bytes.len();
        match more(stream, &mut bytes, limit, until) {
            Ok(true) => {}
            Ok(false) => return Err(ErrorKind::UnexpectedEof.into()),
            Err(e) if e.kind() == ErrorKind::TimedOut => return late,
            Err(e) => return Err(e),
        }
    };
    let mut body = bytes.split_off(head + 4);
    let mut request = match parse(&bytes[..head]) {
        Ok(request) => request,
        Err(refused) => return Ok(Err(refused)),
    };
    let length = match request.headers.get("content-length") {
        None => 0,
        Some(text) if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) => {
            text.parse().unwrap_or(usize::MAX)
        }
        Some(_) => return Ok(Err((400, "the length is not a number"))),
    };
    let most = if request.path == MODEL {
        MAX_MODEL
    } else {
        MAX_BODY
    };
    if length > most {
        return Ok(Err((413, "the body is too long")));
    }
    // a second more for every 100 kB
    let until = until + Duration::from_secs(length as u64 / 100_000);
    while body.len() < length {
        let limit = length - body.len();
        match more(stream, &mut body, limit, until) {
            Ok(true) => {}
            Ok(false) => return Err(ErrorKind::UnexpectedEof.into()),
            Err(e) if e.kind() == ErrorKind::TimedOut => return late,
            Err(e) => return Err(e),
        }
    }
    body.truncate(length);
    match String::from_utf8(body) {
        Ok(body) => request.body = body,
        Err(_) => return Ok(Err((400, "the body is not UTF-8"))),
    }
    Ok(Ok(request))
}

fn is_token(text: &str) -> bool {
    let sign = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !text.is_empty() && text.bytes().all(sign)
}

/// The request line and the headers, without the empty line.
fn parse(head: &[u8]) -> Result<Request, Refused> {
    let wrong = (400, "this is not an HTTP request");
    let head = std::str::from_utf8(head).map_err(|_| wrong)?;
    if head.bytes().any(|b| b == 0) {
        return Err(wrong);
    }
    let mut lines = head.split("\r\n");
    let mut parts = lines.next().ok_or(wrong)?.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v), None) if is_token(m) => (m, t, v),
        _ => return Err(wrong),
    };
    if !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err((505, "only HTTP/1.1"));
    }
    let mut headers = HashMap::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(wrong)?;
        if !is_token(name) || value.contains(['\r', '\n']) {
            return Err(wrong);
        }
        let name = name.to_ascii_lowercase();
        let value = value.trim_matches([' ', '\t']).to_string();
        if name == "transfer-encoding" {
            return Err((501, "send the body with its length"));
        }
        let once = matches!(
            name.as_str(),
            "host" | "origin" | "content-length" | "content-type"
        );
        if headers.insert(name, value).is_some() && once {
            return Err((400, "a header is there twice"));
        }
    }
    if !target.starts_with('/') {
        return Err((400, "the address must begin with /"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let unreadable = (400, "the address cannot be read");
    let mut fields = HashMap::new();
    for field in query.split('&').filter(|f| !f.is_empty()) {
        let (key, value) = field.split_once('=').unwrap_or((field, ""));
        let read = |text: &str| decode(&text.replace('+', " ")).ok_or(unreadable);
        fields.insert(read(key)?, read(value)?);
    }
    Ok(Request {
        method: method.to_string(),
        path: decode(path).ok_or(unreadable)?,
        query: fields,
        headers,
        body: String::new(),
    })
}

/// `%2F` → `/`
fn decode(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut digit = || char::from(bytes.next()?).to_digit(16);
        out.push((digit()? * 16 + digit()?) as u8);
    }
    String::from_utf8(out).ok()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        421 => "Misdirected Request",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        _ => "Internal Server Error",
    }
}

fn answer(stream: &mut TcpStream, answer: Answer, stop: &AtomicBool) -> io::Result<()> {
    let (status, kind) = match &answer {
        Answer::Whole { status, kind, .. } => (*status, *kind),
        Answer::Cookie { .. } => (200, "application/json"),
        Answer::Picture { kind, .. } | Answer::Stream { kind, .. } => (200, *kind),
    };
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {kind}\r\n",
        reason(status)
    );
    let length = match &answer {
        Answer::Whole { body, .. } | Answer::Cookie { body, .. } => Some(body.len()),
        Answer::Picture { body, .. } => Some(body.len()),
        Answer::Stream { .. } => None,
    };
    if let Some(length) = length {
        head += &format!("Content-Length: {length}\r\n");
    }
    if let Answer::Cookie { cookie, .. } = &answer {
        head += &format!("Set-Cookie: {cookie}\r\n");
    }
    // nothing is loaded from elsewhere, framed elsewhere or read by pages from elsewhere
    let policy = match kind.split(';').next() {
        Some("text/html") => {
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
             img-src 'self' data:; base-uri 'none'; form-action 'none'"
        }
        // a drawing that is opened by itself brings its styles along
        Some("image/svg+xml") => "default-src 'none'; style-src 'unsafe-inline'",
        _ => "default-src 'none'",
    };
    head += &format!(
        "Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n\
         Content-Security-Policy: {policy}; frame-ancestors 'none'\r\n\r\n"
    );
    match answer {
        Answer::Whole { body, .. } | Answer::Cookie { body, .. } => {
            stream.write_all((head + &body).as_bytes())
        }
        Answer::Picture { body, .. } => {
            stream.write_all(head.as_bytes())?;
            stream.write_all(&body)
        }
        Answer::Stream { write, .. } => {
            stream.write_all(head.as_bytes())?;
            write(stream, stop)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_taken_apart() {
        let r = parse(
            b"GET /api/history?tag=HPU%2FPT1&from=a+b&x HTTP/1.1\r\nHost: localhost\r\nX-A:\t1 ",
        )
        .unwrap();
        assert_eq!(
            (r.method.as_str(), r.path.as_str()),
            ("GET", "/api/history")
        );
        assert_eq!(
            (r.query["tag"].as_str(), r.query["from"].as_str()),
            ("HPU/PT1", "a b")
        );
        assert_eq!(
            (r.headers["host"].as_str(), r.headers["x-a"].as_str()),
            ("localhost", "1")
        );
    }

    #[test]
    fn broken_requests_are_refused() {
        let status = |head: &[u8]| parse(head).unwrap_err().0;
        for wrong in [
            &b""[..],
            b"GET",
            b"GET /",
            b"GET  / HTTP/1.1",
            b"GET / HTTP/1.1 x",
            b"G(T / HTTP/1.1",
            b"GET x HTTP/1.1",
            b"GET http://localhost/ HTTP/1.1",
            b"GET /%zz HTTP/1.1",
            b"GET /%2 HTTP/1.1",
            b"GET /%ff HTTP/1.1",
            b"GET / HTTP/1.1\r\nno colon",
            b"GET / HTTP/1.1\r\nHost : a",
            b"GET / HTTP/1.1\r\nA: b\r\n folded: c",
            b"GET / HTTP/1.1\r\nA: b\nB: c",
            b"GET / HTTP/1.1\r\nHost: a\r\nhost: b",
            b"GET /\xff HTTP/1.1",
        ] {
            assert_eq!(status(wrong), 400, "{}", String::from_utf8_lossy(wrong));
        }
        assert_eq!(status(b"GET / HTTP/2"), 505);
        assert_eq!(
            status(b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked"),
            501
        );
    }
}
