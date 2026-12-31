// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Tests: whatever comes over the line is a packet or a refusal, never a panic and never a wait
//! without end. What is right is said here in other words than in `packet.rs`.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use crate::noise::{Noise, each};
use crate::packet::{Connect, MAX_BODY, Packet, Piece, Splitter};
use crate::{Broker, Client, Error, Login, MAX_TOPIC};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

fn must(right: bool, fault: &str) -> Result<(), String> {
    right.then_some(()).ok_or(fault.to_string())
}

fn text(noise: &mut Noise) -> String {
    let parts = ["pump", "/", "ü", "°C", "a", "+", "#", "1"];
    let count = 1 + noise.below(5);
    (0..count)
        .map(|_| parts[noise.below(parts.len())])
        .collect()
}

fn topic(noise: &mut Noise) -> String {
    text(noise).replace(['+', '#'], "/")
}

fn packet(noise: &mut Noise) -> Packet {
    match noise.below(9) {
        0 => {
            let user = (noise.below(2) == 0).then(|| text(noise));
            let password = user.is_some() && noise.below(2) == 0;
            Packet::Connect(Connect {
                level: if noise.below(4) == 0 { noise.byte() } else { 4 },
                client: if noise.below(4) == 0 {
                    String::new()
                } else {
                    text(noise)
                },
                user,
                password: password.then(|| noise.bytes(9)),
                keep_alive: noise.word(),
            })
        }
        1 => Packet::ConnAck(noise.byte()),
        2 => Packet::Subscribe {
            id: noise.word().max(1),
            topics: (0..=noise.below(4)).map(|_| text(noise)).collect(),
        },
        3 => Packet::SubAck {
            id: noise.word().max(1),
            codes: (0..=noise.below(4))
                .map(|_| [0, 0x80][noise.below(2)])
                .collect(),
        },
        4 => Packet::PingReq,
        5 => Packet::PingResp,
        6 => Packet::Disconnect,
        _ => Packet::Publish {
            topic: topic(noise),
            // the length takes one, two or three bytes
            payload: match noise.below(12) {
                0 => vec![7; 16_300 + noise.below(200)],
                1 => vec![7; 100 + noise.below(60)],
                _ => noise.bytes(20),
            },
            retained: noise.below(2) == 0,
        },
    }
}

/// A length and what is so long, taken from the front.
fn field<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let [high, low, rest @ ..] = *bytes else {
        return None;
    };
    let length = usize::from(*high) * 256 + usize::from(*low);
    *bytes = rest.get(length..)?;
    Some(&rest[..length])
}

fn words(bytes: &mut &[u8]) -> Option<String> {
    let found = String::from_utf8(field(bytes)?.to_vec()).ok()?;
    found.chars().all(|c| c != '\0').then_some(found)
}

/// What a packet says; this reader is slow and has no other use.
fn meaning(first: u8, body: &[u8]) -> Option<Packet> {
    let mut rest = body;
    match (first >> 4, first & 15) {
        (1, 0) => {
            let [
                0,
                4,
                b'M',
                b'Q',
                b'T',
                b'T',
                level,
                flags,
                k1,
                k2,
                more @ ..,
            ] = body
            else {
                return None;
            };
            let on: Vec<bool> = (0..8).map(|bit| flags & (1 << bit) != 0).collect();
            // bit 0 is reserved, 1 a clean session, 2 a last message, 3 to 5 about it, 6 a password
            let last_message = u8::from(on[3]) + 2 * u8::from(on[4]);
            let unasked = !on[2] && (on[3] || on[4] || on[5]);
            if on[0] || last_message == 3 || unasked || (on[6] && !on[7]) {
                return None;
            }
            rest = more;
            let client = words(&mut rest)?;
            if client.is_empty() && !on[1] {
                return None;
            }
            if on[2] {
                words(&mut rest)?;
                field(&mut rest)?;
            }
            let user = if on[7] { Some(words(&mut rest)?) } else { None };
            let password = if on[6] {
                Some(field(&mut rest)?.to_vec())
            } else {
                None
            };
            rest.is_empty().then_some(Packet::Connect(Connect {
                level: *level,
                client,
                user,
                password,
                keep_alive: u16::from(*k1) * 256 + u16::from(*k2),
            }))
        }
        (2, 0) => match body {
            [0, code] => Some(Packet::ConnAck(*code)),
            _ => None,
        },
        (3, kept @ (0 | 1)) => {
            let topic = words(&mut rest)?;
            let one = !topic.is_empty() && !topic.contains('+') && !topic.contains('#');
            one.then(|| Packet::Publish {
                topic,
                payload: rest.to_vec(),
                retained: kept == 1,
            })
        }
        (8, 2) | (9, 0) => {
            let [a, b, more @ ..] = body else {
                return None;
            };
            let id = u16::from(*a) * 256 + u16::from(*b);
            if id == 0 || more.is_empty() {
                return None;
            }
            if first == 0x90 {
                let known = more.iter().all(|c| *c == 0 || *c == 128);
                return known.then(|| Packet::SubAck {
                    id,
                    codes: more.to_vec(),
                });
            }
            rest = more;
            let mut topics = Vec::new();
            while !rest.is_empty() {
                let topic = words(&mut rest)?;
                let [0..=2, after @ ..] = rest else {
                    return None;
                };
                rest = after;
                if topic.is_empty() {
                    return None;
                }
                topics.push(topic);
            }
            Some(Packet::Subscribe { id, topics })
        }
        (12, 0) if body.is_empty() => Some(Packet::PingReq),
        (13, 0) if body.is_empty() => Some(Packet::PingResp),
        (14, 0) if body.is_empty() => Some(Packet::Disconnect),
        _ => None,
    }
}

