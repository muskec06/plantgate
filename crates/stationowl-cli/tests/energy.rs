// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The energy of a server that is killed, started again, saved and put elsewhere.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_runtime::energy::read;
use std::fs;
use std::io::{BufRead, BufReader};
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

fn serve(data: &Path) -> Running {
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
    Running(server)
}

/// What a command says, and whether it went well.
fn told(args: &[&str]) -> (bool, String) {
    let done = program().args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

/// Until the state of the meters was written after a time.
fn wait(data: &Path, after: i64) -> i64 {
    let begun = Instant::now();
    loop {
        if data.is_dir()
            && let Ok(kept) = read(data, 0, i64::MAX)
            && kept.until > after
        {
            return kept.until;
        }
        assert!(begun.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_killed_server_goes_on_counting() {
    let folder = std::env::temp_dir().join(format!("stationowl-en{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let data = folder.join("data");
    let server = serve(&data);
    let first = wait(&data, 0);
    drop(server);
    let server = serve(&data);
    wait(&data, first);
    let (good, text) = told(&["history", data.to_str().unwrap(), "--check"]);
    assert!(good, "{text}");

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
