// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl sim --serve` as a Modbus client and a user see it.

use stationowl_modbus::{Area, Client, Request, Response};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The first of sixteen free ports. They are below those that the system gives to connections
/// (32768 and above on Linux), so another test does not take one in between.
fn free_port() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let first = std::process::id() % 750;
    let free = |port: u16| TcpListener::bind(("127.0.0.1", port)).is_ok();
    for _ in 0..750 {
        let n = (first + NEXT.fetch_add(1, Ordering::Relaxed)) % 750;
        let base = 20_000 + n as u16 * 16;
        if (base..base + 16).all(free) {
            return base.to_string();
        }
    }
    panic!("no free ports");
}

/// Starts serving and returns the process and its output after `lines` device lines.
fn start(args: &[&str], lines: usize) -> (Child, BufReader<ChildStdout>, Vec<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .current_dir(root())
        .args(["sim", "--serve", "--port-base", &free_port()])
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut devices = Vec::new();
    for _ in 0..lines {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        devices.push(line);
    }
    (child, out, devices)
}

fn address(line: &str) -> std::net::SocketAddr {
    let after = line
        .split(" is at ")
        .nth(1)
        .unwrap_or_else(|| panic!("{line}"));
    after.split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn the_devices_of_the_solar_plant_answer() {
    let (mut child, _out, lines) = start(&["examples/solar-small"], 2);
    let result = std::panic::catch_unwind(|| {
        assert!(lines[0].starts_with("modbus tcp 10.0.1.10:502 is at 127.0.0.1:"));
        assert!(lines[0].ends_with("(420 values, 35 stations)\n"));
        let mut client = Client::connect(address(&lines[0]), Duration::from_secs(5)).unwrap();
        let request = Request {
            area: Area::Input,
            start: 0,
            count: 13,
        };
        let mut power = 0;
        for _ in 0..100 {
            let Response(words) = client.read(35, request).unwrap();
            power = words[0];
            if power > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // 37.5 kW with scale 0.01
        assert_eq!(power, 3750);
    });
    child.kill().unwrap();
    child.wait().unwrap();
    result.unwrap();
}

#[test]
fn a_served_scenario_gives_the_same_numbers_as_one_without_a_clock() {
    let scenario = "examples/hydraulic-unit/pump-fault.scenario";
    let args = [
        "examples/hydraulic-unit",
        "--scenario",
        scenario,
        "--speed",
        "1000",
    ];
    let (mut child, mut out, _) = start(&args, 1);
    let mut printed = String::new();
    out.read_to_string(&mut printed).unwrap();
    assert!(child.wait().unwrap().success());
    let golden = root().join("tests/golden/sim/hydraulic-unit-pump-fault.txt");
    let golden = std::fs::read_to_string(golden).unwrap();
    // the golden run also lists the alarms, between the table and the last line
    let parts: Vec<&str> = golden.split("\n\n").collect();
    assert_eq!(printed, format!("{}\n\n{}", parts[0], parts[2]));
}

#[test]
fn a_port_in_use_and_wrong_options_are_usage_errors() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let out = command
            .current_dir(root())
            .args(["sim", "examples/pump-station"])
            .args(args);
        let out = out.output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let (code, message) = run(&["--serve", "--port-base", &port]);
    assert_eq!(code, Some(2));
    assert!(message.contains(&format!("cannot listen on 127.0.0.1:{port}")));
    assert_eq!(run(&["--speed", "2"]).0, Some(2));
    assert_eq!(run(&["--serve", "--speed", "0"]).0, Some(2));
    assert_eq!(run(&["--serve", "--every", "1"]).0, Some(2));
}

#[test]
fn read_shows_what_the_served_devices_say() {
    let (mut child, _out, lines) = start(&["examples/hydraulic-unit"], 1);
    let read = |device: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let args = ["read", "examples/hydraulic-unit", "--device", device];
        let out = command.current_dir(root()).args(args).output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let (code, text) = read(&format!("10.0.0.5:502={}", address(&lines[0])));
    let (gone, nothing) = read(&format!("10.0.0.5:502=127.0.0.1:{}", free_port()));
    let (wrong, _) = read("10.0.0.9:502=127.0.0.1:1");
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(code, Some(0), "{text}");
    assert!(text.ends_with("17 of 17 values good\n"));
    assert_eq!(gone, Some(1));
    assert!(nothing.contains("offline") && nothing.ends_with("0 of 17 values good\n"));
    assert_eq!(wrong, Some(2));
}

/// Asks a running `stationowl serve`.
fn get(address: &str, target: &str) -> String {
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    let wait = Some(Duration::from_secs(5));
    stream.set_read_timeout(wait).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn a_simulated_plant_is_served_and_its_alarms_survive_a_kill() {
    let folder = std::env::temp_dir().join(format!("stationowl-s{}", std::process::id()));
    let data = folder.to_str().unwrap();
    let run = |extra: &[&str], wanted: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .current_dir(root())
            .args([
                "serve",
                "examples/hydraulic-unit",
                "--simulate",
                "--port",
                "0",
            ])
            .args(["--data", data])
            .args(extra)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        out.read_line(&mut line).unwrap();
        let address = line
            .trim_start_matches("http://")
            .split(' ')
            .next()
            .unwrap();
        let mut answer = String::new();
        for _ in 0..100 {
            answer = get(address, "/api/alarms");
            if answer.contains(wanted) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        (line, answer)
    };
    let fault = "\"id\":\"HPU/RUN1/fault\"";
    let scenario = "examples/hydraulic-unit/pump-fault.scenario";
    let args = ["--scenario", scenario, "--speed", "200", "--period", "0.1"];
    let (line, answer) = run(&args, fault);
    assert!(line.contains("(17 tags, simulated)"), "{line}");
    assert!(answer.contains(fault), "{answer}");
    // the pump is healthy in the second run, but nobody has acknowledged the fault
    let (_, answer) = run(&[], "\"state\":\"returned\"");
    let out = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(["history", data])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(
        answer.contains(fault) && answer.contains("returned"),
        "{answer}"
    );
    let journal = String::from_utf8(out.stdout).unwrap();
    assert!(journal.contains("HPU/RUN1/fault"), "{journal}");
}

#[test]
fn a_simulated_device_takes_the_commands_of_the_plant_and_only_those() {
    let args = ["examples/hydraulic-unit", "--speed", "50"];
    let (mut child, _out, lines) = start(&args, 1);
    let result = std::panic::catch_unwind(|| {
        let device = address(&lines[0]);
        let mut stream = std::net::TcpStream::connect(device).unwrap();
        let mut write = |body: [u8; 5]| {
            let head = [0, 1, 0, 0, 0, 6, 1];
            stream.write_all(&[&head[..], &body].concat()).unwrap();
            let mut head = [0; 7];
            stream.read_exact(&mut head).unwrap();
            let mut answer = vec![0; usize::from(head[5]) - 1];
            stream.read_exact(&mut answer).unwrap();
            answer
        };
        let running = || {
            let given = format!("10.0.0.5:502={device}");
            let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
            let args = [
                "read",
                "examples/hydraulic-unit",
                "--csv",
                "--device",
                &given,
            ];
            let out = command.current_dir(root()).args(args).output().unwrap();
            let text = String::from_utf8(out.stdout).unwrap();
            let line = text.lines().find(|l| l.starts_with("HPU/RUN1")).unwrap();
            line.contains("running")
        };
        let becomes = |wanted: bool| {
            (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(20));
                running() == wanted
            })
        };
        assert!(becomes(true));
        // a coil without a command, a value that means nothing, a whole block
        assert_eq!(write([5, 0, 99, 0xFF, 0]), [0x85, 2]);
        assert_eq!(write([5, 0, 2, 0, 0]), [0x85, 3]);
        assert_eq!(write([16, 0, 100, 0, 1]), [0x90, 1]);
        assert!(running());
        assert_eq!(write([5, 0, 2, 0xFF, 0]), [5, 0, 2, 0xFF, 0]);
        assert!(becomes(false), "it was told to stop");
    });
    child.kill().unwrap();
    child.wait().unwrap();
    result.unwrap();
}

