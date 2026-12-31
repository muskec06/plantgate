// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The simulated devices, as `sim --serve` runs them: after any noise they answer the next question,
//! and nothing but a whole and right command moves anything.

#[path = "../../stationowl-modbus/tests/noise/mod.rs"]
mod noise;

use noise::{Noise, each};
use stationowl_core::lang::{Files, compile};
use stationowl_modbus::{Area, Client, Request, Server, Stations};
use stationowl_sim::{Device, Orders, Simulation};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const PLANT: &str = "\
unit A
  tank T
  pump P from T to V
  valve V
  state RUN on P
  state OPEN on V values closed, open
  source modbus tcp \"d:502\" station 3
    RUN discrete 0
    OPEN discrete 1
  command modbus tcp \"d:502\" station 3
    P start coil 7
    P stop coil 8
    V open holding 9 value 40000
    V close holding 9 value 0
";
const WAIT: Duration = Duration::from_secs(5);
/// Everything that moves something, after the header.
const COMMANDS: [[u8; 5]; 4] = [
    [5, 0, 7, 0xFF, 0],
    [5, 0, 8, 0xFF, 0],
    [6, 0, 9, 0x9C, 0x40],
    [6, 0, 9, 0, 0],
];

fn frame(noise: &mut Noise, body: &[u8]) -> Vec<u8> {
    let number = noise.word().to_be_bytes();
    let length = body.len() as u8 + 1;
    let header = [number[0], number[1], 0, 0, 0, length, 3];
    [&header[..], body].concat()
}

/// The bodies of the whole frames for station 3, and what comes after the last whole one.
fn bodies(mut bytes: &[u8]) -> (Vec<&[u8]>, &[u8]) {
    let mut out = Vec::new();
    while let &[_, _, 0, 0, 0, length @ 2..=254, station, ref more @ ..] = bytes {
        let Some((body, after)) = more.split_at_checked(usize::from(length) - 1) else {
            break;
        };
        if station == 3 {
            out.push(body);
        }
        bytes = after;
    }
    (out, bytes)
}

#[test]
fn a_simulated_device_goes_on_after_any_noise() {
    let plant = compile(&Files::single("t.plant", PLANT)).plant.unwrap();
    let device = Device::all(&plant).remove(0);
    // some frames with a good header around anything, and at the end one that may be cut or worse
    let make = |noise: &mut Noise| {
        let mut sent = Vec::new();
        for _ in 0..noise.below(12) {
            let mut body = match noise.below(5) {
                0 | 1 => COMMANDS[noise.below(4)].to_vec(),
                2 => vec![0x2B, 0x0E, 1, 0],
                3 => vec![noise.byte(), 0, noise.byte(), 0, noise.byte()],
                _ => vec![2, 0, 0, 0, 2],
            };
            if noise.below(2) == 0 {
                noise.spoil(&mut body);
            }
            if !body.is_empty() {
                sent.extend(frame(noise, &body));
            }
        }
        match noise.below(4) {
            0 => {}
            1 => sent.extend(noise.bytes(300)),
            _ => {
                let mut last = frame(noise, &COMMANDS[0]);
                noise.spoil(&mut last);
                sent.extend(last);
            }
        }
        sent
    };
    let mut stations = Stations::new();
    device.fill(&Simulation::new(&plant), &mut stations);
    let orders = Arc::new(Orders::new(&device));
    let server = Server::start_with("127.0.0.1:0", stations, orders.clone().answers()).unwrap();
    let orders = std::panic::AssertUnwindSafe(&orders);
    let address = server.address();
    each("simulated devices", 120, make, |sent| {
        let mut line = TcpStream::connect(address).map_err(|e| format!("no connection: {e}"))?;
        line.set_read_timeout(Some(WAIT)).unwrap();
        // it may hang up in the middle of a long nonsense
        let _ = line.write_all(sent);
        let _ = line.shutdown(Shutdown::Write);
        let (asked, rest) = bodies(sent);
        let mut answers = Vec::new();
        match line.read_to_end(&mut answers) {
            Ok(_) => {
                let (answers, _) = bodies(&answers);
                if answers.len() != asked.len() {
                    let (a, b) = (answers.len(), asked.len());
                    return Err(format!("{a} answers to {b} questions"));
                }
                for (question, answer) in asked.iter().zip(answers) {
                    if answer[0] & 0x7F != question[0] & 0x7F {
                        return Err(format!("{answer:02x?} answers {question:02x?}"));
                    }
                }
            }
            // it hangs up at a header that is none, and what came behind it is lost
            Err(e) if e.kind() == ErrorKind::ConnectionReset && rest.len() >= 7 => {}
            Err(e) => return Err(format!("it does not end well: {e}")),
        }
        let right = asked.iter().filter(|b| COMMANDS.iter().any(|c| c == *b));
        let moved = orders.take().len();
        if moved != right.count() {
            return Err(format!("{moved} commands were taken"));
        }
        let mut next = Client::connect(address, WAIT).map_err(|e| e.to_string())?;
        let request = Request {
            area: Area::Discrete,
            start: 0,
            count: 2,
        };
        let after = next.read(3, request).map_err(|e| format!("after it: {e}"));
        after.map(|_| ())
    });
}