/// What a whole stream says: its pieces, and whether it ends with nonsense.
fn story(mut bytes: &[u8]) -> (Vec<Piece>, bool) {
    let mut pieces = Vec::new();
    while let [first, rest @ ..] = bytes {
        let size = rest.iter().take(4).take_while(|b| **b >= 128).count();
        if size == 4 {
            return (pieces, true);
        }
        if rest.len() <= size {
            break;
        }
        let length = (0..=size)
            .rev()
            .fold(0, |all, i| all * 128 + usize::from(rest[i] % 128));
        let body = &rest[size + 1..];
        if length > MAX_BODY {
            pieces.push(Piece::Skipped(length));
            bytes = body.get(length..).unwrap_or_default();
            continue;
        }
        let Some(body) = body.get(..length) else {
            break;
        };
        let Some(packet) = meaning(*first, body) else {
            return (pieces, true);
        };
        pieces.push(Piece::Packet(packet));
        bytes = &rest[size + 1 + length..];
    }
    (pieces, false)
}

/// What the splitter says when the bytes come in parts of the size that `cut` gives.
fn split(bytes: &[u8], mut cut: impl FnMut() -> usize) -> (Vec<Piece>, bool) {
    let (mut splitter, mut pieces, mut rest) = (Splitter::default(), Vec::new(), bytes);
    while !rest.is_empty() {
        let (part, after) = rest.split_at(cut().clamp(1, rest.len()));
        rest = after;
        splitter.push(part);
        loop {
            match splitter.next() {
                Ok(Some(piece)) => pieces.push(piece),
                Ok(None) => break,
                Err(_) => return (pieces, true),
            }
        }
    }
    (pieces, false)
}

#[test]
fn a_packet_is_read_as_it_was_written() {
    let make = |noise: &mut Noise| noise.next().to_be_bytes().to_vec();
    each("packets", 30_000, make, |seed| {
        let mut noise = Noise(u64::from_be_bytes(seed.try_into().unwrap()));
        let packet = packet(&mut noise);
        let (pieces, nonsense) = story(&packet.encode());
        let right = pieces == [Piece::Packet(packet.clone())] && !nonsense;
        must(right, &format!("{packet:?} is written as {pieces:?}"))
    });
}

#[test]
fn a_stream_is_what_it_says_however_it_is_cut() {
    let make = |noise: &mut Noise| {
        let mut bytes: Vec<u8> = Vec::new();
        for _ in 0..=noise.below(4) {
            let mut packet = packet(noise).encode();
            match noise.below(6) {
                0 => noise.spoil(&mut packet),
                1 => packet = noise.bytes(9),
                // the length beside the right one, or one that no body has
                2 => packet[1] = packet[1].wrapping_add(1),
                3 if noise.below(8) == 0 => {
                    packet = vec![0x30, 0x81 + noise.below(2) as u8, 0x80, 4];
                    packet.extend(vec![0; MAX_BODY + 1 + noise.below(3)]);
                }
                _ => {}
            }
            bytes.extend(packet);
        }
        bytes
    };
    each("streams", 60_000, make, |bytes| {
        let right = story(bytes);
        let mut sizes = Noise(bytes.len() as u64);
        let small = if bytes.len() < 300 { 12 } else { 9_000 };
        for (how, told) in [
            ("whole", split(bytes, || bytes.len())),
            ("in parts", split(bytes, || sizes.below(small))),
        ] {
            must(
                told == right,
                &format!("{how}: {told:?} instead of {right:?}"),
            )?;
        }
        must(
            bytes.len() > 300 || split(bytes, || 1) == right,
            "byte by byte it is another one",
        )
    });
}

