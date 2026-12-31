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

/// What comes over MQTT has no registers to show and no value until somebody tells one; the tank
/// beside it is asked for as before.
#[test]
fn a_value_of_a_broker_is_not_asked_for() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/well-field");
    let read = |args: &[&str]| {
        let program = env!("CARGO_BIN_EXE_stationowl");
        let done = Command::new(program)
            .args(["read", example])
            .args(args)
            .output();
        let done = done.unwrap();
        let text = [done.stdout, done.stderr].concat();
        (done.status.code(), String::from_utf8(text).unwrap())
    };
    let (code, text) = read(&["--raw", "WF/W1/PT"]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("WF/W1/PT comes over MQTT"), "{text}");
    let (code, text) = read(&["--csv", "--device", "10.0.3.10:502=127.0.0.1:1"]);
    assert_eq!(code, Some(1), "{text}");
    let ends = |end: &str| text.lines().filter(|l| l.ends_with(end)).count();
    assert_eq!((ends(",none"), ends(",offline")), (12, 4), "{text}");
}
