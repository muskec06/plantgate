// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The program as a person starts it, and that nothing else of plantgate can write.

use plantgate_core::lang::{Files, compile};
use plantgate_core::model::Order;
use plantgate_modbus::{Server, Stations};
use plantgate_sim::{Device, Orders, Simulation};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const PASSWORD: &str = "a long password";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Starts the program and types a line into it.
fn typing(args: &[&str], password: &str, line: &str) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plantgate-command"));
    command.current_dir(root()).args(args);
    command.env("PLANTGATE_PASSWORD", password);
    let pipes = command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = pipes.stderr(Stdio::piped()).spawn().unwrap();
    // one that ends early does not read it
    let _ = writeln!(child.stdin.take().unwrap(), "{line}");
    let out = child.wait_with_output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    typing(args, "", "")
}

#[track_caller]
fn is((code, text): (Option<i32>, String), wanted: i32, parts: &[&str]) {
    assert_eq!(code, Some(wanted), "{text}");
    for part in parts {
        assert!(text.contains(part), "no '{part}' in: {text}");
    }
}

/// A simulated plant that goes on until it is dropped.
struct Lab {
    address: String,
    /// What was carried out.
    done: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Lab {
    fn new(path: &str) -> Lab {
        let plant = compile(&Files::load(&root().join(path)).unwrap()).plant;
        let plant = plant.unwrap();
        let device = Device::all(&plant).remove(0);
        let mut simulation = Simulation::new(&plant);
        // in hand, so that automatic control does not switch it during a test
        let pump = &plant.commands[0].equipment;
        assert!(simulation.order(pump, Order::Start));
        simulation.run(60.0);
        let orders = Arc::new(Orders::new(&device));
        let mut stations = Stations::new();
        device.fill(&simulation, &mut stations);
        let answers = orders.clone().answers();
        let server = Server::start_with("127.0.0.1:0", stations, answers).unwrap();
        let (done, stop) = (
            Arc::<Mutex<Vec<String>>>::default(),
            Arc::<AtomicBool>::default(),
        );
        let address = server.address().to_string();
        let (log, end) = (done.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            while !end.load(Ordering::Relaxed) {
                for (id, order) in orders.take() {
                    simulation.order(&id, order);
                    log.lock().unwrap().push(format!("{id} {order}"));
                }
                simulation.step();
                server.update(|stations| device.fill(&simulation, stations));
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Lab {
            address,
            done,
            stop,
            thread: Some(thread),
        }
    }

    /// After a few more steps, so that nothing is still on its way.
    fn done(&self) -> Vec<String> {
        std::thread::sleep(Duration::from_millis(300));
        self.done.lock().unwrap().clone()
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.take().unwrap().join();
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("plantgate-command-{name}-{}", std::process::id()))
}

fn add(folder: &Path, name: &str) {
    plantgate_users::add(folder, name, plantgate_users::Role::Admin, PASSWORD).unwrap();
}

const PLANT: &str = "examples/hydraulic-unit";

#[test]
fn only_who_was_given_the_permission_commands() {
    let folder = folder("who");
    let data = folder.to_str().unwrap();
    add(&folder, "ada");
    let lab = Lab::new(PLANT);
    let here = format!("10.0.0.5:502={}", lab.address);
    let send = |device: &str, password: &str| {
        let args = ["send", PLANT, "HPU/P1", "stop", "--data", data];
        let more = ["--user", "ada", "--device", device];
        typing(&[&args[..], &more].concat(), password, "stop")
    };
    // an admin may not by the role alone
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    is(run(&["allow", data, "bob"]), 2, &["there is no user bob"]);
    is(run(&["allow", data, "ada"]), 0, &["ada may command now"]);
    is(run(&["list", data]), 0, &["ada"]);
    is(send(&here, "a wrong password"), 1, &["password is wrong"]);
    // the plant's own address, another one, and a name
    let elsewhere = "is not this computer";
    is(
        send("x=y", PASSWORD),
        1,
        &["10.0.0.5:502 is not this", elsewhere],
    );
    is(
        send("10.0.0.5:502=192.0.2.1:502", PASSWORD),
        1,
        &[elsewhere],
    );
    let name = send("10.0.0.5:502=localhost:502", PASSWORD);
    is(name, 2, &["no address of this"]);
    assert!(lab.done().is_empty());

    let done = "done: HPU/RUN1 is stopped";
    is(
        send(&here, PASSWORD),
        0,
        &["now: HPU/RUN1 is running", "sent: HPU/P1 stop", done],
    );
    is(
        send(&here, PASSWORD),
        0,
        &["HPU/RUN1 is stopped, which is not new"],
    );
    assert_eq!(lab.done(), ["HPU/P1 stop"; 2]);

    // another person of that name does not get it with the name
    plantgate_users::remove(&folder, "ada").unwrap();
    add(&folder, "ada");
    is(run(&["list", data]), 0, &["nobody may command"]);
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    is(run(&["allow", data, "ada"]), 0, &["may command now"]);
    is(run(&["deny", data, "ada"]), 0, &["not command any more"]);
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    fs::write(folder.join("commanders.txt"), "ada\n").unwrap();
    is(send(&here, PASSWORD), 2, &["commanders.txt:1"]);
    assert_eq!(lab.done().len(), 2);

    // the refusals are written down as well as the rest
    let journal = plantgate_revisions::commands::read(&folder).unwrap();
    assert!(journal.faults.is_empty(), "{:?}", journal.faults);
    let told = journal.entries.iter();
    let told: Vec<String> = told
        .map(|e| [&*e.by, &e.command, &e.what].join("|"))
        .collect();
    let ada = |what: &str| format!("ada|HPU/P1 stop|{what}");
    let wanted = [
        ada("refused"),
        "||allowed".to_string(),
        ada("refused"),
        // confirmed, but for an address that is not this computer: twice
        ada("selected"),
        ada("confirmed"),
        ada("refused"),
        ada("selected"),
        ada("confirmed"),
        ada("refused"),
        ada("selected"),
        ada("confirmed"),
        ada("done"),
        ada("selected"),
        ada("confirmed"),
        ada("same"),
        ada("refused"),
        "||allowed".to_string(),
        "||denied".to_string(),
        ada("refused"),
    ];
    assert_eq!(told, wanted);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_command_is_typed_again_for_the_plant_that_runs() {
    let folder = folder("what");
    let data = folder.to_str().unwrap();
    add(&folder, "ada");
    is(run(&["allow", data, "ada"]), 0, &[]);
    let lab = Lab::new(PLANT);
    let here = format!("10.0.0.5:502={}", lab.address);
    let send = |what: &[&str], line: &str| {
        let more = ["--data", data, "--user", "ada", "--device", &here];
        typing(&[&["send"], what, &more].concat(), PASSWORD, line)
    };
    let nothing = &["nothing was sent"];
    is(send(&[PLANT, "HPU/P1", "stop"], "yes"), 1, nothing);
    is(send(&[PLANT, "HPU/P1", "stop"], ""), 1, nothing);
    is(
        send(&[PLANT, "HPU/P9", "stop"], "stop"),
        2,
        &["no command HPU/P9"],
    );
    is(send(&["HPU/P1", "stop"], "stop"), 2, &["name the files"]);
    assert!(lab.done().is_empty());
    is(send(&[PLANT, "HPU/P1", "stop"], "stop"), 0, &["done:"]);
    let looked = "needs HPU/LT1 > 15 %, now ";
    is(
        send(&[PLANT, "HPU/P1", "start"], "start"),
        0,
        &[looked, "done: HPU/RUN1 is running"],
    );

    // nothing goes out that cannot be written down
    let (log, kept) = (folder.join("commands.log"), folder.join("kept"));
    fs::rename(&log, &kept).unwrap();
    fs::create_dir(&log).unwrap();
    is(
        send(&[PLANT, "HPU/P1", "stop"], "stop"),
        2,
        &["commands.log"],
    );
    assert_eq!(lab.done().len(), 2);
    fs::remove_dir(&log).unwrap();
    fs::rename(&kept, &log).unwrap();

    // somebody else is at it
    let held = fs::File::create(folder.join("command.lock")).unwrap();
    held.lock().unwrap();
    is(
        send(&[PLANT, "HPU/P1", "stop"], "stop"),
        1,
        &["somebody else"],
    );
    drop(held);

    // a changed plant counts from the moment it was applied, with its conditions
    let text = Files::load(&root().join(PLANT)).unwrap().joined();
    let text = text.replace("LT1 > 15 %", "LT1 > 99 %");
    plantgate_revisions::add(&folder, &text, "2026-12-29T10:00", "ada", "a test").unwrap();
    let other = send(&[PLANT, "HPU/P1", "stop"], "stop");
    is(other, 1, &["revision 1 runs", "leave the path out"]);
    let held = send(&["HPU/P1", "start"], "start");
    is(
        held,
        1,
        &["held back: Too little oil in the tank (needs HPU/LT1 > 99 %, now "],
    );
    is(send(&["HPU/P1", "stop"], "stop"), 0, &["done:"]);
    assert_eq!(lab.done(), ["HPU/P1 stop", "HPU/P1 start", "HPU/P1 stop"]);
    let journal = plantgate_revisions::commands::read(&folder).unwrap();
    assert!(journal.faults.is_empty(), "{:?}", journal.faults);
    let text = |what: &str| {
        let mut all = journal.entries.iter().rev();
        all.find(|e| e.what == what).unwrap().text.clone()
    };
    assert_eq!(
        text("dropped"),
        "something else was typed; nothing was sent"
    );
    assert!(text("held").contains("Too little oil in the tank"));
    assert!(text("selected").starts_with("revision 1: HPU/RUN1 is running"));
    let place = format!("modbus tcp 10.0.0.5:502/1 coil 2 = 1 at {}: ", lab.address);
    assert!(
        text("confirmed").starts_with(&place),
        "{}",
        text("confirmed")
    );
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
