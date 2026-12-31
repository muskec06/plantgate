// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The only code of stationowl that builds a writing frame: Modbus functions 5 (one coil) and
//! 6 (one register). It talks to this computer only, and only to the built-in simulator (D-072).

#![expect(clippy::disallowed_methods, reason = "a device may not answer")]

use stationowl_core::model::Command;
use std::fmt::{self, Display, Formatter};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// How long connecting and each answer may take.
const WAIT: Duration = Duration::from_secs(3);
/// "Read device identification", its basic part from the first object on.
const WHO: [u8; 4] = [0x2B, 0x0E, 1, 0];

#[derive(Debug)]
pub enum Refused {
    /// Not an address of this computer.
    Elsewhere(SocketAddr),
    /// Something answers there, but it is not the simulator.
    NotSimulated,
    /// The device's exception code.
    Device(u8),
    /// The command does not fit into a frame.
    Impossible,
    Io(io::Error),
    /// It was sent, and no proper answer came: the device may have taken it or not.
    Unsure,
}

impl Display for Refused {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Elsewhere(address) => write!(
                f,
                "{address} is not this computer; commands go to the simulator here only"
            ),
            Refused::NotSimulated => {
                f.write_str("what answers there is not the simulator of stationowl")
            }
            Refused::Device(code) => write!(f, "the device refused it ({code})"),
            Refused::Impossible => f.write_str("this place does not exist in a device"),
            Refused::Io(e) => write!(f, "{e}"),
            Refused::Unsure => f.write_str("the device did not answer"),
        }
    }
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Refused {
        Refused::Io(e)
    }
}

/// The body that carries out a command.
fn body(command: &Command) -> Option<[u8; 5]> {
    let (function, value) = match (command.address.area.as_str(), command.value) {
        ("coil", 0) => (5, 0),
        ("coil", 1) => (5, 0xFF00),
        ("holding", value) => (6, value),
        _ => return None,
    };
    let [a, b] = u16::try_from(command.address.number).ok()?.to_be_bytes();
    let [c, d] = u16::to_be_bytes(value);
    Some([function, a, b, c, d])
}

/// Writes one command. `Ok` says that the device took it, not that the machine did it.
pub fn send(address: SocketAddr, command: &Command) -> Result<(), Refused> {
    if !address.ip().is_loopback() {
        return Err(Refused::Elsewhere(address));
    }
    let body = body(command).ok_or(Refused::Impossible)?;
    let station = u8::try_from(command.station).map_err(|_| Refused::Impossible)?;
    let mut stream = TcpStream::connect_timeout(&address, WAIT)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(WAIT))?;
    // an address of this computer may be the near end of a tunnel: asked on the same connection
    match ask(&mut stream, 1, station, &WHO) {
        Ok(answer) if is_simulator(&answer) => {}
        Ok(_) | Err(Refused::Device(_)) => return Err(Refused::NotSimulated),
        // what does not speak Modbus is not the simulator either
        Err(Refused::Io(e)) if e.kind() == ErrorKind::InvalidData => {
            return Err(Refused::NotSimulated);
        }
        Err(e) => return Err(e),
    }
    // the answer repeats the request
    match ask(&mut stream, 2, station, &body) {
        Ok(answer) if answer == body => Ok(()),
        Ok(_) | Err(Refused::Io(_)) => Err(Refused::Unsure),
        Err(e) => Err(e),
    }
}

/// Whether the vendor is `stationowl` and the product `simulator`.
fn is_simulator(answer: &[u8]) -> bool {
    // function, kind, asked for, conformity, more, next, number of objects
    let Some(([0x2B, 0x0E, 1, _, _, _, _], mut rest)) = answer.split_first_chunk::<7>() else {
        return false;
    };
    let mut objects = Vec::new();
    while let [id, length, more @ ..] = rest {
        let Some((text, left)) = more.split_at_checked(usize::from(*length)) else {
            return false;
        };
        objects.push((*id, text));
        rest = left;
    }
    objects.contains(&(0, b"stationowl")) && objects.contains(&(1, b"simulator"))
}

/// One request and the body of its answer.
fn ask(stream: &mut TcpStream, number: u8, station: u8, body: &[u8]) -> Result<Vec<u8>, Refused> {
    let length = body.len() as u8 + 1;
    let header = [0, number, 0, 0, 0, length, station];
    stream.write_all(&[&header[..], body].concat())?;
    let end = Instant::now() + WAIT;
    let mut header = [0; 7];
    fill(stream, &mut header, end)?;
    let [0, n, 0, 0, 0, length @ 3..=254, s] = header else {
        return Err(io::Error::from(ErrorKind::InvalidData).into());
    };
    if (n, s) != (number, station) {
        return Err(io::Error::from(ErrorKind::InvalidData).into());
    }
    let mut answer = vec![0; usize::from(length) - 1];
    fill(stream, &mut answer, end)?;
    match answer[..] {
        [function, code] if function == body[0] | 0x80 => Err(Refused::Device(code)),
        _ => Ok(answer),
    }
}

