// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `read --raw` against a simulated device that answers otherwise than the plant says.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const PLANT: &str = r#"
unit M medium power
  meter E1
  generic X
  measure power P on E1 range 0..500 kW
  measure frequency F on E1 range 45..55 Hz
  state BIT on E1
  state CO on X
  source modbus tcp "10.0.0.1:502"
    P input 0 f32
    F input 2 u16 scale 0.01
    BIT input 6 bit 3
    CO coil 4
"#;

struct Device(Child);

impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_wrong_order_is_corrected_with_what_raw_says() {
    let folder = std::env::temp_dir().join(format!("stationowl-raw{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let place = Place(folder);
    let file = |name: &str, text: &str| {
        let path = place.0.join(name);
        fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_string()
    };
    for order in ["cdab", "badc", "dcba"] {
        let real = PLANT.replace("f32", &format!("f32 order {order}"));
        let real = file("real.plant", &real);
        // a free port of its own
        let port = {
            let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            free.local_addr().unwrap().port().to_string()
        };
        let program = env!("CARGO_BIN_EXE_stationowl");
        let mut device = Command::new(program)
            .args(["sim", &real, "--serve", "--port-base", &port])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let out = device.stdout.take().unwrap();
        BufReader::new(out).read_line(&mut line).unwrap();
        let _device = Device(device);
        let address = line
            .split(" is at ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap();
        let there = format!("10.0.0.1:502={address}");
        let raw = |text: &str, tag: &str| {
            let plant = file("ours.plant", text);
            let out = Command::new(program)
                .args(["read", &plant, "--device", &there, "--raw", tag])
                .output()
                .unwrap();
            let said = [out.stdout, out.stderr].concat();
            (out.status.code(), String::from_utf8(said).unwrap())
        };

        let (code, said) = raw(PLANT, "M/P");
        assert_eq!(code, Some(0), "{said}");
        let found = said.lines().last().unwrap();
        let found = found.strip_prefix("in the range 0..500: ").unwrap();
        assert_eq!(found, format!("f32 {order}"), "{said}");
        // one kind and one order: written into the plant as they stand there
        let (kind, letters) = found.split_once(' ').unwrap();
        let right = PLANT.replace("f32", &format!("{kind} order {letters}"));
        let (_, said) = raw(&right, "M/P");
        let marked: Vec<_> = said
            .split_whitespace()
            .filter(|w| w.starts_with('['))
            .collect();
        let value: f64 = marked[0].trim_matches(['[', ']']).parse().unwrap();
        assert!((1.0..=500.0).contains(&value), "{said}");

        let (code, said) = raw(PLANT, "M/F");
        assert!(
            code == Some(0) && said.contains("in the range 45..55: u16, i16"),
            "{said}"
        );
        let (_, said) = raw(PLANT, "M/BIT");
        assert!(said.contains("bits that are on: "), "{said}");
        let (_, said) = raw(PLANT, "M/CO");
        assert!(said.contains("as written: o"), "{said}");
        let (code, said) = raw(&PLANT.replace("input 0", "input 900"), "M/P");
        assert!(code == Some(1) && said.contains("count from 1"), "{said}");
        let (code, said) = raw(&PLANT.replace(":502\"", ":502\" station 9"), "M/P");
        assert!(code == Some(1) && said.contains("station 9"), "{said}");
        assert_eq!(raw(PLANT, "M/Q").0, Some(2));
    }
}

/// What comes over MQTT has no registers to show; its values are heard, those of the tank beside it
/// are asked for.
#[test]
fn values_of_a_broker_are_heard_beside_those_of_a_device() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/well-field");
    let program = env!("CARGO_BIN_EXE_stationowl");
    let read = |args: &[&str], key: Option<&str>| {
        let mut read = Command::new(program);
        read.args(["read", example]).args(args);
        if let Some(key) = key {
            read.env("STATIONOWL_MQTT_USER_10_0_3_5_1883", "ada");
            read.env("STATIONOWL_MQTT_PASSWORD_10_0_3_5_1883", key);
        }
        let done = read.output().unwrap();
        let text = [done.stdout, done.stderr].concat();
        (done.status.code(), String::from_utf8(text).unwrap())
    };
    let (code, text) = read(&["--raw", "WF/W1/PT"], None);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("WF/W1/PT comes over MQTT"), "{text}");

    let mut device = Command::new(program)
        .args([
            "sim",
            example,
            "--serve",
            "--port-base",
            "17020",
            "--for",
            "600",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(device.stdout.take().unwrap()).lines();
    let (tank, wells) = (
        lines.next().unwrap().unwrap(),
        lines.next().unwrap().unwrap(),
    );
    assert!(
        tank.ends_with("is at 127.0.0.1:17020 (4 values, 1 station)"),
        "{tank}"
    );
    assert!(
        wells.ends_with("is at 127.0.0.1:17021 (12 values, 6 topics)"),
        "{wells}"
    );
    let tank = "10.0.3.10:502=127.0.0.1:17020";
    let (code, text) = read(
        &[
            "--device",
            tank,
            "--device",
            "10.0.3.5:1883=127.0.0.1:17021",
        ],
        None,
    );
    let _ = device.kill();
    let _ = device.wait();
    assert_eq!(code, Some(0), "{text}");
    assert!(text.ends_with("16 of 16 values good\n"), "{text}");

    // a broker that knows who may come in; the password is in no line of either answer
    let key = ("ada".to_string(), "a long password".to_string());
    let broker = stationowl_mqtt::Broker::start(0, Some(key)).unwrap();
    broker.publish("wells/1/hours", b"12.5", true);
    let there = format!("10.0.3.5:1883={}", broker.address());
    let args = [
        "--csv",
        "--device",
        "10.0.3.10:502=127.0.0.1:1",
        "--device",
        &there,
    ];
    let (code, text) = read(&args, Some("another password"));
    assert_eq!(code, Some(1), "{text}");
    assert_eq!(
        text.lines().filter(|l| l.ends_with(",offline")).count(),
        16,
        "{text}"
    );
    assert!(
        text.contains("broker 10.0.3.5:1883: refused: Password"),
        "{text}"
    );
    assert!(!text.contains("another password"), "{text}");
    let args = &args[1..];
    let (_, text) = read(args, Some("a long password"));
    assert!(
        text.contains("1 of 16 values good; 11 not told within 10 s"),
        "{text}"
    );
    assert!(
        !text.contains("refused") && !text.contains("password"),
        "{text}"
    );
}

/// The simulator has no TLS and says so; that can be used on this computer only.
#[test]
fn a_broker_with_tls_is_simulated_without_it() {
    let folder = std::env::temp_dir().join(format!("stationowl-tls{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let place = Place(folder);
    let plant = place.0.join("t.plant");
    let text = "unit A\n  generic G\n  measure power P on G range 0..5 kW\n  state S on G\n  \
         source mqtt tls \"b.example:8883\"\n    P topic \"p\" stale 60 s\n  \
         source mqtt \"c.example:1883\"\n    S topic \"s\" stale 60 s\n";
    fs::write(&plant, text).unwrap();
    let plant = plant.to_str().unwrap();
    let program = env!("CARGO_BIN_EXE_stationowl");
    let read = |args: &[&str]| {
        let done = Command::new(program)
            .args(["read", plant])
            .args(args)
            .output()
            .unwrap();
        let text = [done.stdout, done.stderr].concat();
        (done.status.code(), String::from_utf8(text).unwrap())
    };
    for (args, said) in [
        (
            ["--device", "b.example:8883=plain:192.0.2.1:1883"],
            "only 127.0.0.1:<port> may follow",
        ),
        (
            ["--device", "b.example:8883=plain:localhost:1883"],
            "only 127.0.0.1:<port> may follow",
        ),
        (
            ["--device", "c.example:1883=plain:127.0.0.1:1883"],
            "that the plant has with TLS",
        ),
        (
            ["--authority", "/nowhere/ca.pem"],
            "--authority: /nowhere/ca.pem: ",
        ),
        (["--authority", plant], "no certificate in it"),
    ] {
        let (code, text) = read(&args);
        assert!(code == Some(2) && text.contains(said), "{args:?}: {text}");
    }
    let mut device = Command::new(program)
        .args(["sim", plant, "--serve", "--port-base", "17030"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(device.stdout.take().unwrap()).lines();
    let (one, two) = (lines.next().unwrap(), lines.next().unwrap());
    let _device = Device(device);
    assert_eq!(
        one.unwrap(),
        "mqtt tls b.example:8883 is at plain:127.0.0.1:17030 (1 value, 1 topic)"
    );
    assert!(two.unwrap().contains(" is at 127.0.0.1:17031 "));
    let other = "c.example:1883=127.0.0.1:17031";
    let near = "b.example:8883=plain:127.0.0.1:17030";
    let (code, text) = read(&["--device", near, "--device", other]);
    assert!(
        code == Some(0) && text.contains("2 of 2 values good"),
        "{text}"
    );
    // without the word TLS is spoken, and the simulator does not understand it
    let (code, text) = read(&["--device", &near.replace("plain:", ""), "--device", other]);
    assert_eq!(code, Some(1), "{text}");
    let why = "broker b.example:8883: whoever answers there does not speak TLS";
    assert!(
        text.contains(why) && text.contains("1 of 2 values good"),
        "{text}"
    );
}

/// Whoever types a password must know who can read it on the way.
#[test]
fn serve_says_that_a_password_goes_unprotected() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/well-field");
    let said = |broker: &str| {
        // the last addresses are kept for documentation; nobody is there
        let there = format!("10.0.3.5:1883={broker}");
        let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .args(["serve", example, "--port", "0", "--device", &there])
            .args(["--device", "10.0.3.10:502=127.0.0.1:1"])
            .env("STATIONOWL_MQTT_USER_10_0_3_5_1883", "ada")
            .env("STATIONOWL_MQTT_PASSWORD_10_0_3_5_1883", "a long password")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut out = BufReader::new(server.stdout.take().unwrap());
        out.read_line(&mut line).unwrap();
        let _ = server.kill();
        let done = server.wait_with_output().unwrap();
        assert!(line.contains("16 tags, collected"), "{line}");
        String::from_utf8(done.stderr).unwrap()
    };
    let far = said("192.0.2.1:1883");
    let note =
        "stationowl: the password for the broker 10.0.3.5:1883 goes over the network as it is";
    assert!(far.starts_with(note), "{far}");
    assert!(!far.contains("a long password"), "{far}");
    assert_eq!(said("127.0.0.1:1"), "");
}
