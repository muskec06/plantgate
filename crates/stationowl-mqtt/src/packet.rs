// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Packets and their bytes. Only what a client with QoS 0 and its broker say to each other;
//! everything else is malformed here.

/// The longest body that is read; a longer one is left out.
pub const MAX_BODY: usize = 64 * 1024;
/// The longest topic, in bytes.
pub const MAX_TOPIC: usize = 1024;
/// The first byte of a subscription that is refused.
pub(crate) const REFUSED: u8 = 0x80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Packet {
    Connect(Connect),
    /// 0 is welcome.
    ConnAck(u8),
    Publish {
        topic: String,
        payload: Vec<u8>,
        retained: bool,
    },
    Subscribe {
        id: u16,
        topics: Vec<String>,
    },
    /// For each topic 0 or [`REFUSED`].
    SubAck {
        id: u16,
        codes: Vec<u8>,
    },
    PingReq,
    PingResp,
    Disconnect,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Connect {
    /// 4 is MQTT 3.1.1.
    pub level: u8,
    pub client: String,
    pub user: Option<String>,
    pub password: Option<Vec<u8>>,
    /// Seconds after which a silent client is gone; 0 is never.
    pub keep_alive: u16,
}

impl std::fmt::Debug for Connect {
    /// Without the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Connect({}, level {})", self.client, self.level)
    }
}

/// The bytes are no packet that this crate knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

impl Packet {
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        let first = match self {
            Packet::Connect(c) => {
                put(&mut body, b"MQTT");
                let user = if c.user.is_some() { 0x80 } else { 0 };
                let password = if c.password.is_some() { 0x40 } else { 0 };
                // a clean session: nothing is kept for a client that is away
                body.extend([c.level, user | password | 0x02]);
                body.extend(c.keep_alive.to_be_bytes());
                put(&mut body, c.client.as_bytes());
                if let Some(user) = &c.user {
                    put(&mut body, user.as_bytes());
                }
                if let Some(password) = &c.password {
                    put(&mut body, password);
                }
                0x10
            }
            Packet::ConnAck(code) => {
                body.extend([0, *code]);
                0x20
            }
            Packet::Publish {
                topic,
                payload,
                retained,
            } => {
                put(&mut body, topic.as_bytes());
                body.extend(payload);
                0x30 | u8::from(*retained)
            }
            Packet::Subscribe { id, topics } => {
                body.extend(id.to_be_bytes());
                for topic in topics {
                    put(&mut body, topic.as_bytes());
                    body.push(0);
                }
                0x82
            }
            Packet::SubAck { id, codes } => {
                body.extend(id.to_be_bytes());
                body.extend(codes);
                0x90
            }
            Packet::PingReq => 0xC0,
            Packet::PingResp => 0xD0,
            Packet::Disconnect => 0xE0,
        };
        let mut out = vec![first];
        let mut left = body.len();
        loop {
            let more = if left > 127 { 0x80 } else { 0 };
            out.push((left % 128) as u8 | more);
            left /= 128;
            if left == 0 {
                break;
            }
        }
        out.extend(body);
        out
    }

    /// From the first byte and everything behind the length.
    pub fn decode(first: u8, body: &[u8]) -> Result<Packet, Malformed> {
        let mut rest = Rest(body);
        let packet = match first {
            0x10 => Packet::Connect(connect(&mut rest)?),
            0x20 => {
                let session = rest.byte()?;
                let code = rest.byte()?;
                // nothing is ever kept for a clean session, and a refusal keeps nothing either
                if session != 0 {
                    return Err(Malformed);
                }
                Packet::ConnAck(code)
            }
            // QoS 0; more was not asked for
            0x30 | 0x31 => {
                let topic = rest.text()?;
                if topic.is_empty() || wild(&topic) {
                    return Err(Malformed);
                }
                Packet::Publish {
                    topic,
                    payload: std::mem::take(&mut rest.0).to_vec(),
                    retained: first == 0x31,
                }
            }
            0x82 => {
                let id = rest.id()?;
                let mut topics = Vec::new();
                while topics.is_empty() || !rest.0.is_empty() {
                    let topic = rest.text()?;
                    if topic.is_empty() || rest.byte()? > 2 {
                        return Err(Malformed);
                    }
                    topics.push(topic);
                }
                Packet::Subscribe { id, topics }
            }
            0x90 => {
                let id = rest.id()?;
                let codes = std::mem::take(&mut rest.0).to_vec();
                if codes.is_empty() || codes.iter().any(|c| ![0, REFUSED].contains(c)) {
                    return Err(Malformed);
                }
                Packet::SubAck { id, codes }
            }
            0xC0 => Packet::PingReq,
            0xD0 => Packet::PingResp,
            0xE0 => Packet::Disconnect,
            _ => return Err(Malformed),
        };
        if rest.0.is_empty() {
            Ok(packet)
        } else {
            Err(Malformed)
        }
    }
}