fn login(name: &str) -> Login {
    Login {
        name: name.to_string(),
        ..Login::default()
    }
}

#[test]
fn a_broker_that_talks_nonsense_does_not_hold_the_client() {
    const PATIENCE: Duration = Duration::from_millis(60);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    // whether the broker stays on the line, and what it sends
    let make = |noise: &mut Noise| {
        let mut sent = Vec::new();
        let value = |noise: &mut Noise| Packet::Publish {
            topic: topic(noise),
            payload: noise.bytes(9),
            retained: noise.below(2) == 0,
        };
        let right = [
            Packet::ConnAck(if noise.below(8) == 0 { noise.byte() } else { 0 }),
            value(noise),
            Packet::SubAck {
                id: 1,
                // now and then for two topics, though it was one
                codes: vec![[0, 0x80][noise.below(2)]; 1 + usize::from(noise.below(12) == 0)],
            },
            value(noise),
            Packet::PingResp,
            value(noise),
        ];
        for packet in right {
            let mut bytes = packet.encode();
            if noise.below(9) == 0 {
                noise.spoil(&mut bytes);
            }
            sent.extend(bytes);
        }
        sent.insert(0, u8::from(noise.below(16) == 0));
        sent
    };
    each("brokers", 300, make, |bytes| {
        let begun = Instant::now();
        let topics = ["a".to_string()];
        let (told, refused) = std::thread::scope(|scope| {
            let client = scope.spawn(move || {
                let mut heard = Vec::new();
                let mut client = match Client::connect(address, &login("n"), &topics, PATIENCE) {
                    Ok(client) => client,
                    Err(Error::Refused(_)) => return (None, true),
                    Err(_) => return (None, false),
                };
                while let Ok(Some(message)) = client.next(PATIENCE) {
                    heard.push(message.payload);
                }
                (Some((heard, client.refused().len())), false)
            });
            let (mut broker, _) = listener.accept().unwrap();
            // the client may have left already
            let _ = broker.write_all(&bytes[1..]);
            if bytes[0] == 0 {
                let _ = broker.shutdown(std::net::Shutdown::Write);
            }
            // until the client leaves; a line that is closed on what it said would lose more
            let _ = broker.read_to_end(&mut Vec::new());
            client.join()
        })
        .map_err(|_| "it panics")?;
        must(begun.elapsed() < PATIENCE * 20, "it waits")?;
        // the same in other words: welcome, then values around one answer, then values and pings
        let (pieces, _) = story(&bytes[1..]);
        let mut packets = pieces.into_iter().filter_map(|piece| match piece {
            Piece::Packet(packet) => Some(packet),
            Piece::Skipped(_) => None,
        });
        let first = packets.next();
        if let Some(Packet::ConnAck(1..)) = first {
            return must(refused, "a refusal is no refusal");
        }
        let (mut heard, mut answered) = (Vec::new(), None);
        if first == Some(Packet::ConnAck(0)) {
            for packet in packets {
                match packet {
                    Packet::Publish { payload, .. } => heard.push(payload),
                    Packet::SubAck { id: 1, codes } if answered.is_none() && codes.len() == 1 => {
                        answered = Some(usize::from(codes[0] == 128));
                    }
                    Packet::PingResp if answered.is_some() => {}
                    _ => break,
                }
            }
        }
        let right = answered.map(|refused| (heard, refused));
        must(
            told == right && !refused,
            &format!("{told:?} instead of {right:?}"),
        )
    });
}

