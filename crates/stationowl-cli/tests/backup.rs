// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A plant is saved while it runs and stands elsewhere from the file.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stationowl"))
}

/// Does not outlive a test that fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts a server; the process, its first line and its address.
fn serve(args: &[&str]) -> (Running, String, String) {
    let mut server = program()
        .args(["serve", "--simulate", "--port", "0", "--period", "0.1"])
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    let address = line.split(' ').next().unwrap();
    let address = address.trim_start_matches("http://").to_string();
    (Running(server), line, address)
}

fn get(address: &str, target: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// Until something was read and written down.
fn wait(address: &str) {
    let begun = Instant::now();
    while !get(address, "/api/values?of=HPU/PT1").contains("\"quality\":\"good\"") {
        assert!(begun.elapsed() < Duration::from_secs(8));
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(400));
}

/// What a command says, and whether it went well.
fn told(args: &[&str]) -> (bool, String) {
    let done = program().args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn a_running_plant_is_saved_and_stands_elsewhere() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("stationowl-b{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let place = |name: &str| folder.join(name).to_str().unwrap().to_string();
    let (data, file, new) = (place("data"), place("saved.tar"), place("new"));
    let example = example.to_str().unwrap();

    let (server, _, address) = serve(&[example, "--data", &data]);
    wait(&address);
    let (good, text) = told(&["backup", &data, &file, "--plant", example]);
    assert!(good && text.contains("ok: 5 files, "), "{text}");
    assert!(!told(&["backup", &data, &file]).0, "written over a backup");
    // the server goes on with the same file
    wait(&address);
    drop(server);

    let (good, text) = told(&["restore", &file, "--check"]);
    assert!(good && text.contains("all as they were saved"), "{text}");
    let (good, text) = told(&["restore", &file, &new]);
    assert!(good, "{text}");
    let (data, plant) = (format!("{new}/data"), format!("{new}/plant"));
    assert!(
        text.contains(&format!("next: stationowl serve {plant} --data {data}")),
        "{text}"
    );
    assert!(!told(&["restore", &file, &new]).0, "written over a plant");

    // it goes on there, and the chain holds over the place where it was cut
    let (server, _, address) = serve(&[&plant, "--data", &data]);
    wait(&address);
    drop(server);
    let (good, text) = told(&["history", &data, "--check"]);
    assert!(good, "{text}");
    let (good, text) = told(&["history", &data, "HPU/PT1"]);
    assert!(good && text.lines().count() > 1, "{text}");

    let mut bytes = fs::read(&file).unwrap();
    bytes[600] ^= 1;
    fs::write(&file, bytes).unwrap();
    let (good, text) = told(&["restore", &file, &place("other")]);
    assert!(!good && text.contains("is not what was saved"), "{text}");
    assert!(!folder.join("other").exists());
    fs::remove_dir_all(folder).unwrap();
}
