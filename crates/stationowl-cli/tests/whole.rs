// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Phase 9 in one run: a plant with a Modbus device that sends its words the other way round, a
//! broker and a photo. Its devices are a process of their own, as real ones would be; it is read,
//! watched, saved while it runs, restored and watched again from there.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PLANT: &str = r#"plant "Well"
unit W "Well" medium water
  tank T "Tank" volume 300 m3 level 60 % pressure 4 bar photo "tank.webp"
  pump P "Pump" flow 60 m3/h pressure 6 bar mode manual to T
  measure level LT "Level" on T range 0..100 %
  measure pressure PT "Pressure" on P range 0..10 bar
  alarm LT > 50 % deadband 5 % "Level high"
  allow R1004 on PT "for the reader"
  source modbus tcp "10.0.0.5:502"
    LT input 0 f32 order cdab
  source mqtt "10.0.0.6:1883"
    PT topic "{unit}/{tag}" field "bar" stale 5 s
"#;
const PHOTO: &str = "RIFF0000WEBP";

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts a program and returns its first lines.
fn start(args: &[&str], lines: usize) -> (Running, Vec<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let running = Running(child);
    let lines = out.lines().take(lines).map(Result::unwrap).collect();
    (running, lines)
}

fn told(args: &[&str]) -> (bool, String) {
    let mut program = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    let done = program.args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

fn get(address: &str, target: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !is() {
        assert!(begun.elapsed() < Duration::from_secs(15), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_plant_with_both_protocols_and_a_photo_from_the_text_to_the_restored_copy() {
    let folder = std::env::temp_dir().join(format!("stationowl-all{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
    fs::create_dir_all(at("plant/photos")).unwrap();
    fs::write(at("plant/well.plant"), PLANT).unwrap();
    fs::write(at("plant/photos/tank.webp"), PHOTO).unwrap();
    let (plant, data) = (at("plant"), at("data"));
    let (good, text) = told(&["review", &plant]);
    assert!(good, "{text}");

    // devices of their own; the lines say where each one answers
    let port = (20_000 + std::process::id() % 12_000).to_string();
    let (devices, lines) = start(&["sim", &plant, "--serve", "--port-base", &port], 2);
    let device = |of: &str, line: &str| {
        let place = line.split(" is at ").nth(1).unwrap();
        format!("{of}={}", place.split(' ').next().unwrap())
    };
    let modbus = device("10.0.0.5:502", &lines[0]);
    let broker = device("10.0.0.6:1883", &lines[1]);
    let there = ["--device", &modbus, "--device", &broker];
    let (good, text) = told(&[&["read", &plant], &there[..]].concat());
    assert!(good, "{text}");

    let watch = |plant: &str, data: &str| {
        let own = ["serve", plant, "--data", data, "--port", "0"];
        let fast = ["--period", "0.1"];
        let (server, lines) = start(&[&own[..], &fast, &there].concat(), 1);
        let address = lines[0].trim_start_matches("http://").split(' ').next();
        (server, address.unwrap().to_string())
    };
    let look = |address: &str| {
        until("both values are good", || {
            get(address, "/api/values")
                .matches("\"quality\":\"good\"")
                .count()
                == 2
        });
        // 60 % at the start, and so not a number that wrong words would give
        let level = get(address, "/api/values?of=W/LT");
        let level = level.split("\"value\":").nth(1).unwrap();
        let level: f64 = level.split([',', '}']).next().unwrap().parse().unwrap();
        assert!((59.0..65.0).contains(&level), "{level}");
        until("the alarm", || {
            get(address, "/api/alarms").contains("Level high")
        });
        assert!(get(address, "/api/photo?of=W/T").ends_with(PHOTO));
        assert!(get(address, "/screens/W.svg").contains("data-id=\"W/PT\""));
    };
    let (server, address) = watch(&plant, &data);
    look(&address);
    until("history of the broker's value", || {
        told(&["history", &data, "W/PT"]).1.lines().count() > 1
    });
    let (good, text) = told(&["backup", &data, &at("saved.tar"), "--plant", &plant]);
    assert!(good && !text.contains("not in it"), "{text}");
    // a broker that is gone and a device that is gone
    drop(devices);
    until("both are offline", || {
        get(&address, "/api/values")
            .matches("\"quality\":\"offline\"")
            .count()
            == 2
    });
    drop(server);

    let (good, text) = told(&["restore", &at("saved.tar"), &at("new")]);
    assert!(good, "{text}");
    let (devices, _) = start(&["sim", &plant, "--serve", "--port-base", &port], 2);
    let (server, address) = watch(&at("new/plant"), &at("new/data"));
    look(&address);
    drop((server, devices));
    let (good, text) = told(&["history", &at("new/data"), "--check"]);
    assert!(good, "{text}");
    fs::remove_dir_all(folder).unwrap();
}