fn fill(stream: &mut TcpStream, buffer: &mut [u8], end: Instant) -> io::Result<()> {
    let mut have = 0;
    while have < buffer.len() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut buffer[have..]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => have += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Err(ErrorKind::TimedOut.into()),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stationowl_core::lang::{Files, compile};
    use stationowl_core::model::Plant;
    use stationowl_modbus::{Area, Image, Server, Stations};
    use stationowl_sim::{Action, Device, Orders, Simulation};
    use std::net::TcpListener;
    use std::sync::Arc;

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
    P reset coil 9
    V open holding 65535 value 40000
    V close holding 65535 value 0
";

    fn plant() -> Plant {
        let outcome = compile(&Files::single("t.plant", PLANT));
        outcome.plant.unwrap()
    }

    fn command<'a>(plant: &'a Plant, name: &str) -> &'a Command {
        let mut all = plant.commands.iter();
        all.find(|c| c.name() == name).unwrap()
    }

    #[test]
    fn the_simulated_machine_does_what_is_sent() {
        let plant = plant();
        let mut simulation = Simulation::new(&plant);
        let device = Device::all(&plant).remove(0);
        let mut stations = Stations::new();
        device.fill(&simulation, &mut stations);
        let orders = Arc::new(Orders::new(&device));
        let server = Server::start_with("127.0.0.1:0", stations, orders.clone().answers()).unwrap();
        for name in ["A/P stop", "A/P start", "A/V close", "A/V open"] {
            let command = command(&plant, name);
            send(server.address(), command).unwrap();
            for (id, order) in orders.take() {
                assert!(simulation.order(&id, order), "{name}");
            }
            simulation.step();
            let effect = plant.effect_of(command).unwrap();
            let shown = simulation.value(&effect.state.id).unwrap() as usize;
            assert!(effect.values.contains(&shown), "{name}");
        }
        // a place that the plant does not command
        let mut other = command(&plant, "A/P start").clone();
        other.address.number = 0;
        let refused = send(server.address(), &other).unwrap_err();
        assert!(matches!(refused, Refused::Device(2)), "{refused}");
        assert!(simulation.act(&other.equipment, Action::Auto));
        assert!(orders.take().is_empty());
    }

    #[test]
    fn another_computer_is_refused_before_anything_is_sent() {
        let plant = plant();
        for address in [
            "10.0.0.5:502",
            "192.0.2.1:502",
            "0.0.0.0:502",
            "[2001:db8::1]:502",
            "[::ffff:127.0.0.1]:502",
        ] {
            let begun = Instant::now();
            let refused = send(address.parse().unwrap(), &plant.commands[0]).unwrap_err();
            assert!(matches!(refused, Refused::Elsewhere(_)), "{refused}");
            assert!(begun.elapsed() < WAIT / 2);
        }
    }

    #[test]
    fn a_device_that_is_not_the_simulator_gets_no_command() {
        let plant = plant();
        // a device that only reads does not say who it is
        let mut image = Image::default();
        image.set(Area::Coil, 7, &[0]);
        let server = Server::start("127.0.0.1:0", Stations::from([(3, image)])).unwrap();
        let refused = send(server.address(), &plant.commands[0]).unwrap_err();
        assert!(matches!(refused, Refused::NotSimulated), "{refused}");

        // one that takes everything and tells another name, like a real one behind a tunnel
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let other = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 11];
            stream.read_exact(&mut request).unwrap();
            let answer = [
                0, 1, 0, 0, 0, 22, 3, 0x2B, 0x0E, 1, 1, 0, 0, 2, 0, 4, b'a', b'c', b'm', b'e', 1,
                6, b's', b'i', b'm', b'u', b'l', b'a',
            ];
            stream.write_all(&answer).unwrap();
            let mut more = Vec::new();
            stream.read_to_end(&mut more).unwrap();
            more
        });
        let refused = send(address, &plant.commands[0]).unwrap_err();
        assert!(matches!(refused, Refused::NotSimulated), "{refused}");
        assert!(other.join().unwrap().is_empty(), "nothing else was sent");
    }

    #[test]
    fn the_frames_are_those_of_the_protocol() {
        let plant = plant();
        let of = |name| body(command(&plant, name)).unwrap();
        assert_eq!(of("A/P start"), [5, 0, 7, 0xFF, 0]);
        assert_eq!(of("A/V open"), [6, 0xFF, 0xFF, 0x9C, 0x40]);
        let mut wrong = command(&plant, "A/P start").clone();
        wrong.value = 2;
        assert_eq!(body(&wrong), None);
        wrong.address.area = "input".to_string();
        assert_eq!(body(&wrong), None);
    }
}
