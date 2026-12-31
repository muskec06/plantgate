// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A running, simulated plant is changed, changed back and started again.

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

fn end(mut server: Running) -> String {
    let server = &mut server.0;
    server.kill().unwrap();
    let mut told = String::new();
    let mut errors = server.stderr.take().unwrap();
    errors.read_to_string(&mut told).unwrap();
    server.wait().unwrap();
    told
}

fn get(address: &str, target: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// The shown value of a tag, once it is good.
fn value(address: &str, tag: &str) -> String {
    let begun = Instant::now();
    loop {
        let answer = get(address, &format!("/api/values?of={tag}"));
        if answer.contains("\"quality\":\"good\"") {
            let text = answer.split_once("\"text\":\"").unwrap().1;
            return text.split('"').next().unwrap().to_string();
        }
        assert!(begun.elapsed() < Duration::from_secs(8), "{answer}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_plant_is_changed_while_it_runs_and_stays_changed() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("stationowl-a{}", std::process::id()));
    let place = |name: &str| folder.join(name).to_str().unwrap().to_string();
    for name in ["old", "new"] {
        fs::create_dir_all(place(name)).unwrap();
    }
    let text = fs::read_to_string(example.join("plant.plant")).unwrap();
    fs::write(place("old/plant.plant"), &text).unwrap();
    // a new tag at a register that no device had, and one on a device that nobody knew
    let new = text.replacen(
        "measure pressure PT2",
        "measure pressure PT8 \"Again\" on header range 0..200 bar\n  measure pressure PT9 \"Elsewhere\" on header range 0..200 bar\n  measure pressure PT2",
        1,
    ) + "\nsource modbus tcp \"10.0.0.99:502\"\n  HPU/PT9 input 7 u16 scale 0.1\nsource modbus tcp \"10.0.0.5:502\"\n  HPU/PT8 input 90 u16 scale 0.1\n";
    fs::write(place("new/plant.plant"), &new).unwrap();

    let (old_place, data) = (place("old"), place("data"));
    // a hundred seconds in one, so that the plant is in service soon
    let (server, _, address) = serve(&[&old_place, "--data", &data, "--speed", "100"]);
    let apply = |more: &[&str]| {
        let mut command = program();
        let command = command.args(["apply", "--server", &address, "--user", "ada"]);
        let out = command.args(more).stdin(Stdio::null()).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.code().unwrap(), String::from_utf8(text).unwrap())
    };
    let begun = Instant::now();
    while value(&address, "HPU/PT1").parse::<f64>().unwrap() < 150.0 {
        assert!(begun.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(50));
    }

    let new_place = place("new");
    let why = ["--reason", "a second look"];
    let (code, out) = apply(&[&new_place, why[0], why[1]]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("+ tag HPU/PT8") && out.contains("not applied"),
        "{out}"
    );
    // a requirement that is not met stands in the way
    let required = "requirement X_1 \"More\"\n  alarm HPU/PT1 < 190 bar priority urgent\n";
    fs::write(place("new/plant.req"), required).unwrap();
    let (code, out) = apply(&[&new_place, why[0], why[1], "--yes"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("1 requirement not met"), "{out}");
    let (code, out) = apply(&[&new_place, why[0], why[1], "--yes", "--force"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("applied: revision 2 runs\n"), "{out}");

    // the simulated plant went on: the header did not start from no pressure
    let again = value(&address, "HPU/PT8").parse::<f64>().unwrap();
    assert!(again > 120.0, "{again}");
    assert!(value(&address, "HPU/PT9").parse::<f64>().unwrap() > 120.0);
    let journal = get(&address, "/api/journal");
    assert_eq!(journal.matches("HPU/PT1/low\"").count(), 0, "{journal}");
    let (code, out) = apply(&[&new_place, why[0], why[1], "--yes"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "apply: this is what runs already\n")
    );

    // after a restart the applied plant runs, not the file; and without the file too
    end(server);
    let (server, line, address) = serve(&[&old_place, "--data", &data]);
    assert!(line.contains("(19 tags, simulated, revision 2)"), "{line}");
    let back = program()
        .args(["apply", "--back", "--server", &address, "--user", "ada"])
        .args(["--reason", "not needed", "--yes"])
        .output()
        .unwrap();
    let told = String::from_utf8(back.stdout).unwrap();
    assert!(told.contains("- tag HPU/PT8"), "{told}");
    assert!(told.ends_with("applied: revision 3 runs\n"), "{told}");
    let told = end(server);
    assert!(
        told.contains("revision 2 of") && told.contains("is different"),
        "{told}"
    );
    let (server, line, address) = serve(&["--data", &data]);
    assert!(line.contains("(17 tags, simulated, revision 3)"), "{line}");
    let revisions = get(&address, "/api/revisions?format=csv");
    assert_eq!(end(server), "");
    let ask = |args: &[&str]| {
        let out = program().args(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.code().unwrap(), String::from_utf8(text).unwrap())
    };
    let (code, list) = ask(&["revisions", &data]);
    assert_eq!(code, 0, "{list}");
    assert!(
        list.contains("a second look") && list.contains("up to revision 3: "),
        "{list}"
    );
    let (code, plan) = ask(&["plan", "--data", &data, "2", "3"]);
    assert_eq!(code, 0, "{plan}");
    assert!(plan.contains("- tag HPU/PT8"), "{plan}");
    assert_eq!(ask(&["plan", "--data", &data, "2", "9"]).0, 2);
    let (code, whole) = ask(&["history", &data, "--check"]);
    assert_eq!(code, 0, "{whole}");
    assert!(
        whole.starts_with("the history is as it was written: "),
        "{whole}"
    );
    // somebody takes a name out of the records
    let second = place("data/revisions/0002.plant");
    let text = fs::read_to_string(&second).unwrap();
    fs::write(&second, text.replacen("# by ada", "# by eve", 1)).unwrap();
    let (code, list) = ask(&["revisions", &data]);
    assert_eq!(code, 1);
    assert!(
        list.contains("revision 2 is not the one that 3 came after"),
        "{list}"
    );
    let days = fs::read_dir(&data).unwrap().map(|e| e.unwrap().path());
    let mut logs: Vec<_> = days
        .filter(|p| p.extension().is_some_and(|e| e == "log"))
        .collect();
    logs.sort();
    let mut bytes = fs::read(&logs[0]).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&logs[0], bytes).unwrap();
    let (code, faults) = ask(&["history", &data, "--check"]);
    assert_eq!(code, 1);
    assert!(faults.contains(" was changed after "), "{faults}");
    fs::remove_dir_all(&folder).unwrap();
    assert!(revisions.contains(",ada,not needed\n"), "{revisions}");
}
