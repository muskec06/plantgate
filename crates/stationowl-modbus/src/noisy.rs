// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Tests: whatever comes over the line is a value or a refusal, never a panic and never a wait
//! without end. What is right is said here in other words than in `frame.rs`.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use crate::frame::{HEADER, Header, decode_answer, encode_answer, frame};
use crate::noise::{Noise, each};
use crate::{Area, Client, Error, Exception, Request, Response};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

const AREAS: [Area; 4] = [Area::Coil, Area::Discrete, Area::Holding, Area::Input];

fn request(noise: &mut Noise) -> Request {
    let area = AREAS[noise.below(4)];
    let most = usize::from(area.max_count());
    let end = if noise.below(2) == 0 { 20 } else { most };
    let count = 1 + noise.below(end) as u16;
    let start = noise.word().min(u16::MAX - (count - 1));
    Request { area, start, count }
}

fn values(noise: &mut Noise, request: Request) -> Vec<u16> {
    let one = |_| match request.area.is_bits() {
        true => noise.next() as u16 & 1,
        false => noise.word(),
    };
    (0..request.count).map(one).collect()
}

/// A right answer to `request`, now and then a refusal.
fn answer(noise: &mut Noise, request: Request) -> Vec<u8> {
    let right = match noise.below(5) {
        0 => Err(Exception::Other(noise.byte())),
        _ => Ok((request.area, Response(values(noise, request)))),
    };
    encode_answer(request.encode()[0], &right)
}

fn must(right: bool, fault: &str) -> Result<(), String> {
    right.then_some(()).ok_or(fault.to_string())
}

#[test]
fn a_header_is_what_it_says_or_nothing() {
    let make = |noise: &mut Noise| {
        let mut bytes = frame(noise.word(), noise.byte(), &vec![0; 1 + noise.below(253)]);
        bytes.truncate(HEADER);
        if noise.below(3) == 0 {
            bytes = (0..HEADER).map(|_| noise.byte()).collect();
        } else if noise.below(2) == 0 {
            let at = noise.below(HEADER);
            bytes[at] = noise.byte();
        }
        if noise.below(3) == 0 {
            bytes[4..6].copy_from_slice(&(noise.below(260) as u16).to_be_bytes());
        }
        bytes
    };
    each("headers", 50_000, make, |bytes| {
        let whole: [u8; HEADER] = bytes.try_into().unwrap();
        let possible = whole[2..5] == [0, 0, 0] && (2..=254).contains(&whole[5]);
        let told = Header::decode(whole);
        must(told.is_some() == possible, "it must be one or the other")?;
        let again = told.map(|h| frame(h.transaction, h.station, &vec![0; h.body]));
        must(
            again.is_none_or(|a| a[..HEADER] == whole),
            "it reads another header",
        )
    });
}

#[test]
fn a_request_is_what_it_says_or_a_reason() {
    let make = |noise: &mut Noise| {
        let mut body = request(noise).encode();
        match noise.below(4) {
            0 => {}
            1 => body = noise.bytes(12),
            2 => body[3..].copy_from_slice(&noise.word().to_be_bytes()),
            _ => noise.spoil(&mut body),
        }
        body
    };
    each("requests", 50_000, make, |body| {
        let most = match body.first() {
            Some(1 | 2) => 2000,
            Some(3 | 4) => 125,
            _ => 0,
        };
        let number = |i: usize| u32::from(body[i]) * 256 + u32::from(body[i + 1]);
        let right = if most == 0 {
            Err(Exception::IllegalFunction)
        } else if body.len() != 5 || !(1..=most).contains(&number(3)) {
            Err(Exception::IllegalValue)
        } else if number(1) + number(3) > 65_536 {
            Err(Exception::IllegalAddress)
        } else {
            Ok(body.to_vec())
        };
        let told = Request::decode(body).map(Request::encode);
        must(
            told == right,
            &format!("{told:02x?} instead of {right:02x?}"),
        )
    });
}

