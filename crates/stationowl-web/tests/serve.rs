// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every address through a socket, and what a careless or hostile client can do.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_modbus::{Area, Image, Server as Devices, Stations};
use stationowl_runtime::{Addresses, Options, Runtime};
use stationowl_users::Role;
use stationowl_web::http::{ARRIVE, MAX_CONNECTIONS, Server};
use stationowl_web::{Model, Prepared};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const TEXT: &str = "
unit A
  tank T photo \"t.png\"
  tank U photo \"u.png\"
  tank V
  measure level LT on T range 0..100 %
  state RUN on T values stopped tr \"duruyor\", running tr \"çalışıyor\"
  alarm LT < 20 % priority high \"Level low\" tr \"Seviye düşük\"
  source modbus tcp \"d:502\"
    LT input 0 u16
    RUN input 1 u16
";

fn plant() -> Plant {
    let outcome = compile(&Files::single("t.plant", TEXT));
    assert!(outcome.plant.is_some(), "{:?}", outcome.diagnostics);
    outcome.plant.unwrap()
}

#[test]
fn every_address_asks_who_and_every_role_ends_somewhere() {
    let bench = Bench::new();
    std::fs::create_dir_all(bench.folder.join("photos")).unwrap();
    std::fs::write(bench.folder.join("photos/t.png"), b"RIFF0000WEBP").unwrap();
    let address = bench.address();
    let ask = |method: &str, target: &str, token: &str, body: &str| {
        let head = format!("Host: {address}\r\nOrigin: http://{address}\r\nCookie: a=b; {token}");
        let kind = "Content-Type: application/json";
        let length = body.len();
        send_all(
            address,
            &format!(
                "{method} {target} HTTP/1.1\r\n{head}\r\n{kind}\r\nContent-Length: {length}\r\n\r\n{body}"
            ),
        )
    };
    let status = |answer: &str| answer[9..12].parse::<u16>().unwrap();
    assert!(bench.get("/api/session").1.contains(r#""required":false"#));
    let secret = |name: &str| format!("the word of {name}");
    let sign_in = |name: &str, password: &str| {
        let body = format!(r#"{{"name":"{name}","password":"{password}"}}"#);
        ask("POST", "/api/session", "", &body)
    };
    assert_eq!(status(&sign_in("ada", "x")), 409);
    for (name, role) in [
        ("vera", Role::View),
        ("olaf", Role::Operate),
        ("ada", Role::Admin),
    ] {
        stationowl_users::add(&bench.folder, name, role, &secret(name)).unwrap();
    }
    // from now on, in the running server
    let guarded = [
        "/api/plant",
        "/api/model",
        "/api/revisions",
        "/api/values",
        "/api/photo?of=A/T",
        "/api/alarms",
        "/api/history?tag=A/LT",
        "/api/journal",
        "/api/status",
        "/api/events",
        "/screens/A.svg",
    ];
    for target in guarded {
        assert_eq!(status(&ask("GET", target, "", "")), 401, "{target}");
        assert_eq!(
            status(&ask(
                "GET",
                target,
                &format!("stationowl-{}=00", address.port()),
                ""
            )),
            401
        );
    }
    assert_eq!(status(&ask("GET", "/api/energy", "", "")), 401);
    assert_eq!(status(&ask("GET", "/api/reports", "", "")), 401);
    for target in [
        "/api/past?at=0",
        "/api/replay?from=0",
        "/screens/A.svg?at=0",
    ] {
        assert_eq!(status(&ask("GET", target, "", "")), 401, "{target}");
    }
    for target in ["/", "/app/main.js", "/api", "/api/session"] {
        assert_eq!(status(&ask("GET", target, "", "")), 200, "{target}");
    }
    let act = r#"{"alarm":"A/LT/low","by":"somebody else"}"#;
    assert_eq!(
        status(&ask("POST", "/api/alarms/acknowledge", "", act)),
        401
    );
    let token = |name: &str| {
        let answer = sign_in(name, &secret(name));
        assert_eq!(status(&answer), 200, "{answer}");
        let cookie = answer
            .lines()
            .find_map(|l| l.strip_prefix("Set-Cookie: "))
            .unwrap();
        assert!(cookie.contains("; HttpOnly; SameSite=Strict"), "{cookie}");
        cookie.split(';').next().unwrap().to_string()
    };
    let (vera, olaf, ada) = (token("vera"), token("olaf"), token("ada"));
    bench.level(5);
    let begun = Instant::now();
    while !ask("GET", "/api/alarms", &vera, "").contains("A/LT/low") {
        assert!(begun.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    for target in guarded.iter().filter(|t| **t != "/api/events") {
        assert_eq!(status(&ask("GET", target, &vera, "")), 200, "{target}");
    }
    for what in ["acknowledge", "shelve", "unshelve"] {
        assert_eq!(
            status(&ask("POST", &format!("/api/alarms/{what}"), &vera, act)),
            403
        );
    }
    // the one who is signed in acts, not the one in the text
    let done = ask("POST", "/api/alarms/acknowledge", &olaf, act);
    assert!(
        status(&done) == 200 && done.contains(r#""by":"olaf""#),
        "{done}"
    );
    let shelve = r#"{"alarm":"A/LT/low","minutes":5}"#;
    assert_eq!(
        status(&ask("POST", "/api/alarms/shelve", &ada, shelve)),
        200
    );
    // a page from elsewhere cannot sign anybody in or out
    let foreign = format!(
        "POST /api/session/end HTTP/1.1\r\nHost: {address}\r\nOrigin: http://evil\r\nCookie: {ada}\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}"
    );
    assert_eq!(send(address, &foreign).0, 403);
    assert!(ask("GET", "/api/session", &ada, "").contains(r#""name":"ada","role":"admin""#));
    // an open stream ends with its session
    let stream = std::thread::spawn({
        let olaf = olaf.clone();
        move || {
            let head = format!("Host: {address}\r\nCookie: {olaf}");
            send_all(
                address,
                &format!("GET /api/events HTTP/1.1\r\n{head}\r\n\r\n"),
            )
        }
    });
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status(&ask("POST", "/api/session/end", &olaf, "{}")), 200);
    assert!(stream.join().unwrap().contains("event: alarms"));
    assert_eq!(status(&ask("GET", "/api/plant", &olaf, "")), 401);
    // wrong ones: told alike, slower and slower, written down without what was typed
    let wrong = [sign_in("ada", "my secret"), sign_in("my secret", "x")];
    let text = |answer: &str| answer.split_once("\r\n\r\n").unwrap().1.to_string();
    assert!(wrong.iter().all(|a| status(a) == 401) && text(&wrong[0]) == text(&wrong[1]));
    let more: Vec<u16> = (0..3).map(|_| status(&sign_in("ada", "again"))).collect();
    assert_eq!(more, [401, 401, 429]);
    let journal = ask("GET", "/api/journal", &vera, "");
    assert!(
        journal.contains(r#""subject":"olaf","change":"signed_out""#),
        "{journal}"
    );
    assert!(
        journal.contains(r#""subject":"ada","change":"refused""#),
        "{journal}"
    );
    assert!(
        journal.contains(r#""subject":"?","change":"refused""#),
        "{journal}"
    );
    assert!(!journal.contains("my secret") && !journal.contains("again"));
}

struct Bench {
    server: Server,
    devices: Devices,
    folder: PathBuf,
}

impl Bench {
    fn new() -> Bench {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("stationowl-w{}-{n}", std::process::id()));
        let mut image = Image::default();
        image.set(Area::Input, 0, &[50, 1]);
        let devices = Devices::start("127.0.0.1:0", Stations::from([(1, image)])).unwrap();
        let options = Options {
            addresses: Addresses::from([("d:502".to_string(), devices.address().to_string())]),
            period: Duration::from_millis(100),
            data: Some(folder.clone()),
            ..Options::default()
        };
        let runtime = Runtime::start(plant(), &options).unwrap();
        let second = Runtime::start(plant(), &options);
        assert!(
            second.is_err(),
            "two processes must not write to one folder"
        );
        let server = {
            let model = Model {
                text: TEXT.to_string(),
                revision: 0,
                simulated: false,
                folder: Some(folder.clone()),
            };
            let prepare = move |_: &Plant| {
                Ok(Prepared {
                    addresses: options.addresses.clone(),
                    done: Box::new(|| ()),
                })
            };
            stationowl_web::serve(runtime, model, Box::new(prepare), 0).unwrap()
        };
        let bench = Bench {
            server,
            devices,
            folder,
        };
        bench.until("/api/values", "\"text\":\"50.0\"");
        bench
    }

    fn level(&self, value: u16) {
        self.devices
            .update(|s| s.get_mut(&1).unwrap().set(Area::Input, 0, &[value]));
    }

    fn address(&self) -> SocketAddr {
        self.server.address()
    }

    fn get(&self, target: &str) -> (u16, String) {
        send(
            self.address(),
            &format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n"),
        )
    }

    fn post(&self, act: &str, body: &str) -> (u16, String) {
        let host = self.address();
        let head =
            format!("Host: {host}\r\nOrigin: http://{host}\r\nContent-Type: application/json");
        self.post_with(act, body, &head)
    }

    fn post_with(&self, act: &str, body: &str, head: &str) -> (u16, String) {
        let length = body.len();
        let line = format!("POST /api/alarms/{act} HTTP/1.1");
        send(
            self.address(),
            &format!("{line}\r\n{head}\r\nContent-Length: {length}\r\n\r\n{body}"),
        )
    }

    /// Asks until the answer contains something, for at most five seconds.
    fn until(&self, target: &str, part: &str) -> String {
        let begun = Instant::now();
        loop {
            let (status, body) = self.get(target);
            if status == 200 && body.contains(part) {
                return body;
            }
            assert!(
                begun.elapsed() < Duration::from_secs(5),
                "{target}: {part} not in {body}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Sends bytes and returns everything that comes back.
fn send_all(address: SocketAddr, text: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    // the server may answer and close before all of it is sent
    let _ = stream.write_all(text.as_bytes());
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// Sends bytes and returns the status and the body.
fn send(address: SocketAddr, text: &str) -> (u16, String) {
    let answer = send_all(address, text);
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("{answer:?}"));
    assert!(head.contains("X-Content-Type-Options: nosniff"));
    (head[9..12].parse().unwrap(), body.to_string())
}

#[test]
fn a_photo_is_asked_for_by_its_equipment_and_never_by_a_file() {
    let bench = Bench::new();
    let photos = bench.folder.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    std::fs::write(photos.join("t.png"), b"\x89PNG\r\n\x1a\nthe rest").unwrap();
    let raw = |target: &str| {
        let mut stream = TcpStream::connect(bench.address()).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        answer
    };
    let answer = raw("/api/photo?of=A/T");
    let cut = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8(answer[..cut].to_vec()).unwrap();
    assert_eq!(&answer[cut + 4..], b"\x89PNG\r\n\x1a\nthe rest");
    for part in [
        "HTTP/1.1 200 ",
        "Content-Type: image/png\r\n",
        "Content-Length: 16\r\n",
        "X-Content-Type-Options: nosniff",
        "Cross-Origin-Resource-Policy: same-origin",
        "Content-Security-Policy: default-src 'none';",
    ] {
        assert!(head.contains(part), "{part} not in {head}");
    }
    for wrong in [
        "",
        "?of=",
        "?of=A",
        "?of=A/V",
        "?of=t.png",
        "?of=../photos/t.png",
        "?name=t.png",
        "?of=A/U",
    ] {
        let (status, text) = bench.get(&format!("/api/photo{wrong}"));
        assert_eq!(status, 404, "{wrong}");
        assert!(!text.contains(bench.folder.to_str().unwrap()), "{text}");
    }
    let (_, plant) = bench.get("/api/plant");
    assert_eq!(plant.matches(r#""photo":true"#).count(), 2);
    assert!(
        !plant.contains("t.png"),
        "nobody needs the name of the file"
    );
}

#[test]
fn every_address_answers() {
    let bench = Bench::new();
    let (status, plant) = bench.get("/api/plant");
    assert_eq!(status, 200);
    for part in [
        r#""units":[{"id":"A","label":""}]"#,
        r#""id":"A/LT","owner":"A/T""#,
        r#""unit":"%","digits":1,"low":0,"high":100"#,
        r#""states":["stopped","running"]"#,
        r#""svg":"/screens/A.svg""#,
    ] {
        assert!(plant.contains(part), "{part} not in {plant}");
    }
    let values = bench.get("/api/values").1;
    assert!(
        values.contains(r#""tag":"A/RUN","value":1,"text":"running","quality":"good""#),
        "{values}"
    );
    // in the plant's second language; a third one is as it is written
    assert!(bench.get("/api/plant?lang=tr").1.contains("Seviye düşük"));
    assert!(bench.get("/api/plant?lang=fr").1.contains("Level low"));
    assert!(bench.get("/screens/A.svg?lang=tr").1.contains("çalışıyor"));
    assert!(bench.get("/screens/A.svg").1.contains("running"));
    let one = bench.get("/api/values?of=A/RUN").1;
    assert!(one.contains("A/RUN") && !one.contains("A/LT"), "{one}");
    assert!(bench.get("/api/values?of=A/T").1.contains("A/LT"));
    assert!(
        plant.contains(r#""source":"modbus tcp d:502 / 1 / input 0""#),
        "{plant}"
    );
    assert!(plant.contains(r#""limit":20"#), "{plant}");
    assert!(bench.get("/api/alarms").1.contains(r#""alarms":[]"#));
    assert!(
        bench
            .get("/api/alarms?all=1")
            .1
            .contains(r#""state":"normal""#)
    );
    assert!(
        bench
            .get("/api/status")
            .1
            .contains(r#""good":2,"bad":0,"offline":0"#)
    );
    assert!(bench.get("/api").1.contains("/api/events"));
    assert!(bench.get("/").1.contains("/app/main.js"));
    assert!(bench.get("/app/main.js").1.contains("import "));
    assert!(bench.get("/app/screen.css").1.contains(":host("));
    assert!(!bench.get("/screens/A.svg?style=0").1.contains("<style"));
    bench.until(
        "/api/history?tag=A/LT&points=5",
        r#""last":50,"low":50,"high":50"#,
    );
    let screen = bench.get("/screens/A.svg").1;
    assert!(
        screen.starts_with("<svg") && screen.contains("50.0 %"),
        "{screen}"
    );

    for (target, status) in [
        ("/nothing", 404),
        ("/app/", 404),
        ("/app/../main.js", 404),
        ("/screens/B.svg", 404),
        ("/screens/../Cargo.toml", 404),
        ("/screens/%2e%2e%2fCargo.svg", 404),
        ("/api/history", 404),
        ("/api/history?tag=A/X", 404),
        ("/api/history?tag=A/LT&points=0", 400),
        ("/api/history?tag=A/LT&from=9223372036854775807", 400),
        ("/api/history?tag=A/LT&to=-9223372036854775808", 400),
        ("/api/history?tag=A/LT&from=2026-12-28&to=2026-12-27", 400),
        ("/api/journal?most=x", 400),
        // it measures none
        ("/api/energy", 400),
        ("/api/reports?name=DAILY", 400),
        ("/api/alarms/acknowledge", 405),
    ] {
        assert_eq!(bench.get(target).0, status, "{target}");
    }
}

#[test]
fn an_alarm_from_raising_to_its_end() {
    let bench = Bench::new();
    let body = r#"{"alarm":"A/LT/low","by":"ada"}"#;
    assert_eq!(bench.post("acknowledge", body).0, 409);
    bench.level(10);
    bench.until("/api/alarms", r#""state":"active""#);
    // what the drawing says: nobody has seen it, somebody has, and nothing while it is shelved
    let drawn = || {
        let svg = bench.get("/screens/A.svg?style=0").1;
        (svg.contains("in-"), svg.contains(r#"class="new""#))
    };
    assert_eq!(drawn(), (true, true));
    let (status, text) = bench.post("acknowledge", body);
    assert_eq!(status, 200, "{text}");
    assert!(
        text.contains(r#""change":"acknowledged","by":"ada""#),
        "{text}"
    );
    assert!(
        bench
            .get("/api/alarms")
            .1
            .contains(r#""state":"acknowledged""#)
    );
    assert_eq!(drawn(), (true, false));
    let shelve = r#"{"alarm":"A/LT/low","by":"ada","minutes":30}"#;
    assert_eq!(bench.post("shelve", shelve).0, 200);
    assert!(bench.get("/api/alarms").1.contains("shelved_until"));
    assert_eq!(drawn(), (false, false));
    assert_eq!(bench.post("unshelve", body).0, 200);
    bench.level(50);
    bench.until("/api/alarms", r#""alarms":[]"#);
    let strange = body.replace("ada", "=1+1");
    assert_eq!(
        bench
            .post("shelve", &strange.replace('}', ",\"minutes\":5}"))
            .0,
        200
    );
    let count = |target: &str| bench.get(target).1.matches("\"change\"").count();
    assert_eq!(
        (
            count("/api/journal?find=LEVEL"),
            count("/api/journal?find=A/LT")
        ),
        (6, 6)
    );
    assert_eq!(
        (count("/api/journal?find=x"), count("/api/journal?most=2")),
        (0, 2)
    );
    let csv = bench.get("/api/journal?format=csv&most=1").1;
    assert_eq!(csv.lines().count(), 7, "{csv}");
    assert!(
        csv.contains(",Level low,") && csv.contains(",'=1+1"),
        "{csv}"
    );
    let journal = bench.get("/api/journal").1;
    for change in ["raised", "acknowledged", "shelved", "unshelved", "returned"] {
        assert!(
            journal.contains(&format!(r#""change":"{change}""#)),
            "{change} not in {journal}"
        );
    }
}

#[test]
fn what_cannot_come_from_our_own_page_is_refused() {
    let bench = Bench::new();
    let host = bench.address();
    let good = r#"{"alarm":"A/LT/low","by":"ada"}"#;
    let json = "Content-Type: application/json";
    for (head, status) in [
        (format!("Host: {host}\r\n{json}"), 403),
        (
            format!("Host: {host}\r\nOrigin: http://example.org\r\n{json}"),
            403,
        ),
        (format!("Host: {host}\r\nOrigin: null\r\n{json}"), 403),
        (
            format!("Host: example.org\r\nOrigin: http://example.org\r\n{json}"),
            421,
        ),
        (format!("Host: 127.0.0.1.example.org\r\n{json}"), 421),
        (
            format!("Host: {host}\r\nOrigin: http://{host}\r\nContent-Type: text/plain"),
            415,
        ),
        (format!("Host: {host}\r\nOrigin: http://{host}"), 415),
        // everything right: the alarm is not active
        (
            format!("Host: {host}\r\nOrigin: http://{host}\r\n{json}; charset=utf-8"),
            409,
        ),
    ] {
        assert_eq!(
            bench.post_with("acknowledge", good, &head).0,
            status,
            "{head}"
        );
    }
    assert_eq!(send(host, "GET /api/plant HTTP/1.1\r\n\r\n").0, 421);
    for (act, body, status) in [
        ("acknowledge", "", 400),
        ("acknowledge", "alarm=x", 400),
        ("acknowledge", r#"{"alarm":"A/LT/low"}"#, 400),
        ("acknowledge", r#"{"alarm":"A/LT/low","by":" "}"#, 400),
        ("acknowledge", r#"{"alarm":"A/LT/low","by":"a\nb"}"#, 400),
        ("acknowledge", r#"{"alarm":"A/LT/high","by":"ada"}"#, 404),
        ("shelve", good, 400),
        (
            "shelve",
            r#"{"alarm":"A/LT/low","by":"ada","minutes":1441}"#,
            400,
        ),
        (
            "shelve",
            r#"{"alarm":"A/LT/low","by":"ada","minutes":-1}"#,
            400,
        ),
        ("unshelve", good, 409),
        ("open", good, 404),
    ] {
        assert_eq!(bench.post(act, body).0, status, "{act} {body}");
    }
    assert_eq!(bench.post("acknowledge", &"x".repeat(5000)).0, 413);
}

#[test]
fn broken_long_and_slow_requests_end() {
    let bench = Bench::new();
    let address = bench.address();
    assert_eq!(send(address, "hello\r\n\r\n").0, 400);
    assert_eq!(
        send(
            address,
            &format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(9000))
        )
        .0,
        431
    );
    let many = "X: y\r\n".repeat(20_000);
    assert_eq!(
        send(address, &format!("GET / HTTP/1.1\r\n{many}\r\n")).0,
        431
    );
    let wrong = "GET / HTTP/1.1\r\nHost: localhost\r\nContent-Length: -1\r\n\r\n";
    assert_eq!(send(address, wrong).0, 400);
    let huge =
        "GET / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 99999999999999999999999\r\n\r\n";
    assert_eq!(send(address, huge).0, 413);
    assert_eq!(
        send(
            address,
            "DELETE /api/plant HTTP/1.1\r\nHost: localhost\r\n\r\n"
        )
        .0,
        405
    );

    // one that sends a byte now and then is cut off as a whole, not per byte
    let begun = Instant::now();
    let mut slow = TcpStream::connect(address).unwrap();
    let mut other = slow.try_clone().unwrap();
    let drip = std::thread::spawn(move || {
        while other.write_all(b"G").is_ok() && begun.elapsed() < ARRIVE * 3 {
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    let mut answer = String::new();
    let _ = slow.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 408"), "{answer}");
    assert!(begun.elapsed() < ARRIVE * 2);
    drip.join().unwrap();
    // not even while the connection is being closed
    assert!(begun.elapsed() < ARRIVE * 2);
}

#[test]
fn too_many_connections_are_told_so_and_make_room_again() {
    let bench = Bench::new();
    let idle: Vec<TcpStream> = (0..MAX_CONNECTIONS)
        .map(|_| TcpStream::connect(bench.address()).unwrap())
        .collect();
    let begun = Instant::now();
    // one more is turned away: with a 503, or with a reset when its request crosses the answer
    let turned_away = || {
        let mut stream = TcpStream::connect(bench.address()).unwrap();
        let _ = stream.write_all(b"GET /api/status HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let mut answer = String::new();
        let read = stream.read_to_string(&mut answer);
        read.is_err() || answer.starts_with("HTTP/1.1 503")
    };
    while !turned_away() {
        assert!(begun.elapsed() < ARRIVE);
    }
    drop(idle);
    // it takes a moment until the server knows that they are gone
    let begun = Instant::now();
    while turned_away() {
        assert!(begun.elapsed() < ARRIVE);
    }
    bench.until("/api/status", "good");
}

/// Follows the stream of events.
fn follow(address: SocketAddr) -> BufReader<TcpStream> {
    follow_as(address, "/api/events")
}

fn follow_as(address: SocketAddr, target: &str) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
        .unwrap();
    BufReader::new(stream)
}

fn next(stream: &mut BufReader<TcpStream>, part: &str) -> String {
    let mut line = String::new();
    while !line.contains(part) {
        line.clear();
        assert!(
            stream.read_line(&mut line).unwrap() > 0,
            "the stream ended before {part}"
        );
    }
    line
}

#[test]
fn the_stream_tells_changes_and_a_slow_reader_harms_nobody() {
    let bench = Bench::new();
    // this one never reads
    let _lazy = follow(bench.address());
    let mut stream = follow(bench.address());
    next(&mut stream, "event: alarms");
    assert!(next(&mut stream, "A/LT").contains(r#""text":"50.0""#));
    bench.level(60);
    let line = next(&mut stream, r#""text":"60.0""#);
    assert!(!line.contains("A/RUN"), "only what has changed: {line}");
    bench.level(10);
    next(&mut stream, "event: alarm\n");
    assert!(next(&mut stream, "data:").contains(r#""change":"raised""#));
    // a page asks for the changed parts of its screen and nothing else
    let mut page = follow_as(bench.address(), "/api/events?values=0&screen=A");
    let all = next(&mut page, "\"parts\"");
    assert!(
        all.contains(r#""id":"A/T""#) && all.contains(r#""id":"A/RUN""#),
        "{all}"
    );
    bench.level(30);
    let some = next(&mut page, "30.0 %");
    assert!(
        some.contains(r#""id":"A/T""#) && !some.contains("A/RUN"),
        "{some}"
    );
    assert_eq!(bench.get("/api/events?screen=B").0, 404);
    // the server goes while somebody listens
    let begun = Instant::now();
    drop(bench);
    let mut rest = Vec::new();
    let _ = stream.read_to_end(&mut rest);
    assert!(begun.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_changed_plant_is_taken_over_by_an_admin_only() {
    let bench = Bench::new();
    let address = bench.address();
    let mut cookie = String::new();
    let post = |target: &str, cookie: &str, body: &str| {
        let head = format!("Host: {address}\r\nOrigin: http://{address}\r\nCookie: {cookie}");
        let head = format!("{head}\r\nContent-Type: application/json");
        let length = body.len();
        send_all(
            address,
            &format!("POST {target} HTTP/1.1\r\n{head}\r\nContent-Length: {length}\r\n\r\n{body}"),
        )
    };
    let quoted = |text: &str| text.replace('"', "\\\"").replace('\n', "\\n");
    let change = |cookie: &str, model: &str, after: &str| {
        let model = quoted(model);
        let body = format!(r#"{{"model":"{model}","after":"{after}","reason":"why","by":"eve"}}"#);
        let answer = post("/api/model", cookie, &body);
        (answer[9..12].parse::<u16>().unwrap(), answer)
    };
    let id = stationowl_revisions::id(TEXT);
    let new = TEXT.replace("LT < 20 %", "LT < 60 %") + &"# a long comment\n".repeat(1000);
    assert_eq!(bench.get("/api/model"), (200, TEXT.to_string()));
    assert!(bench.get("/api/plant").1.contains(r#""revision":0"#));

    for (name, role) in [("olaf", Role::Operate), ("ada", Role::Admin)] {
        stationowl_users::add(&bench.folder, name, role, "a password").unwrap();
    }
    assert_eq!(change("", &new, &id).0, 401);
    for (name, expected) in [("olaf", 403), ("ada", 409)] {
        let body = format!(r#"{{"name":"{name}","password":"a password"}}"#);
        let answer = post("/api/session", "", &body);
        let line = answer.lines().find(|l| l.starts_with("Set-Cookie: "));
        let pair = line.unwrap()["Set-Cookie: ".len()..].split(';').next();
        cookie = pair.unwrap().to_string();
        // made for another plant than the one that runs
        assert_eq!(change(&cookie, &new, "0123456789ab").0, expected);
    }
    // what is wrong changes nothing
    let (status, answer) = change(&cookie, "unit A\n  measure level L on X\n", &id);
    assert_eq!(status, 400);
    assert!(answer.contains("model:2:"), "{answer}");
    assert_eq!(change(&cookie, "unit A\n", &id).0, 400);
    assert_eq!(change(&cookie, TEXT, &id).0, 409);
    assert!(!bench.folder.join("revisions").exists());

    let mut stream = TcpStream::connect(address).unwrap();
    let head = format!("Host: {address}\r\nCookie: {cookie}");
    write!(stream, "GET /api/events HTTP/1.1\r\n{head}\r\n\r\n").unwrap();
    let mut stream = BufReader::new(stream);
    let mut heard = String::new();
    // it follows the old plant
    while !heard.contains("event: alarms") {
        assert!(stream.read_line(&mut heard).unwrap() > 0, "{heard}");
    }
    let (status, answer) = change(&cookie, &new, &id);
    assert_eq!(status, 200, "{answer}");
    assert!(answer.contains(r#""revision":2"#), "{answer}");
    stream
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.read_to_string(&mut heard).unwrap();
    assert!(heard.contains("event: plant\n"), "{heard}");

    let get = |target: &str| send(address, &format!("GET {target} HTTP/1.1\r\n{head}\r\n\r\n"));
    assert_eq!(get("/api/model").1, new);
    assert_eq!(get("/api/model?revision=1").1, TEXT);
    assert_eq!(get("/api/model?revision=3").0, 404);
    assert_eq!(get("/api/model?revision=x").0, 400);
    let (_, plan) = get("/api/plan?old=1&new=2");
    assert!(plan.contains("limit < 20 % -> < 60 %"), "{plan}");
    assert!(plan.contains(r#""meaning":"A/LT/low comes"#), "{plan}");
    assert_eq!(bench.get("/api/plan?old=1&new=2").0, 401);
    assert_eq!(get("/api/plan?old=1&new=9").0, 404);
    assert_eq!(get("/api/plan?old=1").0, 400);
    let begun = Instant::now();
    // the level is 50, which is low by now
    while !get("/api/alarms").1.contains("A/LT/low") {
        assert!(begun.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    let (_, table) = get("/api/revisions?format=csv");
    let last = table.lines().last().unwrap();
    // who is signed in counts, not what the text says
    assert!(
        last.starts_with("2,") && last.ends_with(",ada,why"),
        "{table}"
    );
    let (_, journal) = get("/api/journal");
    assert!(journal.contains(r#""change":"applied""#), "{journal}");
    // the old plan is of no use any more
    assert_eq!(change(&cookie, TEXT, &id).0, 409);
}

#[test]
fn nobody_commands_through_the_server_alone() {
    let bench = Bench::new();
    // nobody has to sign in, so nobody is known
    assert_eq!(
        bench.get("/api/command"),
        (200, r#"{"answer":"no","lines":[]}"#.to_string())
    );
    let entries = bench.get("/api/commands");
    assert_eq!(entries, (200, r#"{"faults":[],"entries":[]}"#.to_string()));
    assert_eq!(bench.get("/api/commands?most=0").0, 400);
    assert_eq!(bench.get("/api/command/confirm").0, 404);
    let (_, plant) = bench.get("/api/plant");
    assert!(plant.contains(r#""simulated":false"#), "{plant}");
    let post = |act: &str, origin: &str, body: &str| {
        let host = bench.address();
        let length = body.len();
        let head = format!("POST /api/command/{act} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}");
        let kind = format!("Content-Type: application/json\r\nContent-Length: {length}");
        send(bench.address(), &format!("{head}\r\n{kind}\r\n\r\n{body}"))
    };
    let own = format!("http://{}", bench.address());
    let body = r#"{"secret":"x","equipment":"A/P","command":"start"}"#;
    assert_eq!(post("confirm", "http://elsewhere", body).0, 403);
    let (status, text) = post("confirm", &own, body);
    assert!(status == 403 && text.contains("not signed in"), "{text}");
    assert_eq!(post("write", &own, body).0, 404);
}
