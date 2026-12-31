// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A client that asks for topics and hears what is said about them.

#![expect(clippy::disallowed_methods, reason = "a broker may not answer")]

use crate::packet::{Connect, MAX_TOPIC, Malformed, Packet, Piece, REFUSED, Splitter, wild};
use crate::secure::{Distrust, Secure, Trust, again};
use std::collections::VecDeque;
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The broker is told that a client silent for this long is gone.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
/// Topics are asked for in packets of about this size.
const ASKED: usize = 16 * 1024;

/// Why a broker does not let a client in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It does not speak MQTT 3.1.1.
    Version,
    /// It does not like the name of the client.
    Name,
    /// It is not ready.
    Unavailable,
    /// A wrong user or password.
    Password,
    /// This user may not come in.
    NotAllowed,
    /// A code that MQTT has no name for.
    Other(u8),
}

impl Refusal {
    fn from_code(code: u8) -> Refusal {
        match code {
            1 => Refusal::Version,
            2 => Refusal::Name,
            3 => Refusal::Unavailable,
            4 => Refusal::Password,
            5 => Refusal::NotAllowed,
            code => Refusal::Other(code),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    /// The connection is broken or too slow; connect again.
    Io(io::Error),
    /// The peer sent something that a broker does not send; connect again.
    Protocol,
    Refused(Refusal),
    /// It is not the broker that was meant, as far as can be seen. Nothing was said to it.
    Distrust(Distrust),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Protocol => f.write_str("the answer is not MQTT 3.1.1"),
            Error::Refused(why) => write!(f, "refused: {why:?}"),
            Error::Distrust(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Io(e)
    }
}

impl From<Malformed> for Error {
    fn from(_: Malformed) -> Error {
        Error::Protocol
    }
}

/// All that a client ever says. There is no word in it for telling a value, so that nothing of
/// stationowl can publish to a broker of a plant (D-010, D-103).
enum Said {
    Hello(Connect),
    Listen { id: u16, topics: Vec<String> },
    Ping,
    Goodbye,
}

impl Said {
    fn encode(self) -> Vec<u8> {
        let packet = match self {
            Said::Hello(connect) => Packet::Connect(connect),
            Said::Listen { id, topics } => Packet::Subscribe { id, topics },
            Said::Ping => Packet::PingReq,
            Said::Goodbye => Packet::Disconnect,
        };
        packet.encode()
    }
}

fn fits(topic: &str) -> bool {
    !topic.is_empty() && topic.len() <= MAX_TOPIC && !wild(topic)
}

/// Who comes in. The name must be another one for each client of a broker.
#[derive(Clone, Default)]
pub struct Login {
    pub name: String,
    pub user: Option<String>,
    /// Only together with a user. Without TLS it goes over the network as it is.
    pub password: Option<String>,
}

impl fmt::Debug for Login {
    /// Without the password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Login({}, {:?})", self.name, self.user)
    }
}

/// What somebody told the broker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub topic: String,
    pub payload: Vec<u8>,
    /// The broker kept it from before this client came; nobody knows how old it is.
    pub retained: bool,
}

/// The way to the broker.
enum Line {
    Plain(TcpStream),
    Secure(Box<Secure>),
}

impl Line {
    /// How many bytes came, or `None` when it is worth asking again.
    fn read(&mut self, buffer: &mut [u8], wait: Duration) -> Result<Option<usize>, Error> {
        match self {
            Line::Plain(stream) => {
                stream.set_read_timeout(Some(wait))?;
                match stream.read(buffer) {
                    Ok(n) => Ok(Some(n)),
                    Err(e) if again(&e) => Ok(None),
                    Err(e) => Err(Error::Io(e)),
                }
            }
            Line::Secure(secure) => secure.read(buffer, wait),
        }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Line::Plain(stream) => stream.write_all(bytes),
            Line::Secure(secure) => secure.write(bytes),
        }
    }
}

pub struct Client {
    line: Line,
    splitter: Splitter,
    heard: VecDeque<Message>,
    refused: Vec<String>,
    timeout: Duration,
    /// When something was sent last.
    spoken: Instant,
    /// Since when an answer to a ping is missing.
    asked: Option<Instant>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let how = match self.line {
            Line::Plain(_) => "plain",
            Line::Secure(_) => "TLS",
        };
        write!(f, "Client({how})")
    }
}

impl Client {
    /// Comes in and asks for the topics. `timeout` holds for connecting and for each answer.
    pub fn connect(
        address: SocketAddr,
        login: &Login,
        topics: &[String],
        timeout: Duration,
    ) -> Result<Client, Error> {
        Client::come(address, None, login, topics, timeout)
    }

    /// The same over TLS. The broker has to show a certificate for `name`, a host name or an
    /// address, from an authority of `trust`; before that nothing of the login is said.
    pub fn connect_secure(
        address: SocketAddr,
        (trust, name): (&Trust, &str),
        login: &Login,
        topics: &[String],
        timeout: Duration,
    ) -> Result<Client, Error> {
        Client::come(address, Some((trust, name)), login, topics, timeout)
    }

