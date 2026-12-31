// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Client and server over a local socket, and peers that misbehave.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_modbus::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(5);

fn server() -> Server {
    let mut image = Image::default();
    image.set(Area::Input, 100, &[11, 22, 33]);
    image.set(Area::Holding, 0, &[7; 125]);
    let bits: Vec<u16> = (0..2000).map(|i| u16::from(i % 3 == 0)).collect();
    image.set(Area::Discrete, 0, &bits);
    Server::start("127.0.0.1:0", Stations::from([(1, image)])).unwrap()
}

fn read(
    client: &mut Client,
    station: u8,
    area: Area,
    start: u16,
    count: u16,
) -> Result<Vec<u16>, Error> {
    let answer = client.read(station, Request { area, start, count });
    answer.map(|Response(values)| values)
}

#[test]
fn a_client_reads_every_kind_of_block() {
    let server = server();
    let mut client = Client::connect(server.address(), WAIT).unwrap();
    assert_eq!(
        read(&mut client, 1, Area::Input, 100, 3).unwrap(),
        [11, 22, 33]
    );
    assert_eq!(
        read(&mut client, 1, Area::Holding, 0, 125).unwrap(),
        [7; 125]
    );
    let bits = read(&mut client, 1, Area::Discrete, 1, 1999).unwrap();
    assert!(
        bits.iter()
            .zip(1..)
            .all(|(bit, i)| *bit == u16::from(i % 3 == 0))
    );

    let refused = |answer| match answer {
        Err(Error::Refused(exception)) => exception,
        other => panic!("{other:?}"),
    };
    let missing = refused(read(&mut client, 1, Area::Input, 100, 4));
    assert_eq!(missing, Exception::IllegalAddress);
    assert_eq!(
        refused(read(&mut client, 2, Area::Input, 100, 1)),
        Exception::NoStation
    );
    let too_many = refused(read(&mut client, 1, Area::Holding, 0, 126));
    assert_eq!(too_many, Exception::IllegalValue);

    // a refusal leaves the connection usable, and changes are seen
    server.update(|s| s.get_mut(&1).unwrap().set(Area::Input, 100, &[44]));
    assert_eq!(read(&mut client, 1, Area::Input, 100, 1).unwrap(), [44]);
}

#[test]
fn writing_is_refused() {
    let server = server();
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    // function 6: write 9 to holding register 0
    stream
        .write_all(&[0, 1, 0, 0, 0, 6, 1, 6, 0, 0, 0, 9])
        .unwrap();
    let mut answer = [0; 9];
    stream.read_exact(&mut answer).unwrap();
    assert_eq!(answer, [0, 1, 0, 0, 0, 3, 1, 0x86, 1]);
    let mut client = Client::connect(server.address(), WAIT).unwrap();
    assert_eq!(read(&mut client, 1, Area::Holding, 0, 1).unwrap(), [7]);
}

#[test]
fn somebody_else_may_answer_what_the_server_does_not_know() {
    let other = Box::new(|station: u8, body: &[u8]| match body {
        [6, ..] => Ok(vec![6, station]),
        [7, ..] => Ok(Vec::new()),
        _ => Err(Exception::Other(6)),
    });
    let server = Server::start_with("127.0.0.1:0", Stations::new(), other).unwrap();
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let mut ask = |function: u8| {
        stream
            .write_all(&[0, 1, 0, 0, 0, 6, 9, function, 0, 0, 0, 1])
            .unwrap();
        let mut answer = [0; 9];
        stream.read_exact(&mut answer).unwrap();
        [answer[7], answer[8]]
    };
    assert_eq!(ask(6), [6, 9]);
    // an answer without a body is none
    assert_eq!(ask(7), [0x87, 1]);
    assert_eq!(ask(5), [0x85, 6]);
    // reading stays with the server: there is no such station
    assert_eq!(ask(3), [0x83, 11]);
}

/// Sends bytes and returns how long the server kept the connection open.
fn time_until_closed(server: &Server, bytes: &[u8]) -> Duration {
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.write_all(bytes).unwrap();
    let begun = Instant::now();
    // 0 bytes: closed; an error: reset. Anything else would be an answer
    assert!(matches!(stream.read(&mut [0; 16]), Ok(0) | Err(_)));
    begun.elapsed()
}