#[test]
fn a_client_that_talks_nonsense_does_not_harm_the_broker() {
    let broker = Broker::start(0, None).unwrap();
    let address = broker.address();
    let topics = ["good".to_string()];
    let mut good =
        Client::connect(address, &login("good"), &topics, Duration::from_secs(5)).unwrap();
    let make = |noise: &mut Noise| {
        let hello = Connect {
            level: 4,
            client: "bad".to_string(),
            user: None,
            password: None,
            keep_alive: 1,
        };
        let mut bytes = Packet::Connect(hello).encode();
        for _ in 0..noise.below(5) {
            bytes.extend(packet(noise).encode());
        }
        match noise.below(4) {
            0 => bytes = noise.bytes(300),
            1 => {}
            _ => noise.spoil(&mut bytes),
        }
        bytes
    };
    let number = std::sync::atomic::AtomicU64::new(0);
    let good = std::sync::Mutex::new(&mut good);
    let hold = std::panic::AssertUnwindSafe(|bytes: &[u8]| {
        let mut stream = TcpStream::connect(address).unwrap();
        // it may be sent away before everything is said
        let _ = stream.write_all(bytes);
        let _ = stream.shutdown(std::net::Shutdown::Write);
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut said = Vec::new();
        if let Err(e) = stream.read_to_end(&mut said) {
            let waits = matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            );
            must(!waits, "it is held")?;
        }
        // whatever it was, nobody heard it, and the good one hears the next value
        let count = number
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .to_string();
        broker.publish("good", count.as_bytes(), false);
        let heard = good.lock().unwrap().next(Duration::from_secs(5));
        let heard = heard
            .map_err(|e| e.to_string())?
            .ok_or("nothing comes any more")?;
        must(heard.payload == count.as_bytes(), "another value comes")
    });
    each("clients", 300, make, |bytes| hold(bytes));
}

#[test]
fn what_is_too_long_is_left_out_and_refused() {
    let broker = Broker::start(0, None).unwrap();
    let topics = ["a".to_string()];
    let patience = Duration::from_secs(5);
    let mut client = Client::connect(broker.address(), &login("n"), &topics, patience).unwrap();
    broker.publish("a", &vec![1; MAX_BODY - 3], false);
    broker.publish("a", &vec![2; MAX_BODY - 2], false);
    broker.publish("a", &vec![2; 5 * MAX_BODY], false);
    broker.publish("a", b"3", false);
    let heard: Vec<_> = (0..2)
        .map(|_| client.next(patience).unwrap().unwrap().payload)
        .collect();
    assert_eq!(
        (heard[0].len(), heard[1].as_slice()),
        (MAX_BODY - 3, b"3".as_slice())
    );
    for wrong in ["", "a/+", "#", &"x".repeat(MAX_TOPIC + 1)] {
        let topics = [wrong.to_string()];
        assert!(Client::connect(broker.address(), &login("m"), &topics, patience).is_err());
    }
}

#[test]
fn a_client_that_wants_to_tell_something_is_sent_away() {
    let broker = Broker::start(0, None).unwrap();
    let hello = Packet::Connect(Connect {
        level: 4,
        client: String::new(),
        user: None,
        password: None,
        keep_alive: 0,
    });
    let value = |size| Packet::Publish {
        topic: "a".to_string(),
        payload: vec![b'1'; size],
        retained: true,
    };
    for (what, told, ends) in [
        ("a ping", Packet::PingReq, false),
        ("a value", value(1), true),
        ("a long value", value(MAX_BODY), true),
        ("a second hello", hello.clone(), true),
        ("an answer", Packet::PingResp, true),
    ] {
        let mut stream = TcpStream::connect(broker.address()).unwrap();
        let limit = Duration::from_millis(if ends { 5000 } else { 300 });
        stream.set_read_timeout(Some(limit)).unwrap();
        stream.write_all(&hello.encode()).unwrap();
        stream.write_all(&told.encode()).unwrap();
        // one that is sent away reads the end, or that the line was cut
        let end = stream.read_to_end(&mut Vec::new());
        let waits = end.is_err_and(|e| {
            let waiting = [std::io::ErrorKind::WouldBlock, std::io::ErrorKind::TimedOut];
            waiting.contains(&e.kind())
        });
        assert_eq!(waits, !ends, "{what}");
    }
    let topics = ["a".to_string()];
    let patience = Duration::from_millis(100);
    let mut client = Client::connect(broker.address(), &login("n"), &topics, patience).unwrap();
    assert_eq!(
        client.next(patience).unwrap(),
        None,
        "a value of somebody else"
    );
}