/// Phase 11 as a whole: the devices of a factory in one process, the server in another, Modbus
/// between them. A transformer trips, and the coupler takes over.
#[test]
fn a_factory_is_watched_over_modbus_while_it_loses_a_transformer() {
    let plant = "examples/factory-supply";
    let scenario = "examples/factory-supply/transformer-lost.scenario";
    let args = [plant, "--scenario", scenario, "--speed", "60"];
    let (devices, _out, lines) = start(&args, 12);
    let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    server.current_dir(root());
    server.args(["serve", plant, "--port", "0", "--period", "0.1"]);
    for line in &lines {
        let name = line.split(' ').nth(2).unwrap();
        server.args(["--device", &format!("{name}={}", address(line))]);
    }
    let mut server = server.stdout(Stdio::piped()).spawn().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut line = String::new();
        let mut out = BufReader::new(server.stdout.take().unwrap());
        out.read_line(&mut line).unwrap();
        assert!(line.contains("(159 tags, collected)"), "{line}");
        let url = line
            .trim_start_matches("http://")
            .split(' ')
            .next()
            .unwrap();
        let until = |target: &str, wanted: &[&str]| {
            let mut answer = String::new();
            for _ in 0..400 {
                answer = get(url, target);
                if wanted.iter().all(|w| answer.contains(w)) {
                    return answer;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("no {wanted:?} at {target}: {answer}");
        };
        // in service nothing is without voltage
        until("/api/status", &["\"good\":159"]);
        let screen = until("/screens/LV.svg?style=0", &["LV/B1 busbar", ">345.4 kW<"]);
        assert!(!screen.contains("dead"), "{screen}");
        until("/api/alarms", &["\"id\":\"MV/Q1/TRIP/tripped\""]);
        until(
            "/screens/LV.svg?style=0",
            &["dead", ">-345.4 kW<", ">571.8 kW<"],
        );
        let alarms = until("/api/alarms", &["\"id\":\"LV/CQ/closed\""]);
        assert!(!alarms.contains("MV/Q1/POS"), "{alarms}");
    }));
    for mut child in [server, devices] {
        child.kill().unwrap();
        child.wait().unwrap();
    }
    result.unwrap();
}
