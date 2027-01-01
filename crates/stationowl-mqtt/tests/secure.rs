// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The client over TLS, and whom it does not trust. The certificates are made while this runs.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

mod tls;

use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair, date_time_ymd};
use rustls::version;
use stationowl_mqtt::{Broker, Client, Distrust, Error, Login, Trust};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};
use tls::{File, Shown, authority, front, ours, shown};

const PATIENCE: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(400);
const NAME: &str = "broker.example";

fn trust(name: &str) -> Trust {
    Trust::file(&File::new(name, &ours().pem()).0).unwrap()
}

fn login() -> Login {
    Login {
        name: "n".to_string(),
        user: Some("reader".to_string()),
        password: Some("secret word".to_string()),
    }
}

fn broker() -> Broker {
    Broker::start(0, Some(("reader".to_string(), "secret word".to_string()))).unwrap()
}

fn come(
    address: SocketAddr,
    trust: &Trust,
    name: &str,
    patience: Duration,
) -> Result<Client, Error> {
    let topics = ["a".to_string(), "kept".to_string()];
    Client::connect_secure(address, (trust, name), &login(), &topics, patience)
}

/// Why the client does not talk to who listens there.
fn why(address: SocketAddr, trust: &Trust, name: &str) -> Distrust {
    match come(address, trust, name, SHORT) {
        Err(Error::Distrust(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn values_come_through_both_versions() {
    let trust = trust("both");
    for versions in [[&version::TLS13], [&version::TLS12]] {
        let broker = broker();
        broker.publish("kept", b"last", true);
        let front = front(
            broker.address(),
            shown(&[NAME, "127.0.0.1"], ours(), |_| {}),
            &versions,
            None,
        );
        // the name may be an address
        for name in [NAME, "127.0.0.1"] {
            let mut client = come(front.address, &trust, name, PATIENCE).unwrap();
            assert_eq!(format!("{client:?}"), "Client(TLS)");
            let kept = client.next(PATIENCE).unwrap().unwrap();
            assert!(kept.retained && kept.payload == b"last");
            // more than one record of TLS and more than one buffer, and then nothing
            let long = vec![b'x'; 60_000];
            // the second makes a full record and a small one, which come together
            for length in [60_000, 16_434].repeat(10) {
                broker.publish("a", &long[..length], false);
                let begun = Instant::now();
                let message = client.next(PATIENCE).unwrap().unwrap();
                assert_eq!(message.payload.len(), length);
                // the last part does not wait for something else to come
                assert!(begun.elapsed() < PATIENCE / 5, "{:?}", begun.elapsed());
            }
            broker.publish("a", &long, false);
            for _ in 0..200 {
                broker.publish("a", b"1", false);
            }
            assert_eq!(client.next(PATIENCE).unwrap().unwrap().payload, long);
            for _ in 0..200 {
                assert_eq!(client.next(PATIENCE).unwrap().unwrap().payload, b"1");
            }
            let begun = Instant::now();
            assert!(client.next(Duration::from_millis(50)).unwrap().is_none());
            assert!(begun.elapsed() >= Duration::from_millis(50));
            let ended = front.ended.load(Ordering::Relaxed);
            drop(client);
            let begun = Instant::now();
            while front.ended.load(Ordering::Relaxed) == ended {
                assert!(begun.elapsed() < PATIENCE, "the client only hung up");
                sleep(Duration::from_millis(2));
            }
        }
        let mut client = come(front.address, &trust, NAME, PATIENCE).unwrap();
        client.next(PATIENCE).unwrap().unwrap();
        drop(broker);
        assert!(matches!(client.next(PATIENCE), Err(Error::Io(_))));
    }
}

#[test]
fn a_broker_that_cannot_be_trusted_hears_nothing() {
    let trust = trust("distrust");
    let broker = broker();
    let (stranger, namesake) = (authority("stranger"), authority("ours"));
    let nothing = |_: &mut CertificateParams| {};
    let cases: [(Shown, &str, &str); 8] = [
        (
            shown(&["other.example", "10.0.0.7"], ours(), nothing),
            NAME,
            "the certificate of the broker is not for broker.example, but for other.example, 10.0.0.7",
        ),
        (
            shown(&[NAME], ours(), nothing),
            "127.0.0.1",
            "the certificate of the broker is not for 127.0.0.1, but for broker.example",
        ),
        (
            shown(&[], ours(), nothing),
            NAME,
            "the certificate of the broker is not for broker.example, it names nobody",
        ),
        (
            shown(&[NAME], ours(), |p| p.not_after = date_time_ymd(2020, 1, 1)),
            NAME,
            "the certificate of the broker expired ",
        ),
        (
            shown(&[NAME], ours(), |p| {
                p.not_before = date_time_ymd(3000, 1, 1)
            }),
            NAME,
            "the certificate of the broker is not valid yet",
        ),
        (
            shown(&[NAME], &namesake, nothing),
            NAME,
            "the certificate of the broker is signed by nobody who is trusted here",
        ),
        (
            shown(&[NAME], &stranger, nothing),
            NAME,
            "the certificate of the broker is signed by nobody who is trusted here",
        ),
        (
            shown(&[NAME], ours(), |p| {
                p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            }),
            NAME,
            "the broker shows the certificate of an authority as its own",
        ),
    ];
    for (shown, name, expected) in cases {
        for versions in [[&version::TLS13], [&version::TLS12]] {
            let shown = (shown.0.clone(), clone(&shown.1));
            let front = front(broker.address(), shown, &versions, None);
            let why = why(front.address, &trust, name);
            if let Distrust::Expired(days) = why {
                // since 2020
                assert!((2500..50_000).contains(&days), "{days}");
            }
            let why = why.to_string();
            assert!(why.starts_with(expected), "{why}");
            sleep(Duration::from_millis(20));
            assert_eq!(front.came.load(Ordering::Relaxed), 0, "{why}");
        }
    }
    let days = Distrust::Expired(0).to_string();
    assert!(days.ends_with("expired less than a day ago"));
}

fn clone(key: &KeyPair) -> KeyPair {
    KeyPair::try_from(key.serialize_der()).unwrap()
}

#[test]
fn a_broker_that_wants_our_certificate_is_told_apart() {
    let trust = trust("ours");
    let broker = broker();
    let shown = shown(&[NAME], ours(), |_| {});
    let front = front(broker.address(), shown, &[&version::TLS13], Some(ours()));
    assert_eq!(why(front.address, &trust, NAME), Distrust::WantsOurs);
}

/// Answers every connection with these bytes, `pause` between two, and then waits or hangs up.
fn peer(bytes: Vec<u8>, pause: Duration, waits: bool) -> SocketAddr {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut hello = [0; 4096];
            let _ = stream.read(&mut hello);
            for byte in &bytes {
                if stream.write_all(&[*byte]).is_err() {
                    break;
                }
                sleep(pause);
            }
            while waits && stream.read(&mut hello).is_ok_and(|n| n > 0) {}
        }
    });
    address
}

#[test]
fn who_speaks_no_tls_is_told_apart() {
    let trust = trust("plain");
    let now = Duration::ZERO;
    assert_eq!(why(broker().address(), &trust, NAME), Distrust::NoTls);
    let speakers = [
        peer(vec![], now, true),
        peer(vec![], now, false),
        peer(b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec(), now, true),
        peer(b"\x20\x02\x00\x05".to_vec(), now, false),
    ];
    for address in speakers {
        assert_eq!(why(address, &trust, NAME), Distrust::NoTls);
    }
    // the alert "protocol version"
    let old = peer(b"\x15\x03\x01\x00\x02\x02\x46".to_vec(), now, true);
    assert_eq!(why(old, &trust, NAME), Distrust::Old);
    // nobody listens: that is no question of trust
    let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    assert!(matches!(
        come(address, &trust, NAME, SHORT),
        Err(Error::Io(_))
    ));
    // no name at all
    let wrong = why(peer(vec![], now, true), &trust, "not a name");
    assert!(wrong.to_string().contains("for the name 'not a name'"));
}

#[test]
fn a_greeting_in_drops_ends_in_time() {
    let trust = trust("drops");
    let mut bytes = b"\x16\x03\x03\x40\x00".to_vec();
    bytes.resize(2000, 2);
    let address = peer(bytes, Duration::from_millis(20), true);
    let begun = Instant::now();
    assert_eq!(why(address, &trust, NAME), Distrust::NoTls);
    let took = begun.elapsed();
    assert!(took >= SHORT && took < SHORT * 3, "{took:?}");
}

#[test]
fn a_file_without_authorities_is_refused() {
    let none = File::new("none", "nothing\n");
    let said = Trust::file(&none.0).unwrap_err();
    assert!(said.contains("no certificate in it"), "{said}");
    let broken = File::new(
        "broken",
        "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n",
    );
    assert!(Trust::file(&broken.0).is_err());
    let missing = Trust::file(std::path::Path::new("/nowhere/ca.pem")).unwrap_err();
    assert!(missing.starts_with("/nowhere/ca.pem: "), "{missing}");
    // a system that has its file is read; what it trusts does not know our authority
    if let Ok(system) = Trust::system() {
        let broker = broker();
        let shown = shown(&[NAME], ours(), |_| {});
        let front = front(broker.address(), shown, &[&version::TLS13], None);
        assert_eq!(why(front.address, &system, NAME), Distrust::Authority);
    }
}
