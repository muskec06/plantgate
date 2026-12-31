// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A server that only reads: one thread per connection, everything bounded.

#![expect(
    clippy::disallowed_methods,
    reason = "a client may stop in the middle of a frame"
)]

use crate::Exception;
use crate::frame::{HEADER, Header, MAX_BODY, Request, encode_answer, frame};
use crate::image::Stations;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Connections served at once; further ones are closed at once.
pub const MAX_CONNECTIONS: usize = 32;
/// How often a waiting connection looks whether the server stops.
const TICK: Duration = Duration::from_millis(100);
/// A connection without a request for this long is closed.
const IDLE: Duration = Duration::from_secs(60);
/// A frame that has begun must be complete within this time.
const FRAME: Duration = Duration::from_secs(2);

/// Answers what is not one of the reading functions: the station and the body of a request to the
/// body of its answer, at most 253 bytes.
pub type Other = Box<dyn Fn(u8, &[u8]) -> Result<Vec<u8>, Exception> + Send + Sync>;

/// A running server; dropping it stops it.
#[derive(Debug)]
pub struct Server {
    address: SocketAddr,
    stations: Arc<RwLock<Stations>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Server {
    /// Binds and starts to answer. Port 0 takes a free one, see [`Server::address`].
    pub fn start(address: impl ToSocketAddrs, stations: Stations) -> io::Result<Server> {
        let nothing = Box::new(|_, _: &[u8]| Err(Exception::IllegalFunction));
        Server::start_with(address, stations, nothing)
    }

    /// A server that lets somebody else answer what it does not know.
    pub fn start_with(
        address: impl ToSocketAddrs,
        stations: Stations,
        other: Other,
    ) -> io::Result<Server> {
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        // accept must return now and then to notice the stop
        listener.set_nonblocking(true)?;
        let stations = Arc::new(RwLock::new(stations));
        let stop = Arc::new(AtomicBool::new(false));
        let accept = {
            let (stations, stop) = (stations.clone(), stop.clone());
            std::thread::spawn(move || accept(&listener, &stations, &other.into(), &stop))
        };
        Ok(Server {
            address,
            stations,
            stop,
            accept: Some(accept),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Changes the images in one go: no request sees half of a change.
    pub fn update(&self, change: impl FnOnce(&mut Stations)) {
        change(
            &mut self
                .stations
                .write()
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(accept) = self.accept.take() {
            // it ends within a tick; a panic in it has nothing left to break
            let _ = accept.join();
        }
    }
}

fn accept(
    listener: &TcpListener,
    stations: &Arc<RwLock<Stations>>,
    other: &Arc<Other>,
    stop: &Arc<AtomicBool>,
) {
    let open = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        let Ok((stream, _)) = listener.accept() else {
            // nobody there, or out of handles: both pass
            std::thread::sleep(TICK / 10);
            continue;
        };
        if open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            continue;
        }
        open.fetch_add(1, Ordering::Relaxed);
        let (stations, other, stop) = (stations.clone(), other.clone(), stop.clone());
        let seat = Seat(open.clone());
        // when no thread can be made the closure is dropped, and with it the seat and the stream
        let _ = std::thread::Builder::new().spawn(move || {
            let _seat = seat;
            // a connection that fails just ends
            let _ = serve(stream, &stations, &other, &stop);
        });
    }
}

/// Counts a connection for as long as it lives.
struct Seat(Arc<AtomicUsize>);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn serve(
    mut stream: TcpStream,
    stations: &RwLock<Stations>,
    other: &Other,
    stop: &AtomicBool,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(TICK))?;
    stream.set_write_timeout(Some(FRAME))?;
    let mut buffer = [0; HEADER + MAX_BODY];
    loop {
        // wait long for the first byte, then only shortly for the rest
        fill(&mut stream, &mut buffer[..1], IDLE, stop)?;
        let begun = Instant::now();
        fill(&mut stream, &mut buffer[1..HEADER], FRAME, stop)?;
        let mut bytes = [0; HEADER];
        bytes.copy_from_slice(&buffer[..HEADER]);
        let Some(header) = Header::decode(bytes) else {
            return Ok(());
        };
        let body = &mut buffer[HEADER..HEADER + header.body];
        fill(
            &mut stream,
            body,
            FRAME.saturating_sub(begun.elapsed()),
            stop,
        )?;
        let answer = Request::decode(body).and_then(|request| {
            let stations = stations.read().unwrap_or_else(PoisonError::into_inner);
            let image = stations.get(&header.station).ok_or(Exception::NoStation)?;
            Ok((request.area, image.read(request)?))
        });
        let mut answer = encode_answer(body[0], &answer);
        if answer[1..] == [Exception::IllegalFunction.code()] {
            match other(header.station, body) {
                Ok(own) if (1..=MAX_BODY).contains(&own.len()) => answer = own,
                Ok(_) => {}
                Err(e) => answer[1] = e.code(),
            }
        }
        stream.write_all(&frame(header.transaction, header.station, &answer))?;
    }
}

/// Reads until the buffer is full, the time is over, the peer leaves or the server stops.
fn fill(
    stream: &mut TcpStream,
    buffer: &mut [u8],
    time: Duration,
    stop: &AtomicBool,
) -> io::Result<()> {
    let begun = Instant::now();
    let mut have = 0;
    while have < buffer.len() {
        if stop.load(Ordering::Relaxed) || begun.elapsed() > time {
            return Err(ErrorKind::TimedOut.into());
        }
        match stream.read(&mut buffer[have..]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => have += n,
            Err(e) => match e.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => {}
                _ => return Err(e),
            },
        }
    }
    Ok(())
}
