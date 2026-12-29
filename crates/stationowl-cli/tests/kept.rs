// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Data folders that older versions have left, in tests/kept. A folder that was put there is
//! never made anew: every later version has to go on with it. `data-1` is from before the file
//! `format`: a simulated plant whose pump failed and that got one change. The password in it is
//! "kept for a test" and belongs to nothing else.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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

/// What a command says, and whether it went well.
fn told(args: &[&str]) -> (bool, String) {
    let done = program().args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

/// A copy to work with.
fn copy(name: &str, to: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/kept")
        .join(name);
    let folder = std::env::temp_dir().join(format!("stationowl-{to}{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("revisions")).unwrap();
    for part in [".", "revisions"] {
        for entry in fs::read_dir(from.join(part)).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                fs::copy(&path, folder.join(part).join(path.file_name().unwrap())).unwrap();
            }
        }
    }
    folder
}

#[test]
fn a_folder_of_version_1_is_read_and_goes_on() {
    let folder = copy("data-1", "k");
    let data = folder.to_str().unwrap();
    let window = ["--from", "2026-12-28", "--to", "2026-12-29"];

    let (good, events) = told(&[&["history", data], &window[..]].concat());
    let expected = "\
time                      subject        change      value
2026-12-28T18:18:37.483Z  PH/RUN1/fault  raised      2
2026-12-28T18:18:39.542Z  ada            signed_in
2026-12-28T18:18:39.573Z  ada            applied     2
2026-12-28T18:18:39.580Z  ada            signed_out
";
    assert!(good && events == expected, "{events}");
    let (good, values) =
        told(&[&["history", data, "PH/PT1", "--points", "1"], &window[..]].concat());
    assert!(good && values.contains("  5.77   0       5.77"), "{values}");
    for args in [
        ["history", data, "--check"],
        ["revisions", data, "--csv"],
        ["user", "list", data],
    ] {
        let (good, text) = told(&args);
        assert!(good, "{args:?}: {text}");
    }

    // the plant in it runs on: the change and the alarm of the failed pump are still there, and
    // somebody who could sign in still can
    let new = folder.join("new.plant");
    fs::write(&new, "plant \"another\"\nunit A \"a\"\n  pump P \"p\"\n").unwrap();
    let (server, _, address) = serve(&[new.to_str().unwrap(), "--data", data]);
    assert!(get(&address, "/api/alarms").starts_with("HTTP/1.1 401"));
    let mut remote = program()
        .args([
            "plan",
            new.to_str().unwrap(),
            "--server",
            &address,
            "--user",
            "ada",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    remote
        .stdin
        .take()
        .unwrap()
        .write_all(b"kept for a test\n")
        .unwrap();
    let plan = String::from_utf8(remote.wait_with_output().unwrap().stdout).unwrap();
    // the simulator begins anew, without the failed pump: from its first value on the alarm has
    // returned, but nobody has acknowledged it, so it is still there
    let kept = ["active", "returned"].map(|how| format!("PH/RUN1/fault is {how} now"));
    assert!(kept.iter().any(|k| plan.contains(k)), "{plan}");
    drop(server);
    let (good, text) = told(&["history", data, "--check"]);
    assert!(good, "{text}");
    assert_eq!(
        fs::read_to_string(folder.join("format")).unwrap(),
        "stationowl data 1\n"
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_folder_of_a_newer_version_is_left_alone() {
    let folder = copy("data-1", "n");
    let data = folder.to_str().unwrap();
    let plant = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let plant = plant.to_str().unwrap();
    let saved = format!("{data}.tar");
    let _ = fs::remove_file(&saved);
    // the name that the program had before is known too
    fs::write(folder.join("format"), "plantgate data 1\n").unwrap();
    assert!(told(&["revisions", data]).0);
    fs::write(folder.join("format"), "stationowl data 2\n").unwrap();
    let names = || {
        let all = fs::read_dir(&folder).unwrap();
        let mut all: Vec<_> = all.map(|e| e.unwrap().file_name()).collect();
        all.sort();
        all
    };
    let before = names();
    for args in [
        &["serve", plant, "--simulate", "--port", "0", "--data", data][..],
        &["history", data],
        &["history", data, "--check"],
        &["revisions", data],
        &["plan", "1", "2", "--data", data],
        &["backup", data, &saved],
        &["user", "add", data, "eve", "admin"],
        &["user", "remove", data, "ada"],
    ] {
        let (good, text) = told(args);
        assert!(
            !good && text.contains("newer stationowl (data version 2"),
            "{args:?}: {text}"
        );
    }
    assert_eq!(names(), before);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_changed_command_in_the_journal_is_found() {
    use stationowl_revisions::commands::{Entry, FILE, add};
    let data = std::env::temp_dir().join(format!("stationowl-commanded-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    for (hour, what) in [(8, "selected"), (9, "held")] {
        let entry = Entry {
            time: format!("2026-12-29T0{hour}:00:00.000Z"),
            by: "ada".to_string(),
            command: "HPU/P1 start".to_string(),
            what: what.to_string(),
            text: "a reason".to_string(),
        };
        add(&data, &entry).unwrap();
    }
    let run = |more: &[&str]| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let out = command.arg("history").arg(&data).args(more).output();
        let out = out.unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.code(), String::from_utf8(text).unwrap())
    };
    let window = ["--from", "2026-12-29T08:30", "--to", "2026-12-30"];
    let (code, text) = run(&[&["--commands", "--csv"], &window[..]].concat());
    assert_eq!(code, Some(0));
    assert_eq!(
        text,
        "time,by,command,what,text\n\
         2026-12-29T09:00:00.000Z,ada,HPU/P1 start,held,a reason\n"
    );
    let (code, text) = run(&["--check"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("the commands are as they were written: 2 lines, now "));

    let path = data.join(FILE);
    let changed = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, changed.replacen("ada", "bob", 1)).unwrap();
    for args in [&["--check"][..], &["--commands"]] {
        let (code, text) = run(args);
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains("commands.log:1: this line"), "{text}");
    }
    std::fs::remove_dir_all(&data).unwrap();
}
