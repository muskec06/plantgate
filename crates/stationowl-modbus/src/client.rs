// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A client that reads one block at a time.

#![expect(clippy::disallowed_methods, reason = "a device may not answer")]

use crate::frame::{Exception, HEADER, Header, Request, Response, decode_answer, frame};
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The pause before a busy device is asked again.
const BUSY: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub enum Error {
    /// The connection is broken or too slow; connect again.
    Io(io::Error),
    /// The peer sent something that is not an answer; connect again.
    Protocol,
    /// The answer comes from another station than the one that was asked; connect again.
    Station(u8),
    /// The device refused; the connection is fine.
    Refused(Exception),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Protocol => f.write_str("the answer is not Modbus TCP"),
            Error::Station(n) => write!(f, "the answer comes from station {n}"),
            Error::Refused(e) => write!(f, "refused: {e:?} ({})", e.code()),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// The peer has closed the connection, as many devices do after a pause or after each answer.
    /// On a connection that has worked before this says nothing about the device.
    pub fn is_closed(&self) -> bool {
        use ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
        let closed = [
            BrokenPipe,
            ConnectionAborted,
            ConnectionReset,
            UnexpectedEof,
        ];
        matches!(self, Error::Io(e) if closed.contains(&e.kind()))
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Io(e)
    }
}

#[derive(Debug)]
pub struct Client {
    stream: TcpStream,
    timeout: Duration,
    transaction: u16,
}

impl Client {
    /// `timeout` holds for connecting and for each whole answer.
    pub fn connect(address: SocketAddr, timeout: Duration) -> Result<Client, Error> {
        let stream = TcpStream::connect_timeout(&address, timeout)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(Client {
            stream,
            timeout,
            transaction: 0,
        })
    }

    /// As `read`, but asks a device that is busy up to three times more.
    pub fn read_patiently(&mut self, station: u8, request: Request) -> Result<Response, Error> {
        for _ in 0..3 {
            match self.read(station, request) {
                // 5: it goes on with it, and has no answer yet
                Err(Error::Refused(Exception::Busy | Exception::Other(5))) => {
                    std::thread::sleep(BUSY);
                }
                done => return done,
            }
        }
        self.read(station, request)
    }

    pub fn read(&mut self, station: u8, request: Request) -> Result<Response, Error> {
        self.transaction = self.transaction.wrapping_add(1);
        let sent = frame(self.transaction, station, &request.encode());
        self.stream.write_all(&sent)?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let mut bytes = [0; HEADER];
            self.fill(&mut bytes, deadline)?;
            let header = Header::decode(bytes).ok_or(Error::Protocol)?;
            let mut body = vec![0; header.body];
            self.fill(&mut body, deadline)?;
            // an answer that came too late for an earlier request
            if header.transaction != self.transaction {
                continue;
            }
            if header.station != station {
                return Err(Error::Station(header.station));
            }
            let answer = decode_answer(request, &body).ok_or(Error::Protocol)?;
            return answer.map_err(Error::Refused);
        }
    }

    fn fill(&mut self, buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
        let mut have = 0;
        while have < buffer.len() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(Some(left))?;
            match self.stream.read(&mut buffer[have..]) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => have += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    return Err(ErrorKind::TimedOut.into());
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