fn connect(rest: &mut Rest) -> Result<Connect, Malformed> {
    if rest.field()? != b"MQTT" {
        return Err(Malformed);
    }
    let level = rest.byte()?;
    let flags = rest.byte()?;
    let has = |bit: u8| flags & bit != 0;
    let keep_alive = rest.number()?;
    let will = has(0x04);
    let will_fits = if will {
        flags >> 3 & 3 < 3
    } else {
        flags & 0x38 == 0
    };
    if has(0x01) || !will_fits || (has(0x40) && !has(0x80)) {
        return Err(Malformed);
    }
    let client = rest.text()?;
    if client.is_empty() && !has(0x02) {
        return Err(Malformed);
    }
    if will {
        // a last message is read and forgotten: nobody but the broker itself publishes here
        rest.text()?;
        rest.field()?;
    }
    Ok(Connect {
        level,
        client,
        user: has(0x80).then(|| rest.text()).transpose()?,
        password: has(0x40)
            .then(|| rest.field().map(<[u8]>::to_vec))
            .transpose()?,
        keep_alive,
    })
}

/// Whether a topic stands for several.
pub(crate) fn wild(topic: &str) -> bool {
    topic.contains(['+', '#'])
}

/// A length and what is so long. Callers keep it below 65,536 bytes.
fn put(body: &mut Vec<u8>, field: &[u8]) {
    body.extend((field.len() as u16).to_be_bytes());
    body.extend(field);
}

/// What is still to be read.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Malformed> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Malformed)?;
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }

    fn number(&mut self) -> Result<u16, Malformed> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn id(&mut self) -> Result<u16, Malformed> {
        self.number()
            .and_then(|id| if id == 0 { Err(Malformed) } else { Ok(id) })
    }

    fn field(&mut self) -> Result<&'a [u8], Malformed> {
        let length = self.number()?;
        self.take(usize::from(length))
    }

    fn text(&mut self) -> Result<String, Malformed> {
        let text = std::str::from_utf8(self.field()?).map_err(|_| Malformed)?;
        if text.contains('\0') {
            return Err(Malformed);
        }
        Ok(text.to_string())
    }
}

/// What a stream of bytes consists of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Packet(Packet),
    /// A body of so many bytes was too long and is left out.
    Skipped(usize),
}

/// Cuts a stream into packets, however its bytes arrive. It never keeps more than one body.
#[derive(Debug, Default)]
pub(crate) struct Splitter {
    bytes: Vec<u8>,
    /// Bytes of a body that nobody wants.
    skip: usize,
}

impl Splitter {
    pub fn push(&mut self, bytes: &[u8]) {
        let skipped = self.skip.min(bytes.len());
        self.skip -= skipped;
        self.bytes.extend(&bytes[skipped..]);
    }

    /// The next whole packet, or `None` until more bytes are there. After an error the stream has
    /// no meaning any more.
    pub fn next(&mut self) -> Result<Option<Piece>, Malformed> {
        let mut length = 0;
        let mut at = 1;
        loop {
            if at > 4 {
                return Err(Malformed);
            }
            let Some(byte) = self.bytes.get(at) else {
                return Ok(None);
            };
            length |= usize::from(byte & 0x7F) << (7 * (at - 1));
            at += 1;
            if byte & 0x80 == 0 {
                break;
            }
        }
        if length > MAX_BODY {
            let there = self.bytes.len().min(at + length);
            self.bytes.drain(..there);
            self.skip = at + length - there;
            return Ok(Some(Piece::Skipped(length)));
        }
        if self.bytes.len() < at + length {
            return Ok(None);
        }
        let packet = Packet::decode(self.bytes[0], &self.bytes[at..at + length])?;
        self.bytes.drain(..at + length);
        Ok(Some(Piece::Packet(packet)))
    }
}