/// What `body` says as an answer to `request`: this decoder is slow and has no other use.
fn meaning(request: Request, body: &[u8]) -> Option<Result<Vec<u16>, u8>> {
    let function = request.encode()[0];
    let count = usize::from(request.count);
    match body {
        [code, reason] if *code == function + 128 => Some(Err(*reason)),
        [code, length, data @ ..] if *code == function && usize::from(*length) == data.len() => {
            if request.area.is_bits() {
                let bits = data.iter().flat_map(|b| (0..8).map(move |i| b >> i & 1));
                let bits: Vec<u16> = bits.map(u16::from).collect();
                (bits.len() >= count && bits.len() < count + 8).then(|| Ok(bits[..count].to_vec()))
            } else {
                let words = data
                    .chunks(2)
                    .map(|w| u16::from(w[0]) * 256 + w.get(1).map_or(0, |b| u16::from(*b)));
                (data.len() == 2 * count).then(|| Ok(words.collect()))
            }
        }
        _ => None,
    }
}

fn plain(told: Option<Result<Response, Exception>>) -> Option<Result<Vec<u16>, u8>> {
    told.map(|t| t.map(|Response(values)| values).map_err(Exception::code))
}

#[test]
fn an_answer_is_what_it_says_or_nothing() {
    // the request stands in front of its answer
    let make = |noise: &mut Noise| {
        let request = request(noise);
        let mut body = answer(noise, request);
        match noise.below(4) {
            0 => {}
            1 => body = noise.bytes(12),
            _ => noise.spoil(&mut body),
        }
        [request.encode(), body].concat()
    };
    each("answers", 50_000, make, |bytes| {
        let (asked, body) = bytes.split_at(5);
        let request = Request::decode(asked).unwrap();
        let (told, right) = (plain(decode_answer(request, body)), meaning(request, body));
        must(told == right, &format!("{told:?} instead of {right:?}"))
    });
}

#[test]
fn a_device_that_talks_nonsense_does_not_hold_the_client() {
    const PATIENCE: Duration = Duration::from_millis(60);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    // the request, whether the device stays on the line, and what it sends
    let make = |noise: &mut Noise| {
        let request = request(noise);
        let mut sent = frame(1, 9, &answer(noise, request));
        match noise.below(6) {
            0 => {}
            1 => sent = noise.bytes(300),
            // an answer to an earlier question, then the right one
            2 => sent = [frame(0, 9, &noise.bytes(250)), sent].concat(),
            _ => noise.spoil(&mut sent),
        }
        let stays = u8::from(noise.below(16) == 0);
        [request.encode(), vec![stays], sent].concat()
    };
    each("devices", 300, make, |bytes| {
        let (request, sent) = (Request::decode(&bytes[..5]).unwrap(), &bytes[6..]);
        let begun = Instant::now();
        let mut client = Client::connect(address, PATIENCE).unwrap();
        let (mut device, _) = listener.accept().unwrap();
        let told = std::thread::scope(|scope| {
            let told = scope.spawn(|| client.read(9, request));
            device.read_exact(&mut [0; HEADER + 5]).unwrap();
            device.write_all(sent).unwrap();
            let held = (bytes[5] == 1).then_some(device);
            let told = told.join();
            drop(held);
            told
        });
        must(begun.elapsed() < PATIENCE * 20, "it waits")?;
        let told = match told.map_err(|_| "it panics")? {
            Err(Error::Io(_) | Error::Protocol | Error::Station(_)) => None,
            Err(Error::Refused(reason)) => Some(Err(reason.code())),
            Ok(Response(values)) => Some(Ok(values)),
        };
        // the first whole frame that answers this question
        let mut rest = sent;
        let right = loop {
            let &[t, n, 0, 0, 0, length @ 2..=254, station, ref more @ ..] = rest else {
                break None;
            };
            let Some((body, after)) = more.split_at_checked(usize::from(length) - 1) else {
                break None;
            };
            if [t, n] == [0, 1] {
                break (station == 9).then(|| meaning(request, body)).flatten();
            }
            rest = after;
        };
        must(told == right, &format!("{told:?} instead of {right:?}"))
    });
}
