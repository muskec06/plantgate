// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The program as a person starts it, and that nothing else of plantgate can write.

use plantgate_core::lang::{Files, compile};
use plantgate_modbus::{Server, Stations};
use plantgate_sim::{Device, Orders};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const PASSWORD: &str = "a long password";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str], password: &str) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plantgate-command"));
    command.current_dir(root()).args(args);
    let out = command.env("PLANTGATE_PASSWORD", password).output();
    let out = out.unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn only_who_was_given_the_permission_commands() {
    let folder = std::env::temp_dir().join(format!("plantgate-command-{}", std::process::id()));
    let data = folder.to_str().unwrap();
    let role = plantgate_users::Role::Admin;
    let add = || plantgate_users::add(&folder, "ada", role, PASSWORD).unwrap();
    add();

    let path = "examples/hydraulic-unit";
    let plant = compile(&Files::load(&root().join(path)).unwrap()).plant;
    let device = Device::all(&plant.unwrap()).remove(0);
    let orders = Arc::new(Orders::new(&device));
    let answers = orders.clone().answers();
    let server = Server::start_with("127.0.0.1:0", Stations::new(), answers).unwrap();
    let here = format!("10.0.0.5:502={}", server.address());
    let send = |what: [&str; 2], device: &str, password: &str| {
        let args = ["send", path, what[0], what[1], "--data", data];
        let more = ["--user", "ada", "--device", device];
        run(&[&args[..], &more].concat(), password)
    };
    let stop = ["HPU/P1", "stop"];
    let is = |(code, text): (Option<i32>, String), wanted: i32, part: &str| {
        assert_eq!(code, Some(wanted), "{text}");
        assert!(text.contains(part), "{text}");
    };

    // an admin may not by the role alone
    is(send(stop, &here, PASSWORD), 1, "ada may not command");
    is(run(&["allow", data, "bob"], ""), 2, "there is no user bob");
    is(run(&["allow", data, "ada"], ""), 0, "ada may command now");
    is(run(&["list", data], ""), 0, "ada");
    is(
        send(stop, &here, "a wrong password"),
        1,
        "password is wrong",
    );
    assert!(orders.take().is_empty());

    is(send(stop, &here, PASSWORD), 0, "sent: HPU/P1 stop");
    let taken: Vec<String> = orders
        .take()
        .iter()
        .map(|(id, o)| format!("{id} {o}"))
        .collect();
    assert_eq!(taken, ["HPU/P1 stop"]);

    let start = ["HPU/P1", "start"];
    is(send(start, &here, PASSWORD), 1, "needs HPU/LT1 > 15 %");
    is(
        send(["HPU/P9", "stop"], &here, PASSWORD),
        2,
        "no command HPU/P9",
    );
    // the plant's own address, another one, and a name
    is(
        send(stop, "x=y", PASSWORD),
        1,
        "10.0.0.5:502 is not this computer",
    );
    is(
        send(stop, "10.0.0.5:502=192.0.2.1:502", PASSWORD),
        1,
        "not this computer",
    );
    is(
        send(stop, "10.0.0.5:502=localhost:502", PASSWORD),
        2,
        "no address of this",
    );

    // another person of that name does not get it with the name
    plantgate_users::remove(&folder, "ada").unwrap();
    add();
    is(run(&["list", data], ""), 0, "nobody may command");
    is(send(stop, &here, PASSWORD), 1, "ada may not command");
    is(run(&["allow", data, "ada"], ""), 0, "may command now");
    is(run(&["deny", data, "ada"], ""), 0, "not command any more");
    is(send(stop, &here, PASSWORD), 1, "ada may not command");
    fs::write(folder.join("commanders.txt"), "ada\n").unwrap();
    is(send(stop, &here, PASSWORD), 2, "commanders.txt:1");
    assert!(orders.take().is_empty());
    fs::remove_dir_all(&folder).unwrap();
}

/// The code of a crate without its tests, by path from `crates/`.
fn sources(folder: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap().to_string();
            let crates = root().join("crates");
            let name = path.strip_prefix(crates).unwrap().to_str().unwrap();
            out.push((name.replace('\\', "/"), code));
        }
    }
}

#[test]
fn no_other_program_can_write() {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args([
        "metadata",
        "--no-deps",
        "--offline",
        "--format-version",
        "1",
    ]);
    let out = cargo.current_dir(root()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    // it is a member, and no crate names it among what it needs
    let named = |more: &str| {
        text.matches(&format!("\"name\":\"plantgate-command\",{more}"))
            .count()
    };
    assert_eq!(named("\"version\":"), 1);
    assert_eq!(named("\"source\":"), 0, "a crate depends on it");
    // others are seen by the same words, so that a new format of cargo does not pass unnoticed
    assert!(text.contains("\"name\":\"plantgate-modbus\",\"source\":"));

    // who opens a connection at all: the reader, the one that asks a server over HTTP, and this
    let mut all = Vec::new();
    for entry in fs::read_dir(root().join("crates")).unwrap() {
        sources(&entry.unwrap().path().join("src"), &mut all);
    }
    let open = all
        .iter()
        .filter(|(_, code)| code.contains("TcpStream::connect"));
    let mut open: Vec<&str> = open.map(|(name, _)| name.as_str()).collect();
    open.sort_unstable();
    assert_eq!(
        open,
        [
            "plantgate-cli/src/remote.rs",
            "plantgate-command/src/wire.rs",
            "plantgate-modbus/src/client.rs"
        ]
    );
}
