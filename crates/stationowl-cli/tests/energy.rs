// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The energy of a server that is killed, started again, saved and put elsewhere.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stationowl"))
}

/// Does not outlive a test that fails; on Unix this is SIGKILL, so it cannot write anything more.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factory-supply")
}

fn serve(data: &Path) -> (Running, String) {
    let mut server = program()
        .args([
            "serve",
            "--simulate",
            "--port",
            "0",
            "--period",
            "0.1",
            "--speed",
            "100",
        ])
        .arg(example())
        .arg("--data")
        .arg(data)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    assert!(line.starts_with("http"), "{line}");
    let address = line.split(' ').next().unwrap();
    let address = address.trim_start_matches("http://").to_string();
    (Running(server), address)
}

/// What a command says, and whether it went well.
fn told(args: &[&str]) -> (bool, String) {
    let done = program().args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

fn ask(address: &str, target: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// kWh of the intake as the server tells it, once it is more than this.
fn counted(address: &str, more: f64) -> f64 {
    let begun = Instant::now();
    loop {
        let answer = ask(address, "/api/energy?format=csv&of=MV/E0");
        let row = answer.lines().find(|line| line.contains("MV/E0/M"));
        let kwh = row.and_then(|row| row.split(',').nth(6)?.parse().ok());
        if let Some(kwh) = kwh.filter(|kwh| *kwh > more) {
            return kwh;
        }
        assert!(begun.elapsed() < Duration::from_secs(20), "{answer}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_killed_server_goes_on_counting() {
    let folder = std::env::temp_dir().join(format!("stationowl-en{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let data = folder.join("data");
    let server = serve(&data);
    let first = counted(&server.1, 0.0);
    for (target, status, words) in [
        ("span=year", "200", r#""before":""#),
        (
            "span=week&at=2027-01-06&by=day",
            "200",
            r#""before":"2026-12-28""#,
        ),
        ("span=decade", "400", "day, week"),
        ("span=day&at=yesterday", "400", "is no time"),
        ("by=day,tariff&format=text", "200", "(not measured)"),
    ] {
        let answer = ask(&server.1, &format!("/api/energy?{target}"));
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{answer}"
        );
        assert!(answer.contains(words), "{target}: {answer}");
    }
    drop(server);
    // the simulator begins anew, and so do its counters: what was counted stays
    let server = serve(&data);
    counted(&server.1, first);
    let (good, text) = told(&["history", data.to_str().unwrap(), "--check"]);
    assert!(good, "{text}");

    let plant = example().to_string_lossy().into_owned();
    let folder_of = data.to_str().unwrap();
    let (good, text) = told(&["energy", &plant, "--data", folder_of, "--by", "tariff"]);
    assert!(
        good && text.contains("MV/Q1/Q") && text.contains("(not measured)"),
        "{text}"
    );
    let (good, text) = told(&[
        "energy", &plant, "--data", folder_of, "--of", "LV/IN1", "--csv",
    ]);
    assert!(good && text.lines().count() == 2, "{text}");
    for (option, value) in [
        ("--by", "week"),
        ("--of", "XX"),
        ("--from", "2099-01-01"),
        ("--to", "x"),
    ] {
        let (good, text) = told(&["energy", &plant, "--data", folder_of, option, value]);
        assert!(!good && text.lines().count() <= 2, "{text}");
    }

    let place = |name: &str| folder.join(name).to_str().unwrap().to_string();
    let (file, new) = (place("saved.tar"), place("new"));
    let (good, text) = told(&["backup", &data.to_string_lossy(), &file]);
    assert!(good && !text.contains("left out"), "{text}");
    drop(server);
    let (good, text) = told(&["restore", &file, &new]);
    assert!(good, "{text}");
    let state = |folder: &Path| fs::read(folder.join("energy.state")).unwrap();
    assert!(!state(&Path::new(&new).join("data")).is_empty());
    fs::remove_dir_all(&folder).unwrap();
}