    fn come(
        address: SocketAddr,
        secure: Option<(&Trust, &str)>,
        login: &Login,
        topics: &[String],
        timeout: Duration,
    ) -> Result<Client, Error> {
        let short = |text: &Option<String>| text.as_ref().is_none_or(|t| t.len() <= MAX_TOPIC);
        if !topics.iter().all(|t| fits(t))
            || login.name.len() > MAX_TOPIC
            || !short(&login.user)
            || !short(&login.password)
            || (login.password.is_some() && login.user.is_none())
        {
            return Err(Error::Io(ErrorKind::InvalidInput.into()));
        }
        let stream = TcpStream::connect_timeout(&address, timeout)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(timeout))?;
        let line = match secure {
            None => Line::Plain(stream),
            Some((trust, name)) => {
                let deadline = Instant::now() + timeout;
                Line::Secure(Box::new(Secure::greet(stream, trust, name, deadline)?))
            }
        };
        let mut client = Client {
            line,
            splitter: Splitter::default(),
            heard: VecDeque::new(),
            refused: Vec::new(),
            timeout,
            spoken: Instant::now(),
            asked: None,
        };
        client.send(Said::Hello(Connect {
            level: 4,
            client: login.name.clone(),
            user: login.user.clone(),
            password: login.password.clone().map(String::into_bytes),
            keep_alive: KEEP_ALIVE.as_secs() as u16,
        }))?;
        match client.packet(Instant::now() + timeout)? {
            Some(Packet::ConnAck(0)) => {}
            Some(Packet::ConnAck(code)) => return Err(Error::Refused(Refusal::from_code(code))),
            Some(_) => return Err(Error::Protocol),
            None => return Err(Error::Io(ErrorKind::TimedOut.into())),
        }
        client.listen(topics)?;
        Ok(client)
    }

    /// Asks for more topics. The broker tells what it has kept of them, also of those that were
    /// asked for before. One packet after the other: the next when the last is answered.
    pub fn listen(&mut self, topics: &[String]) -> Result<(), Error> {
        if !topics.iter().all(|t| fits(t)) {
            return Err(Error::Io(ErrorKind::InvalidInput.into()));
        }
        let mut left = topics;
        let mut id: u16 = 0;
        while !left.is_empty() {
            let mut size = 0;
            let fitting = left.iter().take_while(|topic| {
                size += topic.len() + 3;
                size <= ASKED
            });
            let (part, rest) = left.split_at(fitting.count());
            left = rest;
            // 0 is no number of a packet
            id = id % u16::MAX + 1;
            self.send(Said::Listen {
                id,
                topics: part.to_vec(),
            })?;
            let deadline = Instant::now() + self.timeout;
            let codes = loop {
                match self.packet(deadline)? {
                    // values may come before the answer
                    Some(Packet::Publish {
                        topic,
                        payload,
                        retained,
                    }) => self.heard.push_back(Message {
                        topic,
                        payload,
                        retained,
                    }),
                    Some(Packet::SubAck { id: same, codes }) if same == id => break codes,
                    Some(Packet::PingResp) => self.asked = None,
                    Some(_) => return Err(Error::Protocol),
                    None => return Err(Error::Io(ErrorKind::TimedOut.into())),
                }
            };
            if codes.len() != part.len() {
                return Err(Error::Protocol);
            }
            let refused = part.iter().zip(codes).filter(|(_, code)| *code == REFUSED);
            self.refused.extend(refused.map(|(topic, _)| topic.clone()));
        }
        Ok(())
    }

    /// Topics that the broker does not let this client hear.
    pub fn refused(&self) -> &[String] {
        &self.refused
    }

    /// The next message, or `None` when nothing was said within `wait`. The broker is asked now and
    /// then whether it is still there, so this must be called again and again.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Message>, Error> {
        let end = Instant::now() + wait;
        loop {
            if let Some(message) = self.heard.pop_front() {
                return Ok(Some(message));
            }
            let now = Instant::now();
            if self.asked.is_some_and(|asked| now >= asked + self.timeout) {
                return Err(Error::Io(ErrorKind::TimedOut.into()));
            }
            if self.asked.is_none() && now >= self.spoken + KEEP_ALIVE / 2 {
                self.send(Said::Ping)?;
                self.asked = Some(now);
            }
            let next = match self.asked {
                Some(asked) => asked + self.timeout,
                None => self.spoken + KEEP_ALIVE / 2,
            };
            match self.packet(end.min(next))? {
                Some(Packet::Publish {
                    topic,
                    payload,
                    retained,
                }) => {
                    return Ok(Some(Message {
                        topic,
                        payload,
                        retained,
                    }));
                }
                Some(Packet::PingResp) => self.asked = None,
                Some(_) => return Err(Error::Protocol),
                None if Instant::now() >= end => return Ok(None),
                None => {}
            }
        }
    }

    fn send(&mut self, said: Said) -> io::Result<()> {
        self.spoken = Instant::now();
        self.line.write(&said.encode())
    }

    /// The next packet, or `None` when the time is over. What is there already is given in any case.
    fn packet(&mut self, deadline: Instant) -> Result<Option<Packet>, Error> {
        loop {
            match self.splitter.next()? {
                Some(Piece::Packet(packet)) => return Ok(Some(packet)),
                // too long for a value; its tag grows old
                Some(Piece::Skipped(_)) => continue,
                None => {}
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let mut buffer = [0; 16 * 1024];
            match self.line.read(&mut buffer, left)? {
                Some(0) => return Err(Error::Io(ErrorKind::UnexpectedEof.into())),
                Some(n) => self.splitter.push(&buffer[..n]),
                None => {}
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // out of politeness; the connection ends anyway
        let _ = self.send(Said::Goodbye);
        if let Line::Secure(secure) = &mut self.line {
            secure.close();
        }
    }
}