#[test]
fn broken_and_cut_frames_end_only_their_connection() {
    let server = server();
    let http = b"GET / HTTP/1.1\r\n\r\n";
    assert!(time_until_closed(&server, http) < Duration::from_secs(1));
    let long = [0, 1, 0, 0, 0xFF, 0xFF, 1, 3];
    assert!(time_until_closed(&server, &long) < Duration::from_secs(1));
    // a header that promises more than comes: closed after the frame time
    let cut = [0, 1, 0, 0, 0, 6, 1, 3, 0];
    let kept = time_until_closed(&server, &cut);
    assert!((1..4).contains(&kept.as_secs()), "{kept:?}");
    let mut client = Client::connect(server.address(), WAIT).unwrap();
    assert_eq!(read(&mut client, 1, Area::Input, 100, 1).unwrap(), [11]);
}

#[test]
fn a_frame_in_small_pieces_is_answered() {
    let server = server();
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream.set_nodelay(true).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    for byte in [0, 9, 0, 0, 0, 6, 1, 4, 0, 100, 0, 1] {
        stream.write_all(&[byte]).unwrap();
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut answer = [0; 11];
    stream.read_exact(&mut answer).unwrap();
    assert_eq!(answer, [0, 9, 0, 0, 0, 5, 1, 4, 2, 0, 11]);
}

#[test]
fn random_bytes_do_not_stop_the_server() {
    let server = server();
    // a fixed sequence, so a failure can be repeated
    let mut seed: u32 = 1;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 24) as u8
    };
    for _ in 0..200 {
        let mut stream = TcpStream::connect(server.address()).unwrap();
        let body: Vec<u8> = (0..next() % 40).map(|_| next()).collect();
        let mut bytes = vec![0, 1, 0, 0, 0, body.len() as u8 + 1, 1];
        bytes.extend(body);
        let _ = stream.write_all(&bytes);
    }
    std::thread::sleep(Duration::from_millis(300));
    let mut client = Client::connect(server.address(), WAIT).unwrap();
    assert_eq!(read(&mut client, 1, Area::Input, 100, 1).unwrap(), [11]);
}

#[test]
fn connections_are_limited() {
    let server = server();
    let connect = || Client::connect(server.address(), WAIT).unwrap();
    let mut clients: Vec<Client> = (0..MAX_CONNECTIONS).map(|_| connect()).collect();
    for client in &mut clients {
        assert_eq!(read(client, 1, Area::Input, 100, 1).unwrap(), [11]);
    }
    assert!(matches!(
        read(&mut connect(), 1, Area::Input, 100, 1),
        Err(Error::Io(_))
    ));
    drop(clients);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(read(&mut connect(), 1, Area::Input, 100, 1).unwrap(), [11]);
}

#[test]
fn a_silent_or_strange_server_does_not_hold_the_client() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let short = Duration::from_millis(200);
    let mut client = Client::connect(address, short).unwrap();
    let begun = Instant::now();
    assert!(matches!(
        read(&mut client, 1, Area::Input, 0, 1),
        Err(Error::Io(_))
    ));
    assert!(begun.elapsed() < WAIT);

    let mut client = Client::connect(address, WAIT).unwrap();
    let peer = std::thread::spawn(move || {
        let _first = listener.accept().unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        stream.read_exact(&mut [0; 12]).unwrap();
        // first a late answer to another request, then one of the wrong length
        stream
            .write_all(&[9, 9, 0, 0, 0, 5, 1, 4, 2, 0, 1])
            .unwrap();
        stream
            .write_all(&[0, 1, 0, 0, 0, 7, 1, 4, 4, 0, 1, 0, 2])
            .unwrap();
        stream
    });
    assert!(matches!(
        read(&mut client, 1, Area::Input, 0, 1),
        Err(Error::Protocol)
    ));
    peer.join().unwrap();
}

#[test]
fn a_dropped_server_frees_its_port() {
    let server = server();
    let address = server.address();
    let _idle = TcpStream::connect(address).unwrap();
    let begun = Instant::now();
    drop(server);
    assert!(begun.elapsed() < Duration::from_secs(1));
    let refused = Client::connect(address, Duration::from_millis(500));
    assert!(refused.is_err());
}
